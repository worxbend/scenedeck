import test from 'node:test'
import assert from 'node:assert/strict'
import { element, fakeDocument, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

const METHODS = ['snap', 'flatpak', 'appimage', 'binary', 'source']

// The install patchbay as index.html ships it: the first tab selected, the
// others out of the tab order, and only the first pane shown.
async function patchbay(t) {
  const tabs = METHODS.map((method, i) => element('button', {
    id: `tab-${method}`, tabIndex: i === 0 ? 0 : -1,
    attributes: { role: 'tab', 'aria-controls': `pane-${method}`, 'aria-selected': String(i === 0) },
  }, element('span', { textContent: method })))
  const panes = new Map(METHODS.map((method, i) => [`pane-${method}`, element('div', { hidden: i !== 0 })]))
  const list = element('div', { attributes: { role: 'tablist' } }, ...tabs)
  const document = fakeDocument({
    querySelector: selector => (selector === '.patchbay__tabs' ? list : null),
    getElementById: id => panes.get(id),
  })
  installGlobals(t, { document })
  const { initTabs } = await freshScripts(t)('chrome/tabs.js')
  initTabs()
  const tab = method => tabs[METHODS.indexOf(method)]
  return {
    document, list, tab,
    press: key => list.emit('keydown', { key }),
    // Everything a keyboard or screen-reader user can observe about the selection.
    state: () => ({
      selected: METHODS.filter(method => tab(method).getAttribute('aria-selected') === 'true'),
      inTabOrder: METHODS.filter(method => tab(method).tabIndex === 0),
      shown: METHODS.filter(method => !panes.get(`pane-${method}`).hidden),
      focused: METHODS.find(method => document.activeElement === tab(method)),
    }),
  }
}

const only = method => ({ selected: [method], inTabOrder: [method], shown: [method], focused: method })

test('arrow keys move the selection, the tab stop, the shown pane and focus, wrapping at both ends', async t => {
  const { tab, press, state } = await patchbay(t)
  tab('snap').focus()
  assert.equal(press('ArrowDown'), false, 'a handled key does not scroll the page')
  assert.deepEqual(state(), only('flatpak'))
  press('ArrowRight')
  assert.deepEqual(state(), only('appimage'))
  press('ArrowUp'); press('ArrowLeft')
  assert.deepEqual(state(), only('snap'))
  press('ArrowLeft')
  assert.deepEqual(state(), only('source'), 'moving back from the first tab wraps to the last')
  press('ArrowDown')
  assert.deepEqual(state(), only('snap'), 'moving on from the last tab wraps to the first')
})

test('Home and End jump to the first and the last tab', async t => {
  const { tab, press, state } = await patchbay(t)
  tab('appimage').focus()
  press('End')
  assert.deepEqual(state(), only('source'))
  press('Home')
  assert.deepEqual(state(), only('snap'))
})

test('a click on any part of a tab selects that tab', async t => {
  const { list, tab, state } = await patchbay(t)
  list.emit('click', { target: tab('binary').children[0] })
  assert.deepEqual(state(), only('binary'))
})

test('other keys, and keys pressed while focus is outside the tabs, change nothing', async t => {
  const { document, tab, press, state } = await patchbay(t)
  const initial = { selected: ['snap'], inTabOrder: ['snap'], shown: ['snap'], focused: undefined }
  assert.equal(press('ArrowDown'), true, 'with focus outside the tabs, arrow keys keep their default action')
  assert.deepEqual(state(), initial)
  tab('snap').focus()
  assert.equal(press('Tab'), true)
  assert.equal(press('Enter'), true)
  assert.deepEqual(state(), { ...initial, focused: 'snap' })
  document.activeElement = null
  press('End')
  assert.deepEqual(state(), initial)
})
