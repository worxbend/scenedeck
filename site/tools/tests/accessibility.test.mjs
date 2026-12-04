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

// sections.css loads after base.css, and `.scene-card` sets its own outline at the
// same specificity as the page-wide :where(...):focus-visible ring, so the ring
// must be restated for the cards or keyboard focus is invisible (WCAG 2.4.7).
test('scene cards show the page focus ring above their program outline', async () => {
  const globalRing = cssRules(await read('styles/base.css'))
    .find(rule => rule.selector.startsWith(':where(') && rule.selector.endsWith(':focus-visible'))
  const sections = cssRules(await read('styles/sections.css'))
  const focusIndex = sections.findIndex(rule => rule.selector === '.scene-card:focus-visible')
  assert.notEqual(focusIndex, -1, 'sections.css has no .scene-card:focus-visible rule')
  const focus = sections[focusIndex].declarations
  assert.equal(focus.get('outline'), globalRing.declarations.get('outline'))
  assert.equal(focus.get('outline-offset'), globalRing.declarations.get('outline-offset'))
  const lastCardOutline = sections.findLastIndex(rule => rule.selector.startsWith('.scene-card')
    && rule.selector !== '.scene-card:focus-visible'
    && [...rule.declarations.keys()].some(property => property.startsWith('outline')))
  assert.ok(focusIndex > lastCardOutline, 'a later .scene-card rule overrides the focus ring')
})
