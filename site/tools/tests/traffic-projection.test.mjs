import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, FakeCustomEvent, fakeDocument, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

const vendor = {
  'pixi.min.js': 'export const { WebGLRenderer, Container, ParticleContainer, Particle, Texture, Ticker } = globalThis.__trafficPixi',
}

async function withTrafficLayer(t, reduced, run) {
  const motion = fakeMedia(reduced)
  const particles = []; const renders = []; const flows = []; let randoms = 0; let resize; let frames = 0
  t.mock.method(Math, 'random', () => { randoms++; return 0.5 })
  const palette = new Map([['--md-surface','#f4f6fb'],['--mesh-edge','#112233'],['--mesh-node','#445566'],['--inst-ok','#778899'],['--packet-alpha','0.28']])
  const canvas = new Events({ setAttribute() {} })
  const toggle = new Events({ setAttribute() {} })
  const system = fakeMedia(false)
  installGlobals(t, {
    __trafficPixi: {
      WebGLRenderer: class { async init() {} resize() {} render() { renders.push(particles.map(p => ({ ...p }))) } },
      Container: class { addChild() {} },
      ParticleContainer: class { constructor() { flows.push(this) } addParticle() {} },
      Particle: class { constructor(options) { Object.assign(this, options); particles.push(this) } },
      Texture: { from: () => 'dot' }, Ticker: { system: { start() { assert.equal(reduced, false, 'reduced motion must stay static') }, stop() {} } },
    },
    getComputedStyle: () => ({ getPropertyValue: key => palette.get(key) || '' }),
    document: fakeDocument({
      documentElement: { dataset: { theme: 'light' }, style: { setProperty() {} } },
      getElementById: id => id === 'theme-toggle' ? toggle : canvas,
      createElement: () => ({ getContext: type => type === '2d' ? { createRadialGradient: () => ({ addColorStop() {} }), fillRect() {} } : { getExtension: () => null } }),
    }),
    window: new Events({ innerWidth: 600, innerHeight: 800,
      matchMedia: query => query.includes('reduced-motion') ? motion : system, devicePixelRatio: 1, ResizeObserver: true }),
    ResizeObserver: class { constructor(fn) { resize = fn } observe() {} },
    CustomEvent: FakeCustomEvent,
    requestAnimationFrame: () => { assert.equal(reduced, false, 'no animation loop under reduced motion'); return ++frames },
    localStorage: { setItem() {}, getItem: () => null },
    setTimeout: fn => { fn(); return 1 },
    clearTimeout: () => {},
  })
  const load = freshScripts(t, { vendor })
  const { mesh, nodeAt } = await load('mesh.js')
  const { initBackground } = await load('background/index.js')
  await run({ mesh, nodeAt, initBackground, load, particles, renders, flows, palette, toggle,
    resize: () => resize(), randomCount: () => randoms, frameCount: () => frames })
}

test('real traffic layer reprojects resize/theme/accent at zero delta without advancing packets', async t => {
  await withTrafficLayer(t, true, async ({ mesh, nodeAt, initBackground, particles, renders, palette, resize, randomCount }) => {
    const expectedHead = () => {
      const edge = mesh.edges[3 % mesh.edges.length]
      const a = {}; const b = {}; nodeAt(mesh.nodes[edge.a], a); nodeAt(mesh.nodes[edge.b], b)
      return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }
    }
    await initBackground()
    assert.ok(particles.length > 0)
    assert.equal(particles[0].x, expectedHead().x, 'initial paint must not advance initial d=0.5')
    assert.equal(particles[0].y, expectedHead().y)
    const first = { ...particles[0] }; const randoms = randomCount()
    window.innerWidth = 700; window.innerHeight = 500; resize()
    assert.equal(randomCount(), randoms, 'resize must retain progress rather than randomize it')
    assert.equal(particles[0].x, expectedHead().x); assert.equal(particles[0].y, expectedHead().y)
    assert.notEqual(particles[0].x, first.x)
    palette.set('--mesh-edge','#abcdef'); palette.set('--packet-alpha','0.5')
    window.dispatchEvent(new CustomEvent('scenedeck:theme', { detail: { dark: true } }))
    assert.equal(particles[0].tint, 0xabcdef)
    const edge = mesh.edges[3 % mesh.edges.length]
    assert.equal(particles[0].alpha, 0.5 * mesh.layers[edge.layer].dim)
    assert.equal(particles[1].tint, 0xabcdef)
    window.dispatchEvent(new CustomEvent('scenedeck:accent', { detail: { hex: '#fedcba' } }))
    assert.equal(particles[0].tint, 0xfedcba)
    const stable = particles.map(p => ({ ...p })); const time = mesh.time
    for (let i = 0; i < 3; i++) window.dispatchEvent(new CustomEvent('appearance:repaint'))
    assert.deepEqual(particles.map(p => ({ ...p })), stable)
    assert.equal(mesh.time, time); assert.equal(randomCount(), randoms)
    assert.ok(renders.length >= 5)
  })
})

for (const reduced of [false, true]) {
  test(`early selected accent survives deferred traffic init and theme toggles (reduced motion: ${reduced})`, async t => {
    await withTrafficLayer(t, reduced, async ({ mesh, initBackground, load, particles, renders, flows, palette, toggle, randomCount, frameCount }) => {
      const { applyAccent } = await load('theme/accent.js')
      const { initTheme } = await load('theme/scheme.js')
      initTheme()
      // Selection registers the accent theme listener before deferred background init.
      applyAccent('#fedcba')
      await initBackground()
      const positions = () => particles.map(({ x, y }) => ({ x, y }))
      const initial = positions(); const time = mesh.time; const randoms = randomCount()
      const frames = frameCount()
      assert.equal(frames, reduced ? 0 : 1)
      for (const dark of [true, false]) {
        palette.set('--mesh-edge', dark ? '#abcdef' : '#112233')
        palette.set('--mesh-node', dark ? '#aabbcc' : '#445566')
        palette.set('--inst-ok', dark ? '#ddeeff' : '#778899')
        palette.set('--packet-alpha', dark ? '0.5' : '0.28')
        const before = renders.length
        toggle.dispatchEvent({ type: 'click' })
        assert.equal(document.documentElement.dataset.theme, dark ? 'dark' : 'light')
        assert.equal(renders[before][0].tint, 0xfedcba, 'the earlier theme listener emits the selected accent synchronously')
        assert.equal(particles[0].tint, 0xfedcba, 'traffic theme refresh must retain the selected accent')
        assert.equal(particles[1].tint, 0xfedcba, 'trail must retain the selected accent too')
        assert.equal(particles[2].tint, dark ? 0xaabbcc : 0x445566)
        assert.equal(particles[4].tint, dark ? 0xddeeff : 0x778899)
        const edge = mesh.edges[3 % mesh.edges.length]
        assert.equal(particles[0].alpha, (dark ? 0.5 : 0.28) * mesh.layers[edge.layer].dim)
        assert.equal(flows[0].blendMode, dark ? 'add' : 'normal')
        assert.deepEqual(positions(), initial, 'theme repaints must not advance packets')
        const stable = particles.map(p => ({ ...p }))
        window.dispatchEvent(new CustomEvent('appearance:repaint'))
        assert.deepEqual(particles.map(p => ({ ...p })), stable)
        assert.equal(mesh.time, time); assert.equal(randomCount(), randoms)
        assert.equal(frameCount(), frames, 'theme changes must not start another animation loop')
      }
    })
  })
}
