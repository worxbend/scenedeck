import test from 'node:test'
import assert from 'node:assert/strict'
class Events {
  listeners = new Map()
  addEventListener(name, fn) { if (!this.listeners.has(name)) this.listeners.set(name, new Set()); this.listeners.get(name).add(fn) }
  removeEventListener(name, fn) { this.listeners.get(name)?.delete(fn) }
  emit(name) { this.listeners.get(name)?.forEach(fn => fn()) }
}

test('a layer whose WebGL context is lost hides and stops rendering until the context returns', async () => {
  const motion = Object.assign(new Events(), { matches: false })
  globalThis.document = Object.assign(new Events(), { hidden: false, hasFocus: () => true, documentElement: { dataset: {} } })
  globalThis.window = Object.assign(new Events(), { matchMedia: () => motion })
  const raf = new Map(); let id = 0; let now = 0
  globalThis.requestAnimationFrame = fn => { raf.set(++id, fn); return id }
  globalThis.cancelAnimationFrame = id => raf.delete(id)
  const tick = () => { now += 16; const pending = [...raf.values()]; raf.clear(); pending.forEach(fn => fn(now)) }
  const layer = () => {
    const canvas = Object.assign(new Events(), { live: false, setAttribute() { this.live = true }, removeAttribute() { this.live = false } })
    return { canvas, renders: 0, render() { this.renders++ } }
  }
  const network = layer(); const traffic = layer()
  const { driveBackground } = await import('../../scripts/background/driver.js')
  driveBackground([network, traffic], { config: {}, burst: { step: () => 0 } })
  assert.equal(network.canvas.live, true)
  tick()
  network.canvas.emit('webglcontextlost')
  assert.equal(network.canvas.live, false, 'a lost canvas fades out so the CSS fallback shows')
  const lost = network.renders; const trafficRenders = traffic.renders
  tick(); tick(); window.emit('appearance:repaint')
  assert.equal(network.renders, lost, 'no frames are spent on a lost context')
  assert.ok(traffic.renders > trafficRenders, 'the other layer keeps running')
  network.canvas.emit('webglcontextrestored')
  assert.equal(network.canvas.live, true)
  assert.equal(network.renders, lost + 1, 'restoring repaints the layer at once')
  tick(); assert.equal(network.renders, lost + 2)
})
