import test from 'node:test'
import assert from 'node:assert/strict'
import { Events, FakeCustomEvent, fakeDocument, fakeFrames, fakeMedia, installGlobals } from './support/dom.mjs'
import { freshScripts } from './support/modules.mjs'

// Mirrors three's contract: setting needsUpdate = true bumps `version`, and
// only a version change uploads the buffer to the GPU.
class Attribute {
  constructor(array, itemSize) { this.array = array; this.itemSize = itemSize; this.version = 0 }
  set needsUpdate(value) { if (value) this.version++ }
}

const threeStub = (state) => ({
  WebGLRenderer: class { setPixelRatio() {} setSize() {} setClearAlpha() {} render() { state.networkRenders++ } },
  Scene: class { add() {} },
  OrthographicCamera: class {},
  PlaneGeometry: class { index = {}; attributes = { position: {}, uv: {} } },
  InstancedBufferGeometry: class { attributes = {}; setAttribute(name, attribute) { this.attributes[name] = attribute } },
  InstancedBufferAttribute: Attribute,
  ShaderMaterial: class { constructor(parameters) { Object.assign(this, parameters); state.materials.push(this) } },
  Mesh: class { constructor(geometry, material) { this.geometry = geometry; this.material = material; state.meshes.push(this) } },
  Color: class { set() { return this } },
  SRGBColorSpace: 'srgb',
})

const pixiStub = () => ({
  WebGLRenderer: class { async init() {} resize() {} render() {} },
  Container: class { addChild() {} },
  ParticleContainer: class { addParticle() {} },
  Particle: class { constructor(options) { Object.assign(this, options) } },
  Texture: { from: () => 'dot' },
  Ticker: { system: { start() {}, stop() {} } },
})

const vendor = {
  'three.min.js': 'export const { WebGLRenderer, Scene, OrthographicCamera, PlaneGeometry, InstancedBufferGeometry, InstancedBufferAttribute, ShaderMaterial, Mesh, Color, SRGBColorSpace } = globalThis.__networkThree',
  'pixi.min.js': 'export const { WebGLRenderer, Container, ParticleContainer, Particle, Texture, Ticker } = globalThis.__networkPixi',
}

async function withNetworkLayer(t, run) {
  const state = { networkRenders: 0, materials: [], meshes: [], probesReleased: 0 }
  const motion = fakeMedia(false)
  const canvases = new Map()
  const canvas = id => {
    if (!canvases.has(id)) canvases.set(id, new Events({ id, attributes: new Set(),
      setAttribute(name) { this.attributes.add(name) }, removeAttribute(name) { this.attributes.delete(name) } }))
    return canvases.get(id)
  }
  const probe = { getExtension: name => name === 'WEBGL_lose_context' ? { loseContext: () => state.probesReleased++ } : null }
  let resize
  const { requestAnimationFrame, cancelAnimationFrame, tick, now } = fakeFrames()
  installGlobals(t, {
    __networkThree: threeStub(state),
    __networkPixi: pixiStub(),
    navigator: { hardwareConcurrency: 8, deviceMemory: 8 },
    getComputedStyle: () => ({ getPropertyValue: () => '' }),
    document: fakeDocument({
      documentElement: { dataset: { theme: 'dark' } },
      getElementById: canvas,
      createElement: () => ({ getContext: type => type === '2d' ? { createRadialGradient: () => ({ addColorStop() {} }), fillRect() {} } : probe }),
    }),
    window: new Events({ innerWidth: 1400, innerHeight: 900, devicePixelRatio: 1, matchMedia: () => motion, ResizeObserver: true }),
    ResizeObserver: class { constructor(fn) { resize = fn } observe() {} },
    CustomEvent: FakeCustomEvent,
    requestAnimationFrame,
    cancelAnimationFrame,
    performance: { now },
    setTimeout: fn => { fn(); return 1 },
    clearTimeout: () => {},
  })
  const load = freshScripts(t, { vendor })
  const mesh = await load('mesh.js')
  const { frameState } = await load('frame-state.js')
  const { initBackground } = await load('background/index.js')
  await initBackground()
  await run({ ...mesh, frameState, state, canvas, tick, resize: () => resize() })
}

