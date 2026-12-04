import test from 'node:test'
import assert from 'node:assert/strict'
import { access, appendFile, mkdtemp, readFile, readdir, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { spawnSync } from 'node:child_process'

const TOOLS = fileURLToPath(new URL('../', import.meta.url))
const VENDOR = fileURLToPath(new URL('../../vendor/', import.meta.url))

async function filesUnder(root, directory = root) {
  const entries = await readdir(directory, { withFileTypes: true })
  const nested = await Promise.all(entries.map(entry => {
    const path = join(directory, entry.name)
    return entry.isDirectory() ? filesUnder(root, path) : [relative(root, path)]
  }))
  return nested.flat()
}

// Every path that is missing from one tree or differs in bytes, sorted.
async function treeDifferences(expected, actual) {
  const paths = [...new Set([...await filesUnder(expected), ...await filesUnder(actual)])].sort()
  const differing = await Promise.all(paths.map(async path => {
    const [left, right] = await Promise.all([expected, actual].map(root => readFile(join(root, path)).catch(() => null)))
    return left && right && left.equals(right) ? null : path
  }))
  return differing.filter(Boolean)
}

const installed = await access(join(TOOLS, 'node_modules/esbuild')).then(() => true, () => false)
// CI always runs npm ci first, so a missing toolchain there is a failure, not a skip.
const skip = installed || process.env.CI ? false : 'run npm ci --ignore-scripts in site/tools first'

// provenance.json is written by the same run that writes the bundles, so it
// cannot vouch for them. Rebuilding from the integrity-checked lock can.
test('committed vendor tree rebuilds byte for byte from the locked packages', { skip }, async t => {
  const work = await mkdtemp(join(tmpdir(), 'scenedeck-vendor-test-'))
  try {
    const out = join(work, 'vendor')
    const result = spawnSync(process.execPath, [join(TOOLS, 'vendor.mjs'), out], { encoding: 'utf8' })
    assert.equal(result.status, 0, result.stdout + result.stderr)
    assert.deepEqual(await treeDifferences(VENDOR, out), [])

    await t.test('a tampered bundle no longer matches', async () => {
      await appendFile(join(out, 'three.min.js'), '\n;globalThis.tampered = true\n')
      assert.deepEqual(await treeDifferences(VENDOR, out), ['three.min.js'])
    })
  } finally { await rm(work, { recursive: true, force: true }) }
})
