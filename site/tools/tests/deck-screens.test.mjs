import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, FakeElement, fakeDocument, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

function environment(t) {
  const edges = new FakeElement('g'); const nodes = new FakeElement('g')
  const screen = new Events({ innerHTML: '', setAttribute() {}, querySelectorAll: () => [] })
  const pages = ['live', 'mixer', 'graph'].map(page => new FakeElement('button', { dataset: { page } }))
  const motion = fakeMedia(false)
  installGlobals(t, {
    window: new Events({ matchMedia: () => motion }),
    document: fakeDocument({
      getElementById: id => ({ 'graph-edges': edges, 'graph-nodes': nodes, 'deck-screen': screen })[id],
      createElementNS: (_, tag) => new FakeElement(tag),
      querySelectorAll: selector => (selector === '.deck__page' ? pages : []),
      querySelector: () => ({}),
    }),
    getComputedStyle: () => ({ getPropertyValue: () => '#000000' }),
    setInterval: () => 1,
    clearInterval: () => {},
  })
  return { edges, nodes, screen, load: freshScripts(t), show: name => pages.find(page => page.dataset.page === name).emit('click') }
}

test('the hero deck draws the dependency graph with the same geometry as the graph panel', async t => {
  const { edges, nodes, screen, load, show } = environment(t)
  const { initGraph } = await load('demos/graph.js')
  const { initDeck } = await load('demos/deck.js')
  initGraph()
  const panelEdges = edges.children.map(path => `<path d="${path.attributes.d}" data-status="${path.dataset.status}" />`)
  const panelNodes = nodes.children.map(({ children: [rect, text] }) => {
    const { x, y, width, height, rx } = rect.attributes
    return `<g><rect x="${x}" y="${y}" width="${width}" height="${height}" rx="${rx}" data-role="${rect.dataset.role}" />`
      + `<text x="${text.attributes.x}" y="${text.attributes.y}">${text.textContent}</text></g>`
  })
  assert.equal(panelEdges.length, 6)
  assert.equal(panelEdges[0], '<path d="M 162 34 C 197 34, 197 22, 232 22" data-status="ok" />')
  assert.equal(panelNodes[0], '<g><rect x="12" y="20" width="150" height="28" rx="6" data-role="primary" /><text x="22" y="38">Main Cam</text></g>')

  initDeck()
  show('graph')
  assert.ok(screen.innerHTML.includes(`<g class="graphviz__edges">${panelEdges.join('')}</g>`))
  assert.ok(screen.innerHTML.includes(`<g class="graphviz__nodes">${panelNodes.join('')}</g>`))
})

test('the live and mixer deck screens draw the same audio strips', async t => {
  const { screen, load, show } = environment(t)
  const { initDeck } = await load('demos/deck.js')
  const strips = () => [...screen.innerHTML.matchAll(/<div class="deck-strip">[\s\S]*?<\/span><\/div>/g)].map(([strip]) => strip)
  initDeck()
  const live = strips()
  show('mixer')
  assert.equal(live.length, 5)
  assert.match(live[0], /data-deck-meter>(<span class="meter__seg"><\/span>){8}<\/div>/)
  assert.deepEqual(strips(), live)
})
