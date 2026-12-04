import test from 'node:test'
import assert from 'node:assert/strict'

class Events {
  listeners = new Map()
  addEventListener(name, fn) { if (!this.listeners.has(name)) this.listeners.set(name, new Set()); this.listeners.get(name).add(fn) }
  removeEventListener(name, fn) { this.listeners.get(name)?.delete(fn) }
  emit(name) { this.listeners.get(name)?.forEach(fn => fn()) }
}

function environment() {
  const document = Object.assign(new Events(), { hidden: false, hasFocus: () => true, documentElement: { dataset: {} } })
  const motion = Object.assign(new Events(), { matches: false })
  const window = Object.assign(new Events(), { matchMedia: () => motion, dispatchEvent(event) { this.emit(event.type) } })
  const observers = []
  class IntersectionObserver {
    constructor(fn) { this.fn = fn; observers.push(this) }
    observe() {}
    disconnect() { this.disconnected = true }
    intersect(isIntersecting) { this.fn([{ isIntersecting }]) }
  }
  window.IntersectionObserver = IntersectionObserver
  return { document, motion, window, IntersectionObserver, observers }
}

test('retains intersection across hide/show, follows live reduced-motion changes, disposes timers', async t => {
  const env = environment()
  const previous = Object.fromEntries(['document', 'window', 'IntersectionObserver', 'setInterval', 'clearInterval'].map(name => [name, globalThis[name]]))
  t.after(() => Object.assign(globalThis, previous))
  Object.assign(globalThis, { document: env.document, window: env.window, IntersectionObserver: env.IntersectionObserver })
  const timers = new Map(); let id = 0
  globalThis.setInterval = fn => { timers.set(++id, fn); return id }
  globalThis.clearInterval = key => timers.delete(key)
  const { whileVisible } = await import('../../scripts/activity.js')
  const dispose = whileVisible({}, 100, () => {})
  assert.equal(timers.size, 0)
  env.observers[0].intersect(true); assert.equal(timers.size, 1)
  env.document.hidden = true; env.document.emit('visibilitychange'); assert.equal(timers.size, 0)
  env.document.hidden = false; env.document.emit('visibilitychange'); assert.equal(timers.size, 1)
  env.document.emit('visibilitychange'); assert.equal(timers.size, 1)
  env.motion.matches = true; env.motion.emit('change'); assert.equal(timers.size, 0)
  env.motion.matches = false; env.motion.emit('change'); assert.equal(timers.size, 1)
  env.observers[0].intersect(false); assert.equal(timers.size, 0)
  env.document.emit('visibilitychange'); assert.equal(timers.size, 0)
  env.observers[0].intersect(true); assert.equal(timers.size, 1)
  dispose(); assert.equal(timers.size, 0)
  env.motion.emit('change'); env.document.emit('visibilitychange'); assert.equal(timers.size, 0)
  assert.equal(env.observers[0].disconnected, true)
})

test('the visitor motion pause stops intervals and holds CSS loops like reduced motion does', async t => {
  const env = environment()
  const previous = Object.fromEntries(['document', 'window', 'IntersectionObserver', 'CustomEvent', 'setInterval', 'clearInterval'].map(name => [name, globalThis[name]]))
  t.after(() => Object.assign(globalThis, previous))
  Object.assign(globalThis, { document: env.document, window: env.window, IntersectionObserver: env.IntersectionObserver,
    CustomEvent: class { constructor(type) { this.type = type } } })
  const timers = new Map(); let id = 0
  globalThis.setInterval = fn => { timers.set(++id, fn); return id }
  globalThis.clearInterval = key => timers.delete(key)
  const { whileVisible, holdLoopsWhileIdle, setMotionPaused, motionAllowed } = await import('../../scripts/activity.js?motion-pause')
  const attributes = new Set()
  const region = { toggleAttribute: (name, on) => on ? attributes.add(name) : attributes.delete(name) }
  whileVisible({}, 100, () => {})
  holdLoopsWhileIdle(region)
  assert.ok(attributes.has('data-idle'), 'loops hold until the region is known to be on screen')
  env.observers.forEach(observer => observer.intersect(true))
  assert.equal(timers.size, 1); assert.ok(!attributes.has('data-idle'))
  setMotionPaused(true)
  assert.equal(env.document.documentElement.dataset.motion, 'off'); assert.equal(motionAllowed(), false)
  assert.equal(timers.size, 0); assert.ok(attributes.has('data-idle'))
  setMotionPaused(false)
  assert.equal(env.document.documentElement.dataset.motion, undefined); assert.equal(motionAllowed(), true)
  assert.equal(timers.size, 1); assert.ok(!attributes.has('data-idle'))
  env.observers[1].intersect(false)
  assert.ok(attributes.has('data-idle'), 'an off-screen region holds its loops'); assert.equal(timers.size, 1)
})
