import test from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'

const read = path => readFile(new URL(`../../${path}`, import.meta.url), 'utf8')

function cssRules(css) {
  const source = css.replace(/\/\*[\s\S]*?\*\//g, '')
  return [...source.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector, body]) => ({
    selector: selector.trim(),
    declarations: new Map(body.split(';').map(line => line.split(':')).filter(parts => parts.length > 1)
      .map(([property, ...value]) => [property.trim(), value.join(':').trim()])),
  }))
}

class Events {
  listeners = new Map()
  addEventListener(name, fn) { if (!this.listeners.has(name)) this.listeners.set(name, []); this.listeners.get(name).push(fn) }
  dispatchEvent(event) { this.listeners.get(event.type)?.forEach(fn => fn(event)) }
}

// sections/live.css loads after base.css, and `.scene-card` sets its own outline at the
// same specificity as the page-wide :where(...):focus-visible ring, so the ring
// must be restated for the cards or keyboard focus is invisible (WCAG 2.4.7).
test('scene cards show the page focus ring above their program outline', async () => {
  const globalRing = cssRules(await read('styles/base.css'))
    .find(rule => rule.selector.startsWith(':where(') && rule.selector.endsWith(':focus-visible'))
  const sections = cssRules(await read('styles/sections/live.css'))
  const focusIndex = sections.findIndex(rule => rule.selector === '.scene-card:focus-visible')
  assert.notEqual(focusIndex, -1, 'sections/live.css has no .scene-card:focus-visible rule')
  const focus = sections[focusIndex].declarations
  assert.equal(focus.get('outline'), globalRing.declarations.get('outline'))
  assert.equal(focus.get('outline-offset'), globalRing.declarations.get('outline-offset'))
  const lastCardOutline = sections.findLastIndex(rule => rule.selector.startsWith('.scene-card')
    && rule.selector !== '.scene-card:focus-visible'
    && [...rule.declarations.keys()].some(property => property.startsWith('outline')))
  assert.ok(focusIndex > lastCardOutline, 'a later .scene-card rule overrides the focus ring')
})

// WAI-ARIA toggle buttons keep one name and report state only through aria-pressed;
// an action label ("Switch to light") contradicts "pressed" when read together.
test('theme toggle keeps one accessible name and reports dark mode through aria-pressed', async () => {
  const html = await read('index.html')
  const button = html.match(/<button[^>]*id="theme-toggle"[^>]*>/)[0]
  const attributes = new Map([...button.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
  const staticLabel = attributes.get('aria-label')
  assert.equal(staticLabel, 'Dark colour scheme')
  const toggle = Object.assign(new Events(), { setAttribute: (name, value) => attributes.set(name, value) })
  const root = { dataset: { theme: 'light' } }
  const media = Object.assign(new Events(), { matches: true })
  globalThis.window = Object.assign(new Events(), { matchMedia: () => media })
  globalThis.document = { documentElement: root, getElementById: () => toggle }
  globalThis.CustomEvent = class { constructor(type, options = {}) { this.type = type; this.detail = options.detail } }
  globalThis.localStorage = { getItem: () => null, setItem() {} }
  const { initTheme } = await import('../../scripts/theme/scheme.js')

  initTheme()
  assert.deepEqual([attributes.get('aria-label'), attributes.get('aria-pressed')], [staticLabel, 'false'])
  toggle.dispatchEvent({ type: 'click' })
  assert.deepEqual([attributes.get('aria-label'), attributes.get('aria-pressed')], [staticLabel, 'true'])
  toggle.dispatchEvent({ type: 'click' })
  assert.deepEqual([attributes.get('aria-label'), attributes.get('aria-pressed')], [staticLabel, 'false'])
})

// WCAG 2.2.2: the decorative loops need a page-level pause that does not depend
// on the OS reduced-motion setting, and the choice must survive a reload.
test('motion toggle keeps one accessible name, reports the pause through aria-pressed and persists it', async () => {
  const html = await read('index.html')
  const button = html.match(/<button[^>]*id="motion-toggle"[^>]*>/)[0]
  const attributes = new Map([...button.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
  const staticLabel = attributes.get('aria-label')
  assert.equal(staticLabel, 'Pause animations')
  assert.match(html, /localStorage\.getItem\("scenedeck-motion"\) === "off"/, 'the stored pause applies before first paint')
  const toggle = Object.assign(new Events(), { setAttribute: (name, value) => attributes.set(name, value) })
  const root = { dataset: {} }
  const media = Object.assign(new Events(), { matches: false })
  const stored = new Map()
  globalThis.window = Object.assign(new Events(), { matchMedia: () => media })
  globalThis.document = { documentElement: root, getElementById: id => id === 'motion-toggle' ? toggle : null }
  globalThis.CustomEvent = class { constructor(type, options = {}) { this.type = type; this.detail = options.detail } }
  globalThis.localStorage = { getItem: key => stored.get(key) ?? null, setItem: (key, value) => stored.set(key, value), removeItem: key => stored.delete(key) }
  const { initMotion } = await import('../../scripts/chrome/motion.js?motion-toggle')

  initMotion()
  assert.deepEqual([attributes.get('aria-label'), attributes.get('aria-pressed')], [staticLabel, 'false'])
  toggle.dispatchEvent({ type: 'click' })
  assert.deepEqual([attributes.get('aria-label'), attributes.get('aria-pressed')], [staticLabel, 'true'])
  assert.equal(root.dataset.motion, 'off'); assert.equal(stored.get('scenedeck-motion'), 'off')
  toggle.dispatchEvent({ type: 'click' })
  assert.deepEqual([attributes.get('aria-label'), attributes.get('aria-pressed')], [staticLabel, 'false'])
  assert.equal(root.dataset.motion, undefined); assert.equal(stored.has('scenedeck-motion'), false)
})

test('idle regions hold every CSS loop they contain, even against more specific animation rules', async () => {
  const html = await read('index.html')
  const css = cssRules(await read('styles/base.css'))
  const hold = css.find(rule => rule.declarations.get('animation-play-state') === 'paused !important')
  assert.ok(hold, 'base.css pauses animations in idle regions')
  assert.deepEqual(hold.selector.split(',').map(part => part.trim()),
    ['[data-idle] *', '[data-idle] *::before', '[data-idle] *::after'])
  const regions = [...html.matchAll(/<[^>]*\bdata-loops\b[^>]*>/g)].map(([tag]) => tag)
  for (const marker of ['class="deck__status"', 'class="rig"', 'id="live-cards"', 'class="marquee"']) {
    assert.ok(regions.some(tag => tag.includes(marker)), `${marker} is a data-loops region`)
  }
})
