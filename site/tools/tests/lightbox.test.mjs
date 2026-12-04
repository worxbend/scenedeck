import test from 'node:test'
import assert from 'node:assert/strict'
import { element, fakeDocument, fakeFrames, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

const SHOTS = [
  { src: './assets/live.webp', alt: 'The Live page', caption: '\n  Live — scenes and outputs\n' },
  { src: './assets/inventory.webp', alt: 'The Inventory page', caption: 'Inventory — assign roles' },
  { src: './assets/settings.webp', alt: 'The Settings page', caption: 'Settings — connection and safety' },
]

// The screenshot strip and the <dialog> viewer as index.html builds them.
// showModal and close stand in for the browser's dialog, which fires `close`.
async function gallery(t) {
  const figures = SHOTS.map(({ src, alt, caption }) => element('figure', {},
    element('button', {}, element('img', { attributes: { src, alt } })),
    element('figcaption', { textContent: caption })))
  const buttons = figures.map(figure => figure.children[0])
  const image = element('img')
  const caption = element('figcaption')
  const count = element('p')
  const controls = {
    close: element('button', { dataset: { close: '' } }, element('svg')),
    previous: element('button', { dataset: { step: '-1' } }, element('svg')),
    next: element('button', { dataset: { step: '1' } }, element('svg')),
  }
  const frame = element('figure', {}, image, caption)
  const dialog = element('dialog', {
    open: false,
    showModal() { this.open = true },
    close() { this.open = false; this.emit('close') },
  }, frame, controls.close, controls.previous, controls.next, count)
  const ids = new Map([['lightbox', dialog], ['lightbox-img', image], ['lightbox-cap', caption], ['lightbox-count', count]])
  const document = fakeDocument({
    getElementById: id => ids.get(id),
    querySelectorAll: selector => (selector === '.shot__open' ? buttons : []),
  })
  const { requestAnimationFrame, tick } = fakeFrames()
  installGlobals(t, { document, requestAnimationFrame })
  const { initLightbox } = await freshScripts(t)('chrome/lightbox.js')
  initLightbox()
  return {
    document, dialog, buttons, controls, frame, tick,
    press: key => dialog.emit('keydown', { key }),
    click: target => dialog.emit('click', { target }),
    shown: () => ({ src: image.src, alt: image.alt, caption: caption.textContent, count: count.textContent }),
  }
}

test('a thumbnail opens the viewer on its own shot with the trimmed caption and position', async t => {
  const { dialog, buttons, shown } = await gallery(t)
  buttons[1].emit('click')
  assert.equal(dialog.open, true)
  assert.deepEqual(shown(), { src: './assets/inventory.webp', alt: 'The Inventory page', caption: 'Inventory — assign roles', count: '2 of 3' })
  dialog.close()
  buttons[0].emit('click')
  assert.equal(shown().caption, 'Live — scenes and outputs')
})

test('arrow keys step through the shots and wrap at both ends', async t => {
  const { buttons, press, shown } = await gallery(t)
  buttons[2].emit('click')
  assert.equal(press('ArrowRight'), false, 'a handled arrow does not scroll the page behind')
  assert.equal(shown().count, '1 of 3', 'the last shot steps on to the first')
  assert.equal(press('ArrowLeft'), false)
  assert.equal(shown().count, '3 of 3', 'the first shot steps back to the last')
  press('ArrowLeft')
  assert.deepEqual(shown(), { src: './assets/inventory.webp', alt: 'The Inventory page', caption: 'Inventory — assign roles', count: '2 of 3' })
  assert.equal(press('Escape'), true, 'Escape is left to the dialog itself')
})

test('the previous and next buttons step through the shots, even when the click lands on their icon', async t => {
  const { dialog, buttons, controls, click, shown } = await gallery(t)
  buttons[0].emit('click')
  click(controls.previous.children[0])
  assert.equal(shown().count, '3 of 3')
  click(controls.next)
  click(controls.next.children[0])
  assert.equal(shown().count, '2 of 3')
  assert.equal(dialog.open, true, 'stepping never closes the viewer')
})

test('the backdrop and the close button close the viewer, a click on the shot does not', async t => {
  const { dialog, buttons, controls, frame, click } = await gallery(t)
  buttons[0].emit('click')
  click(frame.children[0])
  click(frame)
  assert.equal(dialog.open, true)
  click(dialog)
  assert.equal(dialog.open, false, 'a click on the dialog itself is a click on the backdrop')
  buttons[0].emit('click')
  click(controls.close.children[0])
  assert.equal(dialog.open, false)
})

test('closing returns focus to the thumbnail of the shot on screen, again after the next frame', async t => {
  const { document, dialog, buttons, press, tick } = await gallery(t)
  buttons[0].emit('click')
  press('ArrowRight')
  dialog.close()
  assert.equal(document.activeElement, buttons[1], 'focus goes to the shot being viewed, not the one that opened it')
  document.activeElement = buttons[0]
  tick()
  assert.equal(document.activeElement, buttons[1], 'the next frame wins over the dialog restoring focus to the opener')
})
