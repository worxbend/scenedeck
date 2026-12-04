import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, FakeCustomEvent, fakeDocument, fakeIntervals, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

function environment(t) {
  const document = fakeDocument()
  const motion = fakeMedia(false)
  const window = new Events({ matchMedia: () => motion })
  const observers = []
  class IntersectionObserver {
    constructor(fn) { this.fn = fn; observers.push(this) }
    observe() {}
    disconnect() { this.disconnected = true }
    intersect(isIntersecting) { this.fn([{ isIntersecting }]) }
  }
  window.IntersectionObserver = IntersectionObserver
  const { timers, setInterval, clearInterval } = fakeIntervals()
  installGlobals(t, { document, window, IntersectionObserver, CustomEvent: FakeCustomEvent, setInterval, clearInterval })
  return { document, motion, observers, timers, load: freshScripts(t) }
}

test('retains intersection across hide/show, follows live reduced-motion changes, disposes timers', async t => {
  const env = environment(t)
  const { whileVisible } = await env.load('activity.js')
  const { timers } = env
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
  const env = environment(t)
  const { whileVisible, holdLoopsWhileIdle, setMotionPaused, motionAllowed } = await env.load('activity.js')
  const { timers } = env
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