const attributesOf = state => state.meshes.flatMap(mesh => Object.entries(mesh.geometry.attributes))
  .filter(([name]) => name !== 'position' && name !== 'uv')
const versions = state => attributesOf(state).map(([, attribute]) => attribute.version)

test('parallax is one shift per frame scaled by each layer rate, so the shader can apply it', async t => {
  await withNetworkLayer(t, async ({ mesh, nodeAt, parallaxShift }) => {
    mesh.pointerX = 0.4; mesh.pointerY = -0.7; mesh.scroll = 0.35
    const shift = parallaxShift({})
    for (const node of [mesh.nodes[0], mesh.nodes[mesh.nodes.length >> 1], mesh.nodes.at(-1)]) {
      const rate = mesh.layers[node.layer].parallax
      const moved = nodeAt(node, {})
      assert.ok(Math.abs(moved.x - (node.x + shift.x * rate)) < 1e-9)
      assert.ok(Math.abs(moved.y - (node.y + shift.y * rate)) < 1e-9)
    }
  })
})

test('network uploads instance buffers on layout and resize only, never per frame', async t => {
  await withNetworkLayer(t, async ({ mesh, frameState, state, tick, resize }) => {
    assert.ok(state.meshes.length >= 2, 'tier 3 builds the network layer')
    const laidOut = versions(state)
    assert.ok(laidOut.length >= 4 && laidOut.every(version => version > 0), 'first layout uploads every buffer')

    const uniforms = state.materials[0].uniforms
    const renders = state.networkRenders
    for (let i = 0; i < 5; i++) {
      frameState.pointerX = i / 5; frameState.pointerY = -i / 7; frameState.progress = i / 9
      tick()
    }
    assert.ok(state.networkRenders >= renders + 5, 'frames still render')
    assert.deepEqual(versions(state), laidOut, 'frames move the network through uniforms, not buffer uploads')
    assert.equal(uniforms.uShift.value.x, mesh.pointerX)
    assert.equal(uniforms.uShift.value.y, -mesh.pointerY * 0.6 - mesh.scroll * 8)

    window.innerWidth = 1500; window.innerHeight = 700; resize()
    assert.deepEqual(versions(state), laidOut.map(version => version + 1), 'resize re-uploads each buffer once')
    assert.deepEqual([uniforms.uViewport.value.x, uniforms.uViewport.value.y], [1500, 700])
  })
})

test('network buffers hold the unmoved pixel layout with each layer rate', async t => {
  await withNetworkLayer(t, async ({ mesh, state }) => {
    const nodeMesh = state.meshes.find(m => m.geometry.attributes.aNode)
    const edgeMesh = state.meshes.find(m => m.geometry.attributes.aSeg)
    const aNode = nodeMesh.geometry.attributes.aNode.array
    const node = mesh.nodes.at(-1); const i = mesh.nodes.length - 1
    assert.deepEqual([...aNode.slice(i * 4, i * 4 + 4)].map(Math.fround),
      [node.x, node.y, 1.1 * (node.hub ? 1.7 : 1), mesh.layers[node.layer].parallax].map(Math.fround))
    assert.equal(nodeMesh.geometry.instanceCount, mesh.nodes.length)

    const aSeg = edgeMesh.geometry.attributes.aSeg.array
    const aEdge = edgeMesh.geometry.attributes.aMeta.array
    const edge = mesh.edges[7]; const a = mesh.nodes[edge.a]; const b = mesh.nodes[edge.b]
    assert.deepEqual([...aSeg.slice(28, 32)], [a.x, a.y, b.x, b.y].map(Math.fround))
    assert.deepEqual([...aEdge.slice(14, 16)], [mesh.layers[edge.layer].parallax, mesh.layers[edge.layer].dim].map(Math.fround))
    assert.equal(edgeMesh.geometry.instanceCount, mesh.edges.length)
  })
})

test('the WebGL capability probe releases its context', async t => {
  await withNetworkLayer(t, async ({ state }) => {
    assert.equal(state.probesReleased, 1)
  })
})
