import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, fakeDocument, fakeFrames, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

test('a layer whose WebGL context is lost hides and stops rendering until the context returns', async t => {
  const motion = fakeMedia(false)
  const window = new Events({ matchMedia: () => motion })
  const { requestAnimationFrame, cancelAnimationFrame, tick } = fakeFrames()
  installGlobals(t, { document: fakeDocument(), window, requestAnimationFrame, cancelAnimationFrame })
  const layer = () => {
    const canvas = new Events({ live: false, setAttribute() { this.live = true }, removeAttribute() { this.live = false } })
    return { canvas, renders: 0, render() { this.renders++ } }
  }
  const network = layer(); const traffic = layer()
  const { driveBackground } = await freshScripts(t)('background/driver.js')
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
