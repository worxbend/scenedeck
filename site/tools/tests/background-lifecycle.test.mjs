import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, fakeDocument, fakeFrames, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

test('background starts static, follows live motion changes, pauses hidden/blurred and resumes once', async t => {
  const motion = fakeMedia(true)
  const document = fakeDocument()
  const window = new Events({ matchMedia: () => motion })
  const { frames: raf, requestAnimationFrame, cancelAnimationFrame } = fakeFrames()
  installGlobals(t, { document, window, requestAnimationFrame, cancelAnimationFrame })
  let paints = 0
  const activity = []
  const layer = { render: () => paints++, activity: active => activity.push(active), canvas: new Events({ setAttribute() {} }) }
  const { driveBackground } = await freshScripts(t)('background/driver.js')
  assert.equal(typeof driveBackground, 'function')
  driveBackground([layer], { config: {}, burst: { step: () => 0 } })
  assert.equal(activity.at(-1), false)
  assert.equal(raf.size, 0); assert.ok(paints > 0)
  motion.matches = false; motion.emit('change'); assert.equal(raf.size, 1)
  document.hidden = true; document.emit('visibilitychange'); assert.equal(raf.size, 0)
  const hiddenPaints = paints
  window.emit('appearance:repaint'); assert.equal(paints, hiddenPaints)
  document.hidden = false; document.emit('visibilitychange'); assert.equal(raf.size, 1)
  window.emit('blur'); assert.equal(raf.size, 0)
  document.emit('visibilitychange'); assert.equal(raf.size, 0)
  window.emit('focus'); window.emit('focus'); assert.equal(raf.size, 1)
  motion.matches = true; motion.emit('change'); assert.equal(raf.size, 0)
  window.emit('appearance:repaint'); assert.ok(paints > hiddenPaints)
})
