import test from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { Events, FakeCustomEvent, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

test('selected accent roles follow manual and system theme changes in both directions', async t => {
  const css = await readFile(new URL('../../styles/tokens.css', import.meta.url), 'utf8')
  const accents = [...css.matchAll(/--acc-[\w-]+:\s*(#[0-9a-f]{6})/gi)].map(match => match[1])
  assert.equal(accents.length, 7)
  // The AA lift is checked against the surfaces the page really paints, read
  // from the same tokens the browser uses: the page and its panel backgrounds.
  const selectors = { light: ':root', dark: ':root\\[data-theme="dark"\\]' }
  const backgrounds = ['--md-surface', '--md-surface-container', '--md-surface-container-high']
  const surfaces = Object.fromEntries(Object.entries(selectors).map(([theme, selector]) => {
    const block = css.match(new RegExp(`${selector}\\s*\\{([^}]*)\\}`))[1]
    return [theme, Object.fromEntries(backgrounds.map(name => [name, block.match(new RegExp(`${name}:\\s*(#[0-9a-f]{6})`, 'i'))[1]]))]
  }))
  assert.notEqual(surfaces.light['--md-surface'], surfaces.dark['--md-surface'])
  const values = new Map()
  const root = { dataset: { theme: 'light' }, style: { setProperty: (key, value) => values.set(key, value) } }
  const toggle = new Events({ setAttribute() {} })
  const system = fakeMedia(false)
  const motion = fakeMedia(true)
  let stored = null
  installGlobals(t, {
    window: new Events({ matchMedia: query => query.includes('reduced-motion') ? motion : system }),
    document: { documentElement: root, getElementById: () => toggle },
    CustomEvent: FakeCustomEvent,
    localStorage: { getItem: () => stored, setItem: (_, value) => { stored = value } },
    getComputedStyle: () => ({ getPropertyValue: key => surfaces[root.dataset.theme][key] ?? '' }),
  })
  const load = freshScripts(t)
  const { applyAccent } = await load('theme/accent.js')
  const { initTheme } = await load('theme/scheme.js')
  const { contrast } = await load('theme/color.js')
  initTheme()
  const assertAA = theme => {
    for (const [name, background] of Object.entries(surfaces[theme])) {
      const ratio = contrast(values.get('--md-primary'), background)
      assert.ok(ratio >= 4.5, `${theme} --md-primary ${values.get('--md-primary')} on ${name} ${background}: ${ratio.toFixed(2)}:1`)
    }
  }
  const roles = () => [...values].filter(([key]) => key.startsWith('--md-'))
  for (const hex of accents) {
    root.dataset.theme = 'dark'; applyAccent(hex); const dark = roles()
    root.dataset.theme = 'light'; applyAccent(hex); const light = roles()
    toggle.dispatchEvent({ type: 'click' })
    assert.deepEqual(roles(), dark, `${hex}: light -> dark`)
    assertAA('dark')
    toggle.dispatchEvent({ type: 'click' })
    assert.deepEqual(roles(), light, `${hex}: dark -> light`)
    assertAA('light')
    stored = null
    system.dispatchEvent({ type: 'change', matches: true }); assert.deepEqual(roles(), dark)
    system.dispatchEvent({ type: 'change', matches: false }); assert.deepEqual(roles(), light)
  }
})
