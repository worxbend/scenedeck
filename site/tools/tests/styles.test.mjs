import test from 'node:test'
import assert from 'node:assert/strict'
import { readFile, readdir } from 'node:fs/promises'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

const SITE = fileURLToPath(new URL('../../', import.meta.url))
const STYLES = join(SITE, 'styles')

async function cssFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true })
  const nested = await Promise.all(entries.map(entry => {
    const path = join(directory, entry.name)
    return entry.isDirectory() ? cssFiles(path) : entry.name.endsWith('.css') ? [path] : []
  }))
  return nested.flat()
}

// Stylesheet paths in the order index.html links them, which is the cascade order.
const linkedStylesheets = html => [...html.matchAll(/<link rel="stylesheet" href="\.\/(styles\/[^"?]+)/g)].map(match => match[1])

// The page links each stylesheet itself: an unlinked file is dead, and the
// layers must load tokens, base, components, sections so later layers win ties.
test('index.html links every stylesheet once, layer by layer', async () => {
  const html = await readFile(join(SITE, 'index.html'), 'utf8')
  const linked = linkedStylesheets(html)
  const files = (await cssFiles(STYLES)).map(path => relative(SITE, path))
  assert.deepEqual([...linked].sort(), [...files].sort())
  assert.deepEqual(linked.slice(0, 2), ['styles/tokens.css', 'styles/base.css'])
  const layer = path => path.startsWith('styles/components/') ? 0 : 1
  const rest = linked.slice(2).map(layer)
  assert.deepEqual(rest, [...rest].sort(), 'components load before sections')
})

async function scriptSources(directory) {
  const entries = await readdir(directory, { withFileTypes: true })
  const nested = await Promise.all(entries.map(entry => {
    const path = join(directory, entry.name)
    return entry.isDirectory() ? scriptSources(path) : entry.name.endsWith('.js') ? [readFile(path, 'utf8')] : []
  }))
  return Promise.all(nested.flat())
}

// Class names the page can carry: static markup, script templates and classList
// calls. Interpolated names (`tag--${role}`) are left out on purpose, so each
// variant a stylesheet styles must also be written out somewhere.
function classVocabulary(sources) {
  const names = new Set()
  for (const source of sources) {
    for (const [, list] of source.matchAll(/\bclass(?:Name\s*=\s*|=)["'`]([^"'`]*)["'`]/g)) {
      for (const name of list.split(/\s+/)) if (name && !name.includes('${')) names.add(name)
    }
    for (const [, name] of source.matchAll(/classList\.(?:add|toggle|remove)\(\s*["']([^"']+)["']/g)) names.add(name)
  }
  return names
}

function selectorsOf(css) {
  const rules = css.replace(/\/\*[\s\S]*?\*\//g, '').replace(/@keyframes[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, '')
  return [...rules.matchAll(/([^{};]+)\{/g)].map(([, prelude]) => prelude.trim()).filter(prelude => !prelude.startsWith('@'))
}

// A static check, not a DOM match: every class, id and data attribute a selector
// names must exist in the markup or the scripts. It catches rules left behind
// when markup goes; it cannot prove that a descendant combination ever occurs.
test('every class, id and data attribute in a selector exists in the page or its scripts', async () => {
  const html = await readFile(join(SITE, 'index.html'), 'utf8')
  const scripts = (await scriptSources(join(SITE, 'scripts'))).join('\n')
  const classes = classVocabulary([html, scripts])
  const ids = new Set([...html.matchAll(/\bid="([^"]+)"/g)].map(([, id]) => id))
  const hasData = name => html.includes(name) || scripts.includes(name)
    || scripts.includes(`dataset.${name.slice('data-'.length).replace(/-(\w)/g, (_, letter) => letter.toUpperCase())}`)
  const unmatched = []
  for (const path of await cssFiles(STYLES)) {
    const file = relative(SITE, path)
    for (const selector of selectorsOf(await readFile(path, 'utf8'))) {
      for (const [, name] of selector.matchAll(/\.(-?[_a-zA-Z][\w-]*)/g)) if (!classes.has(name)) unmatched.push(`${file}: .${name}`)
      for (const [, name] of selector.matchAll(/#(-?[_a-zA-Z][\w-]*)/g)) if (!ids.has(name)) unmatched.push(`${file}: #${name}`)
      for (const [, name] of selector.matchAll(/\[(data-[\w-]+)/g)) if (!hasData(name)) unmatched.push(`${file}: [${name}]`)
    }
  }
  assert.deepEqual([...new Set(unmatched)], [])
})

// base.css owns the page-wide reduced-motion policy; a file whose loops need a
// resting frame of their own keeps those overrides together in one block.
test('each stylesheet has at most one reduced-motion block', async () => {
  for (const path of await cssFiles(STYLES)) {
    const blocks = (await readFile(path, 'utf8')).match(/@media \(prefers-reduced-motion: reduce\)/g) ?? []
    assert.ok(blocks.length <= 1, `${relative(SITE, path)} has ${blocks.length} reduced-motion blocks`)
  }
})

// Colours live in tokens.css, where both schemes and the retint can see them.
// The one exception is the opaque stop of a mask, whose colour never shows.
test('stylesheets outside tokens.css use colour tokens, not hex literals', async () => {
  const literals = []
  for (const path of await cssFiles(STYLES)) {
    const file = relative(SITE, path)
    if (file === 'styles/tokens.css') continue
    const css = (await readFile(path, 'utf8')).replace(/\/\*[\s\S]*?\*\//g, '')
    for (const [, property, value] of css.matchAll(/([\w-]+)\s*:([^;{}]+);/g)) {
      const hexes = value.match(/#[0-9a-f]{3,8}\b/gi) ?? []
      const maskStops = property === 'mask-image' && hexes.every(hex => hex === '#000')
      if (hexes.length && !maskStops) literals.push(`${file}: ${property}:${value}`)
    }
  }
  assert.deepEqual(literals, [])
})

// Rules in page order, each tagged with the @media prelude it sits in.
function cascade(sheets) {
  const rules = []
  for (const css of sheets) {
    const source = css.replace(/\/\*[\s\S]*?\*\//g, '').replace(/@keyframes[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, '')
    const open = []
    let text = ''
    for (const char of source) {
      if (char === '{') { open.push(text.trim()); text = '' }
      else if (char === '}') {
        const prelude = open.pop()
        if (prelude !== undefined && !prelude.startsWith('@')) {
          const properties = text.split(';').map(line => line.split(':')[0].trim()).filter(Boolean)
          const media = open.filter(outer => outer.startsWith('@media')).join(' ')
          for (const selector of prelude.split(',')) rules.push({ selector: selector.trim(), media, properties })
        }
        text = ''
      } else text += char
    }
  }
  return rules
}

// A coarse-pointer override must come after the base rule it enlarges: the
// same selector later in the cascade would silently win the tie.
test('coarse-pointer touch targets are not overridden later in the cascade', async () => {
  const html = await readFile(join(SITE, 'index.html'), 'utf8')
  const linked = linkedStylesheets(html)
  const rules = cascade(await Promise.all(linked.map(path => readFile(join(SITE, path), 'utf8'))))
  const overridden = []
  rules.forEach((touch, index) => {
    if (touch.media !== '@media (pointer: coarse)') return
    for (const later of rules.slice(index + 1)) {
      const property = later.media === '' && later.selector === touch.selector
        && later.properties.find(name => touch.properties.includes(name))
      if (property) overridden.push(`${touch.selector} { ${property} }`)
    }
  })
  assert.deepEqual(overridden, [])
})
