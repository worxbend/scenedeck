/* ============================================================================
   THE TRAFFIC — pixi.js
   ========================================================================== */

import { mesh, nodeAt } from "../mesh.js";
import { cssVar } from "../theme/tokens.js";
import { DPR } from "./capabilities.js";

const hexToInt = (hex) => Number(`0x${(hex || "#ffffff").replace("#", "")}`);

export async function buildTraffic(config, shared) {
  const PIXI = await import("../../vendor/pixi.min.js");
  const canvas = document.getElementById("bg-pixi");

  const renderer = new PIXI.WebGLRenderer();
  await renderer.init({
    canvas,
    width: window.innerWidth,
    height: window.innerHeight,
    backgroundAlpha: 0,
    antialias: false,
    resolution: Math.min(DPR(), config.pixiRes),
    autoDensity: true,
    powerPreference: "high-performance",
  });

  const stage = new PIXI.Container();
  const texture = PIXI.Texture.from(dotCanvas());

  const flow = new PIXI.ParticleContainer({
    dynamicProperties: { position: true, vertex: true, color: true, rotation: false },
  });
  stage.addChild(flow);

  // Google blue, a lighter blue, and a healthy green — the packet colours
  // cycle so the network reads as carrying more than one kind of traffic.
  const palette = () => [
    hexToInt(shared.accent || cssVar("--mesh-edge") || "#8ab4f8"),
    hexToInt(cssVar("--mesh-node") || "#c2d7ff"),
    hexToInt(cssVar("--inst-ok") || "#57e19c"),
  ];
  let colours = palette();
  let alphaMax = parseFloat(cssVar("--packet-alpha")) || 0.28;

  const packets = [];
  for (let i = 0; i < config.packets; i++) {
    const head = new PIXI.Particle({
      texture,
      x: -50,
      y: -50,
      tint: colours[i % 3],
      alpha: 0,
      anchorX: 0.5,
      anchorY: 0.5,
    });
    const trail = new PIXI.Particle({
      texture,
      x: -50,
      y: -50,
      tint: colours[i % 3],
      alpha: 0,
      anchorX: 0.5,
      anchorY: 0.5,
    });
    flow.addParticle(head);
    flow.addParticle(trail);
    packets.push({
      head,
      trail,
      edge: 0,
      d: Math.random(),
      // 42-120 px/s.
      speed: 42 + Math.random() * 78,
      colour: i % 3,
      hot: 0,
    });
  }

  const assign = () => {
    const n = Math.max(1, mesh.edges.length);
    packets.forEach((p, i) => {
      p.edge = (i * 7 + 3) % n;
    });
  };
  assign();

  const applyBlend = (dark) => {
    flow.blendMode = dark ? "add" : "normal";
  };
  applyBlend(shared.dark);

  const resize = () => {
    renderer.resize(window.innerWidth, window.innerHeight);
    assign();
  };

  const pa = { x: 0, y: 0 };
  const pb = { x: 0, y: 0 };
  const STEP = 1 / 60;
  const TRAIL_PX = 14;
  let accumulator = 0;

  const place = (sprite, x, y, size, alpha, tintValue) => {
    sprite.x = x;
    sprite.y = y;
    sprite.scaleX = size;
    sprite.scaleY = size;
    sprite.alpha = alpha;
    sprite.tint = tintValue;
  };

  const stepLogic = () => {
    if (!mesh.edges.length) return;

    for (const packet of packets) {
      const edge = mesh.edges[packet.edge];
      if (!edge) continue;

      nodeAt(mesh.nodes[edge.a], pa);
      nodeAt(mesh.nodes[edge.b], pb);
      const dx = pb.x - pa.x;
      const dy = pb.y - pa.y;
      const len = Math.hypot(dx, dy);
      if (len <= 0) continue;

      // Constant pixels per second. Linear — this is data in transit.
      packet.d += (packet.speed * STEP * (1 + packet.hot * 1.4)) / len;
      if (packet.hot > 0) packet.hot = Math.max(0, packet.hot - STEP * 1.2);

      if (packet.d >= 1) {
        packet.d -= 1;
        // Continue along an edge leaving the node it just arrived at, so a
        // packet crosses the network rather than looping one segment.
        let next = -1;
        for (let k = 1; k <= 6; k++) {
          const candidate = mesh.edges[(packet.edge + k * 5) % mesh.edges.length];
          if (candidate && candidate.a === edge.b) {
            next = (packet.edge + k * 5) % mesh.edges.length;
            break;
          }
        }
        packet.edge = next >= 0 ? next : Math.floor(Math.random() * mesh.edges.length);
      }
    }
  };

  // Projection is independent of fixed-step simulation. Static reduced-motion
  // repaints must follow the current mesh/palette without moving the packets.
  const projectPackets = () => {
    for (const packet of packets) {
      const edge = mesh.edges[packet.edge];
      if (!edge) {
        packet.head.alpha = packet.trail.alpha = 0;
        continue;
      }
      nodeAt(mesh.nodes[edge.a], pa);
      nodeAt(mesh.nodes[edge.b], pb);
      const dx = pb.x - pa.x;
      const dy = pb.y - pa.y;
      const len = Math.hypot(dx, dy);
      if (len <= 0) {
        packet.head.alpha = packet.trail.alpha = 0;
        continue;
      }
      const dim = mesh.layers[edge.layer].dim;
      const tintValue = packet.hot > 0.02 ? 0xffffff : colours[packet.colour];
      const x = pa.x + dx * packet.d;
      const y = pa.y + dy * packet.d;

      place(packet.head, x, y, 1, alphaMax * dim * (1 + packet.hot * 1.5), tintValue);

      // The trail sits a fixed 14px behind along the same edge, dimmer — a
      // motion streak without a second pass or a filter.
      const t = TRAIL_PX / len;
      const td = packet.d - t;
      place(
        packet.trail,
        td >= 0 ? x - dx * t : x - (dx / len) * TRAIL_PX,
        td >= 0 ? y - dy * t : y - (dy / len) * TRAIL_PX,
        0.72,
        alphaMax * dim * 0.4,
        tintValue
      );
    }
  };

  window.addEventListener("mesh:burst", () => {
    let n = 0;
    for (const packet of packets) {
      if (n++ % 3 === 0) packet.hot = 1;
    }
  });

  return {
    canvas,
    resize,
    activity(active) {
      // This is the site's only Pixi renderer. Its scheduler owns a second rAF
      // through Ticker.system; pausing only our driver leaves that loop alive.
      if (active) PIXI.Ticker.system.start();
      else PIXI.Ticker.system.stop();
    },
    theme(dark) {
      colours = palette();
      alphaMax = parseFloat(cssVar("--packet-alpha")) || 0.28;
      applyBlend(dark);
    },
    accent(hex) {
      colours = [hexToInt(hex), colours[1], colours[2]];
    },
    render(dt) {
      accumulator += dt;
      let guard = 0;
      while (dt > 0 && accumulator >= STEP && guard++ < 4) {
        accumulator -= STEP;
        stepLogic();
      }
      projectPackets();
      renderer.render(stage);
    },
  };
}

/** A small glowing dot. The falloff is baked in, which is what lets additive
 *  blending look like a glow with no filter pass and no render target. */
function dotCanvas() {
  const canvas = document.createElement("canvas");
  canvas.width = 16;
  canvas.height = 16;
  const ctx = canvas.getContext("2d");
  const glow = ctx.createRadialGradient(8, 8, 0, 8, 8, 8);
  glow.addColorStop(0, "rgba(255,255,255,1)");
  glow.addColorStop(0.28, "rgba(255,255,255,0.85)");
  glow.addColorStop(0.6, "rgba(255,255,255,0.18)");
  glow.addColorStop(1, "rgba(255,255,255,0)");
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, 16, 16);
  return canvas;
}
