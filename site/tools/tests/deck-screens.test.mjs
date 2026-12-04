import test from 'node:test'
import assert from 'node:assert/strict'

class Events {
  listeners = new Map()
  addEventListener(name, fn) { if (!this.listeners.has(name)) this.listeners.set(name, new Set()); this.listeners.get(name).add(fn) }
  removeEventListener(name, fn) { this.listeners.get(name)?.delete(fn) }
  emit(name) { this.listeners.get(name)?.forEach(fn => fn()) }
}
class SvgElement {
  attributes = {}; dataset = {}; children = []
  setAttribute(name, value) { this.attributes[name] = String(value) }
  append(...children) { this.children.push(...children) }
}

function environment() {
  const edges = new SvgElement(); const nodes = new SvgElement()
  const screen = Object.assign(new Events(), { innerHTML: '', setAttribute() {}, querySelectorAll: () => [] })
  const pages = ['live', 'mixer', 'graph'].map(page =>
    Object.assign(new Events(), { dataset: { page }, classList: { toggle() {} }, setAttribute() {} }))
  const motion = Object.assign(new Events(), { matches: false })
  globalThis.window = Object.assign(new Events(), { matchMedia: () => motion })
  globalThis.document = Object.assign(new Events(), {
    hidden: false, documentElement: { dataset: {} },
    getElementById: id => ({ 'graph-edges': edges, 'graph-nodes': nodes, 'deck-screen': screen })[id],
    createElementNS: () => new SvgElement(),
    querySelectorAll: selector => (selector === '.deck__page' ? pages : []),
    querySelector: () => ({}),
  })
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '#000000' })
  globalThis.setInterval = () => 1
  globalThis.clearInterval = () => {}
  return { edges, nodes, screen, show: name => pages.find(page => page.dataset.page === name).emit('click') }
}

test('the hero deck draws the dependency graph with the same geometry as the graph panel', async () => {
  const { edges, nodes, screen, show } = environment()
  const { initGraph } = await import('../../scripts/demos/graph.js')
  const { initDeck } = await import('../../scripts/demos/deck.js')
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

test('the live and mixer deck screens draw the same audio strips', async () => {
  const { screen, show } = environment()
  const { initDeck } = await import('../../scripts/demos/deck.js')
  const strips = () => [...screen.innerHTML.matchAll(/<div class="deck-strip">[\s\S]*?<\/span><\/div>/g)].map(([strip]) => strip)
  initDeck()
  const live = strips()
  show('mixer')
  assert.equal(live.length, 5)
  assert.match(live[0], /data-deck-meter>(<span class="meter__seg"><\/span>){8}<\/div>/)
  assert.deepEqual(strips(), live)
})
