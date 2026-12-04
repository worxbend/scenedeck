import test from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { normalizeRelease } from '../../scripts/release/model.js'
import { applyRelease } from '../../scripts/release/dom.js'
import { renderReleaseHTML } from '../../scripts/release/html.js'

// The deploy stamp rewrites HTML text and the browser refresh rewrites live
// elements. Both read the authored page here, so any drift between them shows
// up as a marker whose state differs.
const SITE = new URL('../../', import.meta.url)
const MARKER_TAG = /<(\w+)\b([^>]*\bdata-release-[^>]*)>/g
const ATTRIBUTE = /([\w-]+)(?:="([^"]*)")?/g
const PROMPTED_TEXT = /^<span[^>]*>\$<\/span>([^<]*)/
const JSON_LD = /<script type="application\/ld\+json">([\s\S]*?)<\/script>/

const decode = text => text.replaceAll('&lt;', '<').replaceAll('&quot;', '"').replaceAll('&amp;', '&')
const camelCase = name => name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase())

class FakeElement {
  constructor(attributes, following) {
    this.attributes = new Map(attributes)
    this.hidden = this.attributes.delete('hidden')
    this.dataset = Object.fromEntries([...this.attributes]
      .filter(([name]) => name.startsWith('data-'))
      .map(([name, text]) => [camelCase(name.slice(5)), text]))
    this.textContent = this.attributes.has('data-release-version') ? decode(following.match(/^[^<]*/)[0]) : null
    const prompted = following.match(PROMPTED_TEXT)?.[1]
    this.lastChild = { nodeValue: prompted === undefined ? null : decode(prompted) }
  }
  get href() { return this.attributes.get('href') }
  set href(url) { this.attributes.set('href', String(url)) }
  setAttribute(name, text) { this.attributes.set(name, String(text)) }
  removeAttribute(name) { this.attributes.delete(name) }
  get state() {
    return {
      markers: [...this.attributes.keys()].filter(name => name.startsWith('data-release-')),
      href: this.attributes.get('href') ?? null,
      hidden: this.hidden,
      copy: this.attributes.get('data-copy') ?? null,
      text: this.textContent,
      command: this.attributes.has('data-release-command') ? this.lastChild.nodeValue : null,
    }
  }
}

function fakeDocument(html) {
  const elements = [...html.matchAll(MARKER_TAG)].map(match => {
    const attributes = [...match[2].matchAll(ATTRIBUTE)].map(([, name, text]) => [name, decode(text ?? '')])
    return new FakeElement(attributes, html.slice(match.index + match[0].length))
  })
  const json = { textContent: html.match(JSON_LD)[1] }
  return {
    elements,
    json,
    querySelector: selector => (selector === 'script[type="application/ld+json"]' ? json : null),
    querySelectorAll: selector => elements.filter(element => element.attributes.has(selector.slice(1, -1))),
  }
}

const inventory = (tag, names) => ({ tag_name: tag, assets: names.map(name => ({
  name, browser_download_url: `https://github.com/worxbend/scenedeck/releases/download/${tag}/${name}`,
})) })
const everyAsset = version => ['', '.tar.gz', '.AppImage', '.flatpak']
  .flatMap(suffix => ['amd64', 'arm64'].map(arch => `scenedeck-${version}-linux-${arch}${suffix}`))

const fixtures = {
  'the reviewed release.json': async () => JSON.parse(await readFile(new URL('release.json', SITE), 'utf8')),
  'every format on both architectures': async () => inventory('v2.0.0', everyAsset('2.0.0')),
  'an arm64 AppImage only': async () => inventory('v1.2.3', ['scenedeck-1.2.3-linux-arm64.AppImage']),
  'an amd64 Flatpak only': async () => inventory('v1.3.0', ['scenedeck-1.3.0-linux-amd64.flatpak']),
}

for (const [name, raw] of Object.entries(fixtures)) {
  test(`deploy stamp and browser refresh give every marker the same state for ${name}`, async () => {
    const authored = await readFile(new URL('index.html', SITE), 'utf8')
    const release = normalizeRelease(await raw())
    const browser = fakeDocument(authored)
    applyRelease(browser, release)
    const deploy = fakeDocument(renderReleaseHTML(authored, release))

    assert.ok(browser.elements.length > 0, 'the authored page has release markers')
    assert.deepEqual(browser.elements.map(element => element.state), deploy.elements.map(element => element.state))
    assert.deepEqual(JSON.parse(browser.json.textContent), JSON.parse(deploy.json.textContent))
    for (const element of browser.querySelectorAll('[data-release-version]')) assert.equal(element.textContent, release.tag)
  })
}

// One bad key must stop both renderers the same way: the deploy stamp and
// check.mjs fail, and the browser refresh keeps the authored page whole.
const unknownMarkers = [
  ['data-release-asset="flatpak-amd64"', 'data-release-asset="flatpak-riscv64"'],
  ['data-release-asset="flatpak-amd64"', 'data-release-asset=""'],
  ['data-release-asset="flatpak-amd64"', 'data-release-asset'],
  ['data-release-requires="flatpak-amd64"', 'data-release-requires="snap-amd64"'],
  ['data-release-unavailable="flatpak"', 'data-release-unavailable="snap"'],
  ['data-release-command="flatpak-install"', 'data-release-command="nope"'],
  ['data-release-command="flatpak-install"', 'data-release-command=""'],
  ['data-release-copy="flatpak-install"', 'data-release-copy="nope"'],
]

for (const [authoredMarker, unknownMarker] of unknownMarkers) {
  test(`both renderers refuse ${unknownMarker} and leave the page as authored`, async () => {
    const authored = await readFile(new URL('index.html', SITE), 'utf8')
    assert.ok(authored.includes(authoredMarker), `fixture marker ${authoredMarker} is authored`)
    const html = authored.replace(authoredMarker, unknownMarker)
    const release = normalizeRelease(inventory('v2.0.0', everyAsset('2.0.0')))
    const refused = { message: new RegExp(`^Unknown release marker: ${unknownMarker.split('=')[0]}="`) }

    assert.throws(() => renderReleaseHTML(html, release), refused)
    const browser = fakeDocument(html)
    assert.throws(() => applyRelease(browser, release), refused)
    const untouched = fakeDocument(html)
    assert.deepEqual(browser.elements.map(element => element.state), untouched.elements.map(element => element.state))
    assert.equal(browser.json.textContent, untouched.json.textContent)
  })
}
