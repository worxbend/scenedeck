/* ============================================================================
   The living background: a triangulated dataflow network.
   ============================================================================

   Nodes on a jittered triangular lattice, edges between neighbours, and
   glowing packets travelling those edges — each with a dimmer dot trailing it
   for a motion streak. Three layers parallax at different rates.

   The division of labour:

   - three.js owns THE NETWORK. Two instanced draw calls: one for the edges,
     one for the nodes. Both are quads placed from the shared model, so the
     geometry is exact.
   - pixi.js owns THE TRAFFIC. Packets and their trails — individually
     positioned, scaled and tinted sprites, which is what its batcher is for.

   Everything is laid out in CSS pixels by mesh.js, so the line weight, node
   size and packet speed are the numbers they claim to be at any DPR. Both
   renderers move nodes by the same `parallaxShift()`, so a packet is always
   exactly on the edge three.js drew: pixi through `nodeAt()`, three.js in its
   vertex shader from the same shift passed as a uniform.

   Motion is Material 3 Expressive: springs for anything physical, strictly
   linear for anything representing data in transit.
   ========================================================================== */

import { SPRING, Spring } from "../spring.js";
import { layout } from "../mesh.js";
import { hasWebGL, pickTier, TIERS } from "./capabilities.js";
import { driveBackground } from "./driver.js";
import { buildNetwork } from "./network.js";
import { buildTraffic } from "./traffic.js";

/* ---- Entry --------------------------------------------------------------- */

export async function initBackground() {
  if (!hasWebGL()) return; // The CSS fallback composition is already showing.

  const config = TIERS[pickTier()];
  layout(window.innerWidth, window.innerHeight, config.nodes);

  const shared = {
    dark: document.documentElement.dataset.theme === "dark",
    burst: new Spring(0, SPRING.spatialFast),
    accent: null,
    config,
  };

  const layers = [];

  try {
    if (config.network) layers.push(await buildNetwork(config, shared));
  } catch (error) {
    console.warn("[scenedeck] network layer unavailable:", error);
  }

  try {
    layers.push(await buildTraffic(config, shared));
  } catch (error) {
    console.warn("[scenedeck] traffic layer unavailable:", error);
  }

  if (!layers.length) return;

  bindAppearance(layers, shared);

  driveBackground(layers, shared);
}

function bindAppearance(layers, shared) {
  const repaint = () => window.dispatchEvent(new CustomEvent("appearance:repaint"));

  window.addEventListener("scenedeck:theme", (event) => {
    shared.dark = event.detail.dark;
    for (const layer of layers) layer.theme?.(event.detail.dark);
    repaint();
  });

  window.addEventListener("scenedeck:accent", (event) => {
    shared.accent = event.detail.hex;
    for (const layer of layers) layer.accent?.(event.detail.hex);
    repaint();
  });
}
