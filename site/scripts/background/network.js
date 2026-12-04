/* ============================================================================
   THE NETWORK — three.js
   ========================================================================== */

import { mesh, parallaxShift } from "../mesh.js";
import { cssVar } from "../theme/tokens.js";
import { DPR } from "./capabilities.js";
import { PRESENT, PROJECT, EDGE_VERT, EDGE_FRAG, NODE_VERT, NODE_FRAG } from "./network-shaders.js";

export async function buildNetwork(config, shared) {
  const THREE = await import("../../vendor/three.min.js");
  const canvas = document.getElementById("bg-three");

  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    alpha: true,
    depth: false,
    stencil: false,
    powerPreference: "high-performance",
  });
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.setClearAlpha(0);

  const scene = new THREE.Scene();
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);

  // 1.5px lines and 2.2px dots; the shader converts them to clip space and
  // corrects for aspect so dots stay circular.
  const EDGE_PX = 1.5;
  const NODE_PX = 2.2;

  // Plain {x, y} objects: three's vec2 uniform setter reads .x and .y, and the
  // vendored bundle does not export Vector2.
  const uniforms = {
    uShift: { value: { x: 0, y: 0 } },
    uViewport: { value: { x: 1, y: 1 } },
    uEdgePx: { value: EDGE_PX },
    uCeil: { value: 0.08 },
    uStrength: { value: 0.72 },
    uInk: { value: shared.dark ? 0 : 1 },
    uSurface: { value: new THREE.Color("#080f22") },
    uLine: { value: new THREE.Color("#8ab4f8") },
    uNode: { value: new THREE.Color("#c2d7ff") },
  };

  const quad = new THREE.PlaneGeometry(1, 1);
  const clone = () => {
    const g = new THREE.InstancedBufferGeometry();
    g.index = quad.index;
    g.setAttribute("position", quad.attributes.position);
    g.setAttribute("uv", quad.attributes.uv);
    return g;
  };

  const MAX_EDGES = config.nodes * 3;
  const edgeGeo = clone();
  const aSeg = new THREE.InstancedBufferAttribute(new Float32Array(MAX_EDGES * 4), 4);
  const aEdgeMeta = new THREE.InstancedBufferAttribute(new Float32Array(MAX_EDGES * 2), 2);
  edgeGeo.setAttribute("aSeg", aSeg);
  edgeGeo.setAttribute("aMeta", aEdgeMeta);

  const edgeMesh = new THREE.Mesh(
    edgeGeo,
    new THREE.ShaderMaterial({
      vertexShader: PRESENT + PROJECT + EDGE_VERT,
      fragmentShader: PRESENT + EDGE_FRAG,
      uniforms,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    })
  );
  edgeMesh.frustumCulled = false;
  scene.add(edgeMesh);

  const nodeGeo = clone();
  const aNode = new THREE.InstancedBufferAttribute(new Float32Array(config.nodes * 4), 4);
  const aNodeMeta = new THREE.InstancedBufferAttribute(new Float32Array(config.nodes * 2), 2);
  nodeGeo.setAttribute("aNode", aNode);
  nodeGeo.setAttribute("aMeta", aNodeMeta);

  const nodeMesh = new THREE.Mesh(
    nodeGeo,
    new THREE.ShaderMaterial({
      vertexShader: PRESENT + PROJECT + NODE_VERT,
      fragmentShader: PRESENT + NODE_FRAG,
      uniforms,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    })
  );
  nodeMesh.frustumCulled = false;
  scene.add(nodeMesh);

  // Runs only when the layout changes: first build and resize.
  const writeLayout = () => {
    mesh.nodes.forEach((node, i) => {
      aNode.array[i * 4] = node.x;
      aNode.array[i * 4 + 1] = node.y;
      aNode.array[i * 4 + 2] = NODE_PX * (node.hub ? 1.7 : 1) * 0.5;
      aNode.array[i * 4 + 3] = mesh.layers[node.layer].parallax;
      aNodeMeta.array[i * 2] = mesh.layers[node.layer].dim;
      aNodeMeta.array[i * 2 + 1] = node.hub ? 1 : 0;
    });
    nodeGeo.instanceCount = mesh.nodes.length;
    aNode.needsUpdate = true;
    aNodeMeta.needsUpdate = true;

    // Both ends of an edge sit on the edge's own layer, so one rate moves both.
    const edges = Math.min(mesh.edges.length, MAX_EDGES);
    for (let e = 0; e < edges; e++) {
      const edge = mesh.edges[e];
      const a = mesh.nodes[edge.a];
      const b = mesh.nodes[edge.b];
      aSeg.array[e * 4] = a.x;
      aSeg.array[e * 4 + 1] = a.y;
      aSeg.array[e * 4 + 2] = b.x;
      aSeg.array[e * 4 + 3] = b.y;
      aEdgeMeta.array[e * 2] = mesh.layers[edge.layer].parallax;
      aEdgeMeta.array[e * 2 + 1] = mesh.layers[edge.layer].dim;
    }
    edgeGeo.instanceCount = edges;
    aSeg.needsUpdate = true;
    aEdgeMeta.needsUpdate = true;
  };

  const syncTheme = () => {
    uniforms.uInk.value = shared.dark ? 0 : 1;
    uniforms.uCeil.value = parseFloat(cssVar("--feed-ceiling")) || 0.08;
    uniforms.uStrength.value = parseFloat(cssVar("--three-opacity")) || 0.72;
    uniforms.uSurface.value.set(cssVar("--md-surface") || "#080f22");
    uniforms.uNode.value.set(cssVar("--mesh-node") || "#c2d7ff");
    if (!shared.accent) uniforms.uLine.value.set(cssVar("--mesh-edge") || "#8ab4f8");
  };
  syncTheme();

  const resize = () => {
    renderer.setPixelRatio(DPR() * config.threeScale);
    renderer.setSize(window.innerWidth, window.innerHeight, false);
    uniforms.uViewport.value.x = Math.max(1, mesh.width);
    uniforms.uViewport.value.y = Math.max(1, mesh.height);
    writeLayout();
  };
  resize();

  return {
    canvas,
    resize,
    theme: syncTheme,
    accent(hex) {
      uniforms.uLine.value.set(hex);
    },
    render() {
      parallaxShift(uniforms.uShift.value);
      renderer.render(scene, camera);
    },
  };
}
