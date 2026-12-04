/* ---- Stats --------------------------------------------------------------- */

import { whileVisible } from "../activity.js";

const GAUGES = [
  { id: "fps", label: "FPS", max: 60, value: 60, decimals: 1, unit: "of 60" },
  { id: "frame", label: "Avg frame render", max: 16.6, value: 3.4, decimals: 2, unit: "ms" },
  { id: "congestion", label: "Congestion", max: 1, value: 0.02, decimals: 2, unit: "0–1" },
];

const COUNTERS = [
  { label: "Render frames missed", value: 0 },
  { label: "Render frames skipped", value: 2 },
  { label: "Output frames missed", value: 0 },
  { label: "Output frames skipped", value: 0 },
];

export function initStats() {
  const wrap = document.getElementById("gauges");
  if (!wrap) return;

  // A 220-degree arc, drawn once and animated through stroke-dashoffset.
  const R = 70;
  const SWEEP = 220;
  const circumference = 2 * Math.PI * R;
  const arc = (circumference * SWEEP) / 360;

  const gauges = GAUGES.map((g) => {
    const el = document.createElement("div");
    el.className = "gauge";
    el.innerHTML = `
      <svg viewBox="0 0 180 140" role="img" aria-label="${g.label}">
        <path class="gauge__track" d="${arcPath(90, 92, R, SWEEP)}"
              stroke-dasharray="${arc} ${circumference}" />
        <path class="gauge__value" d="${arcPath(90, 92, R, SWEEP)}"
              stroke-dasharray="${arc} ${circumference}" stroke-dashoffset="${arc}" />
      </svg>
      <span class="gauge__readout" data-readout>0</span>
      <span class="legend">${g.label}</span>
      <span class="gauge__unit">${g.unit}</span>`;
    wrap.append(el);
    return { ...g, el, value: g.value, path: el.querySelector(".gauge__value"), readout: el.querySelector("[data-readout]") };
  });

  const counters = document.getElementById("counters");
  COUNTERS.forEach((c) => {
    const el = document.createElement("div");
    el.className = "counter";
    el.innerHTML = `<span class="counter__value">${c.value}</span><span class="legend">${c.label}</span>`;
    counters.append(el);
  });

  const paintGauge = (g) => {
    const fraction = Math.min(1, Math.max(0, g.value / g.max));
    g.path.setAttribute("stroke-dashoffset", String(arc * (1 - fraction)));
    g.readout.textContent = g.value.toFixed(g.decimals);

    // Severity thresholds mirror the app: FPS is bad when it falls, the other
    // two are bad when they rise.
    let severity = "ok";
    if (g.id === "fps") severity = fraction < 0.75 ? "error" : fraction < 0.92 ? "warn" : "ok";
    else severity = fraction > 0.75 ? "error" : fraction > 0.5 ? "warn" : "ok";
    g.el.dataset.severity = severity;
  };

  const bitrate = seededSeries(48, 6000, 260);
  const frame = seededSeries(48, 3.4, 0.55);
  const bitrateNow = document.getElementById("chart-bitrate-now");
  const frameNow = document.getElementById("chart-frame-now");

  const paintCharts = () => {
    drawSeries("chart-bitrate", "chart-bitrate-area", bitrate);
    drawSeries("chart-frame", "chart-frame-area", frame);
    bitrateNow.textContent = Math.round(bitrate[bitrate.length - 1]);
    frameNow.textContent = frame[frame.length - 1].toFixed(1);
  };

  gauges.forEach(paintGauge);
  paintCharts();

  // The Stats page polls OBS once a second; the illustrative demo follows it.
  whileVisible(document.getElementById("stats"), 1000, () => {
    gauges.forEach((g) => {
      const drift = { fps: 0.35, frame: 0.22, congestion: 0.012 }[g.id];
      g.value = clampTo(g, g.value + (Math.random() - 0.5) * drift * 2);
      paintGauge(g);
    });
    bitrate.push(clamp(bitrate[bitrate.length - 1] + (Math.random() - 0.5) * 420, 4800, 6800));
    bitrate.shift();
    frame.push(clamp(frame[frame.length - 1] + (Math.random() - 0.5) * 0.7, 1.8, 7.5));
    frame.shift();
    paintCharts();
  });
}

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

function clampTo(g, v) {
  if (g.id === "fps") return clamp(v, 54, 60);
  if (g.id === "frame") return clamp(v, 1.8, 7.5);
  return clamp(v, 0, 0.14);
}

function arcPath(cx, cy, r, sweep) {
  const start = 180 + (180 - sweep) / 2;
  const end = start + sweep;
  const p = (deg) => [cx + r * Math.cos((deg * Math.PI) / 180), cy + r * Math.sin((deg * Math.PI) / 180)];
  const [x1, y1] = p(start);
  const [x2, y2] = p(end);
  return `M ${x1.toFixed(2)} ${y1.toFixed(2)} A ${r} ${r} 0 ${sweep > 180 ? 1 : 0} 1 ${x2.toFixed(2)} ${y2.toFixed(2)}`;
}

/** A deterministic wander, so the first paint is identical on every load. */
function seededSeries(n, base, spread) {
  const out = [];
  let v = base;
  for (let i = 0; i < n; i++) {
    v += (Math.sin(i * 1.7) + Math.sin(i * 0.43) * 0.6) * spread * 0.25;
    out.push(v);
  }
  return out;
}

function drawSeries(lineId, areaId, values) {
  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = max - min || 1;
  const step = 320 / (values.length - 1);

  const points = values.map((v, i) => [i * step, 92 - ((v - min) / range) * 84]);
  const d = points.map(([x, y], i) => `${i ? "L" : "M"} ${x.toFixed(1)} ${y.toFixed(1)}`).join(" ");

  document.getElementById(lineId).setAttribute("d", d);
  document.getElementById(areaId).setAttribute("d", `${d} L 320 96 L 0 96 Z`);
}
