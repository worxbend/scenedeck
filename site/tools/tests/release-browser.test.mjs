import test from 'node:test'
import assert from 'node:assert/strict'
import { FakeElement, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

const marker = dataset => new FakeElement('a', { dataset })

test('real browser refresh preserves offline fallbacks and reconciles partial assets, commands and JSON-LD', async t => {
  const badge = marker({}); badge.textContent = 'v0.4.0'
  const appimage = marker({ releaseAsset: 'appimage-arm64' })
  const flatpak = marker({ releaseAsset: 'flatpak-amd64' }); flatpak.setAttribute('href', 'old-flatpak')
  const required = marker({ releaseRequires: 'flatpak-amd64' })
  const unavailable = marker({ releaseUnavailable: 'flatpak' })
  const command = marker({ releaseCommand: 'flatpak-install' }); command.lastChild = { nodeValue: ' old command' }
  const copy = marker({ releaseCopy: 'flatpak-install' })
  const page = marker({})
  const json = { textContent: '{"softwareVersion":"0.4.0","name":"SceneDeck"}' }
  const groups = {
    '[data-release-version]': [badge], '[data-release-asset]': [appimage,flatpak],
    '[data-release-requires]': [required], '[data-release-unavailable]': [unavailable],
    '[data-release-command]': [command], '[data-release-copy]': [copy], '[data-release-page]': [page],
  }
  let queries = 0
  installGlobals(t, {
    window: { matchMedia: () => ({ matches: false }) },
    document: { querySelectorAll: selector => { queries++; return groups[selector] }, querySelector: () => json },
    fetch: undefined,
  })
  const { refreshRelease } = await freshScripts(t)('release/refresh.js')
  for (const fetchImpl of [async () => { throw new Error('offline') }, async () => new Response('', { status: 429 }), async () => new Response('{bad json'), async () => new Response(JSON.stringify({ tag_name: 'v1.2.3', assets: null }))]) {
    globalThis.fetch = fetchImpl
    await refreshRelease()
    assert.equal(queries, 0); assert.equal(badge.textContent, 'v0.4.0')
  }
  const name = 'scenedeck-1.2.3-linux-arm64.AppImage'
  globalThis.fetch = async () => new Response(JSON.stringify({ tag_name: 'v1.2.3', assets: [{ name, browser_download_url: `https://github.com/worxbend/scenedeck/releases/download/v1.2.3/${name}` }] }))
  await refreshRelease()
  assert.equal(badge.textContent, 'v1.2.3')
  assert.equal(appimage.hidden, false); assert.match(appimage.getAttribute('href'), /v1\.2\.3/)
  assert.equal(flatpak.hidden, true); assert.equal(flatpak.getAttribute('href'), null)
  assert.equal(required.hidden, true); assert.equal(unavailable.hidden, false)
  assert.equal(command.lastChild.nodeValue, ' '); assert.equal(copy.getAttribute('data-copy'), '')
  assert.equal(JSON.parse(json.textContent).softwareVersion, '1.2.3')
  assert.equal(JSON.parse(json.textContent).downloadUrl, 'https://github.com/worxbend/scenedeck/releases/tag/v1.2.3')
  assert.match(page.href, /\/tag\/v1\.2\.3$/)
})

test('a malformed JSON-LD block skips the refresh quietly and keeps every authored link', async t => {
  const badge = marker({}); badge.textContent = 'v0.4.0'
  const json = { textContent: '{bad' }
  const name = 'scenedeck-1.2.3-linux-arm64.AppImage'
  installGlobals(t, {
    window: { matchMedia: () => ({ matches: false }) },
    document: { querySelectorAll: selector => (selector === '[data-release-version]' ? [badge] : []), querySelector: () => json },
    fetch: async () => new Response(JSON.stringify({ tag_name: 'v1.2.3', assets: [{ name, browser_download_url: `https://github.com/worxbend/scenedeck/releases/download/v1.2.3/${name}` }] })),
  })
  const warn = t.mock.method(console, 'warn', () => {})
  const { refreshRelease } = await freshScripts(t)('release/refresh.js')
  await refreshRelease()
  assert.equal(badge.textContent, 'v0.4.0')
  assert.equal(json.textContent, '{bad')
  assert.equal(warn.mock.callCount(), 1)
  const [message, error] = warn.mock.calls[0].arguments
  assert.equal(message, '[scenedeck] release refresh skipped')
  assert.ok(error instanceof SyntaxError)
})
