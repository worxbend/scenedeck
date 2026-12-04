import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, FakeElement, fakeDocument, fakeIntervals, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

// The demos write their markup through innerHTML and then look up the meters
// it contains, so this element hands back one fake meter per rendered meter.
class DemoElement extends FakeElement {
  meters = []
  querySelectorAll(selector) { return selector === '[data-deck-meter]' ? this.meters : [] }
  querySelector() { return new DemoElement() }
  set innerHTML(html) {
    this.meters = [...html.matchAll(/data-deck-meter/g)].map(() => ({ children: Array.from({ length: 8 }, () => new DemoElement()) }))
  }
}

test('real deck, mixer and Stats callbacks stop hidden/offscreen, resume, and do not leak on page swap', async t => {
  const motion = fakeMedia(false)
  const observers = []
  class IntersectionObserver {
    constructor(callback) { this.callback = callback; observers.push(this) }
    observe(element) { this.element = element }
    disconnect() { this.disconnected = true }
    intersect(isIntersecting) { if (!this.disconnected) this.callback([{ isIntersecting }]) }
  }
  const window = new Events({ matchMedia: () => motion, IntersectionObserver })
  const elements = new Map(['deck-screen','mixer','gauges','counters','stats','chart-bitrate-now','chart-frame-now','chart-bitrate','chart-bitrate-area','chart-frame','chart-frame-area'].map(id => [id, new DemoElement()]))
  const pages = ['live','mixer','stats'].map(page => new DemoElement('button', { dataset: { page } }))
  const document = fakeDocument({
    documentElement: { dataset: { theme: 'dark' } },
    getElementById: id => elements.get(id),
    querySelectorAll: selector => selector === '.deck__page' ? pages : [],
    querySelector: () => new DemoElement(), createElement: () => new DemoElement(),
  })
  const { timers, setInterval, clearInterval } = fakeIntervals()
  installGlobals(t, { window, document, IntersectionObserver, setInterval, clearInterval,
    getComputedStyle: () => ({ getPropertyValue: () => '#000000' }) })
  const load = freshScripts(t)
  const { initDeck } = await load('demos/deck.js')
  const { initMixer } = await load('demos/mixer.js')
  const { initStats } = await load('demos/stats.js')
  initDeck(); initMixer(); initStats()
  observers.forEach(observer => observer.intersect(true))
  assert.deepEqual([...timers.values()].map(timer => timer.ms).sort((a,b) => a-b), [100,110,1000,1400])
  timers.forEach(timer => timer.fn())
  document.hidden = true; document.emit('visibilitychange'); assert.equal(timers.size, 0)
  document.hidden = false; document.emit('visibilitychange'); assert.equal(timers.size, 4)
  observers.forEach(observer => observer.intersect(false)); assert.equal(timers.size, 0)
  observers.forEach(observer => observer.intersect(true)); assert.equal(timers.size, 4)
  motion.matches = true; motion.emit('change'); assert.equal(timers.size, 0)
  pages[1].emit('click'); observers.forEach(observer => observer.intersect(true)); assert.equal(timers.size, 0)
  motion.matches = false; motion.emit('change'); assert.equal(timers.size, 4)
  pages[0].emit('click'); observers.forEach(observer => observer.intersect(true)); assert.equal(timers.size, 4)
  pages[2].emit('click'); assert.equal(timers.size, 3)
  document.hidden = true; document.emit('visibilitychange'); assert.equal(timers.size, 0)
})
