/* ---- Deck screens -------------------------------------------------------- */
/* The hero device switches between the app's six pages. Each screen is a
   compact version of the corresponding section further down the page. */

import { SCENES, CHANNELS } from "./fixtures.js";
import { GRAPH_NODES, GRAPH_EDGES } from "./graph.js";
import { paintMeter } from "./meter.js";
import { cssVar } from "../theme/tokens.js";
import { whileVisible } from "../activity.js";

const SCREENS = {
  live: () => `
    <p class="screen-label">Scenes · Primary</p>
    <div class="deck-scenes">
      ${SCENES.map(
        (s, i) => `<div class="deck-scene" style="--scene-accent:${cssVar(s.accent)}"
          ${i === 0 ? "data-program" : ""}>
          <span class="deck-scene__pgm">PGM</span>${s.name}</div>`
      ).join("")}
    </div>
    <p class="screen-label">Audio</p>
    <div class="deck-mixer">
      ${CHANNELS.map(
        (c) => `<div class="deck-strip">
          <div class="meter deck-strip__meter" data-deck-meter>${'<span class="meter__seg"></span>'.repeat(8)}</div>
          <span class="deck-strip__name">${c.name}</span></div>`
      ).join("")}
    </div>`,

  mixer: () => `
    <p class="screen-label">Mixer · Active — follows the program scene</p>
    <div class="deck-mixer">
      ${CHANNELS.map(
        (c) => `<div class="deck-strip">
          <div class="meter deck-strip__meter" data-deck-meter>${'<span class="meter__seg"></span>'.repeat(8)}</div>
          <span class="deck-strip__name">${c.name}</span></div>`
      ).join("")}
    </div>
    <p class="screen-label">Modes: Active · Selected · Pinned</p>`,

  stats: () => `
    <p class="screen-label">Live telemetry</p>
    <div class="deck-scenes" style="grid-template-columns:repeat(2,minmax(0,1fr))">
      ${[
        ["FPS", "60.0"],
        ["Frame render", "3.4 ms"],
        ["Bitrate", "6000 kb/s"],
        ["Congestion", "0.02"],
      ]
        .map(
          ([k, v]) => `<div class="deck-scene" style="--scene-accent:${cssVar("--acc-indigo")};cursor:default">
            <span style="display:block"><span class="deck-strip__name" style="text-align:left">${k}</span>
            <span class="mono" style="font-size:.95rem">${v}</span></span></div>`
        )
        .join("")}
    </div>
    <p class="screen-label">Dropped frames: 0</p>`,

  graph: () => `
    <p class="screen-label">Scene dependencies</p>
    <div class="graphviz" style="flex:1">
      <svg viewBox="0 0 420 220" role="presentation" style="height:100%">
        <g class="graphviz__edges">${GRAPH_EDGES.map(([f, t, s]) => {
          const a = GRAPH_NODES.find((n) => n.id === f);
          const b = GRAPH_NODES.find((n) => n.id === t);
          const mid = (a.x + 150 + b.x) / 2;
          return `<path d="M ${a.x + 150} ${a.y + 14} C ${mid} ${a.y + 14}, ${mid} ${b.y + 14}, ${b.x} ${b.y + 14}" data-status="${s}" />`;
        }).join("")}</g>
        <g class="graphviz__nodes">${GRAPH_NODES.map(
          (n) =>
            `<g><rect x="${n.x}" y="${n.y}" width="150" height="28" rx="6" data-role="${n.role}" /><text x="${n.x + 10}" y="${n.y + 18}">${n.label}</text></g>`
        ).join("")}</g>
      </svg>
    </div>`,

  inventory: () => `
    <p class="screen-label">Scene roles</p>
    <div style="display:flex;flex-direction:column;gap:6px">
      ${[
        ["Main Cam", "primary", "Primary"],
        ["Code + Cam", "primary", "Primary"],
        ["overlay-lower3", "module", "Module"],
        ["cam-raw", "raw", "Raw"],
        ["test-scene-2", "debug", "Debug"],
        ["old-layout-2025", "archive", "Archive"],
      ]
        .map(
          ([name, role, label]) =>
            `<div style="display:flex;align-items:center;gap:10px;padding:7px 10px;border-radius:8px;background:var(--md-surface-container-lowest);box-shadow:var(--bevel-recessed)">
              <span style="opacity:.4;cursor:grab" aria-hidden="true">⠿</span>
              <span style="font-size:.75rem;flex:1">${name}</span>
              <span class="tag tag--${role}">${label}</span></div>`
        )
        .join("")}
    </div>`,

  doctor: () => `
    <p class="screen-label">Diagnostics · 5 checks</p>
    <ul class="doctor" role="list">
      <li class="doctor__row" data-state="ok"><span class="doctor__mark"></span><span>Registry entries all resolve</span></li>
      <li class="doctor__row" data-state="warn"><span class="doctor__mark"></span><span>“Game Capture” has no assigned role</span></li>
      <li class="doctor__row" data-state="warn"><span class="doctor__mark"></span><span>Primary nests a Debug scene</span></li>
      <li class="doctor__row" data-state="error"><span class="doctor__mark"></span><span>Cycle: alerts-stack ⇄ overlay-lower3</span></li>
      <li class="doctor__row" data-state="ok"><span class="doctor__mark"></span><span>No Raw scene nests another scene</span></li>
    </ul>`,

  settings: () => `
    <p class="screen-label">OBS connection</p>
    <div style="display:flex;flex-direction:column;gap:10px">
      ${[
        ["Host", "127.0.0.1"],
        ["Port", "4455"],
        ["Password", "•••••••• (system keyring)"],
      ]
        .map(
          ([k, v]) =>
            `<label style="display:flex;flex-direction:column;gap:4px">
              <span class="screen-label">${k}</span>
              <span class="mono" style="font-size:.75rem;padding:8px 10px;border-radius:8px;background:var(--md-surface-container-lowest);box-shadow:var(--bevel-recessed)">${v}</span>
            </label>`
        )
        .join("")}
      <p class="screen-label">Appearance · Follow system · Studio Purple</p>
    </div>`,
};

