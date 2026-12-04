// What the device can afford: WebGL support, the quality tier and the
// device-pixel-ratio cap both renderers draw at.

export const DPR = () => Math.min(window.devicePixelRatio || 1, 2);

export function hasWebGL() {
  try {
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl2") || canvas.getContext("webgl");
    // The probe only asks the question. Release its context now instead of
    // holding a third one beside the real renderers until garbage collection.
    gl?.getExtension("WEBGL_lose_context")?.loseContext();
    return Boolean(gl);
  } catch (e) {
    return false;
  }
}

/** Tier 1 drops the network and keeps the traffic: the mesh is the expensive
 *  half, and the moving packets are what carry the idea. */
export function pickTier() {
  const w = window.innerWidth;
  let tier = w >= 1280 ? 3 : w >= 768 ? 2 : 1;
  if ((navigator.hardwareConcurrency || 8) <= 4) tier = Math.max(1, tier - 1);
  if ((navigator.deviceMemory || 8) <= 4) tier = Math.max(1, tier - 1);
  return tier;
}

export const TIERS = {
  3: { network: true, nodes: 900, packets: 220, threeScale: 1, pixiRes: 2 },
  2: { network: true, nodes: 560, packets: 140, threeScale: 0.85, pixiRes: 1.5 },
  1: { network: false, nodes: 260, packets: 70, threeScale: 0, pixiRes: 1 },
};
