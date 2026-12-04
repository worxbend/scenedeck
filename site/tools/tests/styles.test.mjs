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

// The page links each stylesheet itself: an unlinked file is dead, and the
// layers must load tokens, base, components, sections so later layers win ties.
test('index.html links every stylesheet once, layer by layer', async () => {
  const html = await readFile(join(SITE, 'index.html'), 'utf8')
  const linked = [...html.matchAll(/<link rel="stylesheet" href="\.\/(styles\/[^"?]+)/g)].map(match => match[1])
  const files = (await cssFiles(STYLES)).map(path => relative(SITE, path))
  assert.deepEqual([...linked].sort(), [...files].sort())
  assert.deepEqual(linked.slice(0, 2), ['styles/tokens.css', 'styles/base.css'])
  const layer = path => path.startsWith('styles/components/') ? 0 : 1
  const rest = linked.slice(2).map(layer)
  assert.deepEqual(rest, [...rest].sort(), 'components load before sections')
})