export function initDeck() {
  const screen = document.getElementById("deck-screen");
  if (!screen) return;

  const pages = [...document.querySelectorAll(".deck__page")];

  let stopMeters = () => {};
  const show = (name) => {
    stopMeters();
    screen.innerHTML = SCREENS[name]();
    // Illustration only — the switcher buttons above it are the real controls.
    screen.setAttribute("aria-hidden", "true");
    for (const page of pages) {
      const active = page.dataset.page === name;
      page.classList.toggle("is-active", active);
      page.setAttribute("aria-pressed", String(active));
    }
    stopMeters = name === "live" || name === "mixer" ? animateDeckMeters(screen) : () => {};
  };

  pages.forEach((page) => page.addEventListener("click", () => show(page.dataset.page)));
  show("live");

  // Status-bar numbers drift, because a status bar that never moves reads as a
  // screenshot. Linear, like the rest of the telemetry.
  const fps = document.querySelector('[data-metric="fps"]');
  const bit = document.querySelector('[data-metric="bitrate"]');
  const cpu = document.querySelector('[data-metric="cpu"]');
  whileVisible(screen, 1400, () => {
    fps.textContent = `${(59.7 + Math.random() * 0.3).toFixed(1)} fps`;
    bit.textContent = `${Math.round(5900 + Math.random() * 220)} kb/s`;
    cpu.textContent = `CPU ${(3.8 + Math.random() * 1.2).toFixed(1)}%`;
  });
}

function animateDeckMeters(root) {
  const meters = [...root.querySelectorAll("[data-deck-meter]")].map((m) => [...m.children]);
  meters.forEach((segments) => paintMeter(segments, 0.55));

  let t = 0;
  return whileVisible(root, 110, () => {
    t += 0.12;
    meters.forEach((segs, i) => {
      const level = 0.45 + 0.3 * Math.sin(t * 1.6 + i * 0.7) + 0.12 * Math.sin(t * 3.9 + i);
      paintMeter(segs, Math.max(0, level));
    });
  });
}
