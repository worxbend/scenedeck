// Shared DOM fakes for the site script tests. Each fake models only the
// browser behaviour the scripts rely on, and follows the real DOM where the
// difference could hide a bug: one listener per (type, callback) pair, and a
// dispatch that skips listeners added while it runs.

export class Events {
  listeners = new Map()

  constructor(props = {}) { Object.assign(this, props) }

  addEventListener(type, listener) {
    if (!this.listeners.has(type)) this.listeners.set(type, new Set())
    this.listeners.get(type).add(listener)
  }

  removeEventListener(type, listener) { this.listeners.get(type)?.delete(listener) }

  dispatchEvent(event) {
    for (const listener of [...(this.listeners.get(event.type) ?? [])]) listener(event)
    return !event.defaultPrevented
  }

  emit(type, props = {}) { return this.dispatchEvent(fakeEvent(type, { target: this, ...props })) }
}

function fakeEvent(type, props = {}) {
  return {
    type, defaultPrevented: false, ...props,
    preventDefault() { this.defaultPrevented = true },
  }
}

export class FakeCustomEvent {
  constructor(type, options = {}) { this.type = type; this.detail = options.detail }
}

// Selectors the scripts query inside elements: a tag name, `[name]` or
// `[name="value"]`. A `data-*` attribute reads through `dataset`, as in a browser.
const SELECTOR = /^(?<tag>[a-z][\w-]*)?(?:\[(?<name>[\w-]+)(?:=["']?(?<value>[^"'\]]*)["']?)?\])?$/

const datasetKey = name => name.slice('data-'.length).replace(/-(\w)/g, (_, letter) => letter.toUpperCase())

export class FakeElement extends Events {
  attributes = {}; dataset = {}; children = []; parent = null
  hidden = false; tabIndex = 0; textContent = ''
  style = { setProperty() {} }
  classList = { toggle() {} }

  constructor(tag = 'div', props = {}) { super(); this.localName = tag; Object.assign(this, props) }

  setAttribute(name, value) { this.attributes[name] = String(value) }
  removeAttribute(name) { delete this.attributes[name] }
  toggleAttribute(name, force = !(name in this.attributes)) {
    if (force) this.attributes[name] = ''
    else delete this.attributes[name]
    return force
  }

  getAttribute(name) {
    if (name.startsWith('data-') && datasetKey(name) in this.dataset) return this.dataset[datasetKey(name)]
    return this.attributes[name] ?? null
  }

  append(...children) {
    for (const child of children) { child.parent = this; this.children.push(child) }
  }

  matches(selector) {
    const parts = SELECTOR.exec(selector)?.groups
    if (!parts) throw new Error(`FakeElement cannot match selector ${selector}`)
    if (parts.tag && parts.tag !== this.localName) return false
    if (!parts.name) return true
    const actual = this.getAttribute(parts.name)
    return actual !== null && (parts.value === undefined || actual === parts.value)
  }

  closest(selector) {
    for (let element = this; element; element = element.parent) if (element.matches(selector)) return element
    return null
  }

  querySelectorAll(selector) {
    return this.children.flatMap(child => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)])
  }

  querySelector(selector) { return this.querySelectorAll(selector)[0] ?? null }

  focus() { document.activeElement = this }
}

// Builds a small tree: element('figure', {}, element('img', { attributes: { src } })).
export function element(tag, props = {}, ...children) {
  const node = new FakeElement(tag, props)
  node.append(...children)
  return node
}

export function fakeDocument(props = {}) {
  return new Events({ hidden: false, hasFocus: () => true, activeElement: null, documentElement: { dataset: {} }, ...props })
}

// A media query list whose `matches` the test flips before emitting `change`.
export const fakeMedia = matches => new Events({ matches })

// setInterval/clearInterval that only record: the test runs `fn` itself.
export function fakeIntervals() {
  const timers = new Map(); let lastId = 0
  return {
    timers,
    setInterval: (fn, ms) => { timers.set(++lastId, { fn, ms }); return lastId },
    clearInterval: id => { timers.delete(id) },
  }
}

// requestAnimationFrame that runs the pending frames only when the test ticks.
export function fakeFrames(step = 16) {
  const frames = new Map(); let lastId = 0; let now = 0
  return {
    frames,
    now: () => now,
    requestAnimationFrame: fn => { frames.set(++lastId, fn); return lastId },
    cancelAnimationFrame: id => { frames.delete(id) },
    tick() {
      now += step
      const pending = [...frames.values()]; frames.clear()
      pending.forEach(fn => fn(now))
    },
  }
}

// Replaces globals for one test and puts the originals back after it, so a
// test never sees another test's fakes, whatever order they run in. Defines
// the properties rather than assigning them, because Node's `navigator` is a
// getter.
export function installGlobals(t, globals) {
  const originals = Object.keys(globals).map(name => [name, Object.getOwnPropertyDescriptor(globalThis, name)])
  t.after(() => {
    for (const [name, descriptor] of originals) {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor)
      else delete globalThis[name]
    }
  })
  for (const [name, value] of Object.entries(globals)) {
    Object.defineProperty(globalThis, name, { value, writable: true, configurable: true, enumerable: true })
  }
}
