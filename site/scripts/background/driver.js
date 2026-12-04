/* ---- The driver ---------------------------------------------------------- */

import { frameState } from "../frame-state.js";
import { motionAllowed, watchActivity } from "../activity.js";
import { mesh, layout } from "../mesh.js";

export function driveBackground(layers, shared) {
  let raf = 0;
  let last = 0;
  let running = false;
  const drawable = trackContexts(layers);

  const frame = (now) => {
    raf = requestAnimationFrame(frame);
    const dt = Math.min((now - last) / 1000, 0.0333);
    last = now;

    mesh.time += dt;
    mesh.scroll = frameState.progress;

    // The pointer is damped rather than sprung: it is a follow, not an event,
    // and a cursor that overshoots reads as lag.
    const k = 1 - Math.pow(1 - 0.06, dt * 60);
    mesh.pointerX += (frameState.pointerX - mesh.pointerX) * k;
    mesh.pointerY += (frameState.pointerY - mesh.pointerY) * k;

    shared.burstEnergy = shared.burst.step(dt);

    for (const layer of drawable) layer.render(dt);
  };

  const start = () => {
    if (running) return;
    running = true;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  };

  const stop = () => {
    if (!running) return;
    running = false;
    cancelAnimationFrame(raf);
  };

  const paint = () => {
    if (!document.hidden) drawable.forEach((layer) => layer.render(0));
  };
  watchActivity({ requireFocus: true, change: (active) => {
    layers.forEach((layer) => layer.activity?.(active));
    if (active) start();
    else { stop(); paint(); }
  } });
  window.addEventListener("appearance:repaint", paint);

  observeResize(() => {
    layout(window.innerWidth, window.innerHeight, shared.config.nodes);
    for (const layer of layers) layer.resize();
    paint();
  });

  // A program take pushes a burst of traffic across the network.
  window.addEventListener("scenedeck:take", () => {
    if (document.hidden || !motionAllowed()) return;
    shared.burst.velocity += 9;
    shared.burst.to(1);
    clearTimeout(shared.release);
    shared.release = setTimeout(() => shared.burst.to(0), 380);
    window.dispatchEvent(new CustomEvent("mesh:burst"));
  });

  paint();
  layers.forEach((layer) => layer.canvas.setAttribute("data-live", ""));
}

/** three.js and pixi each restore their own GPU state after a WebGL context
 *  loss. Until that happens the stale canvas fades out, so the CSS fallback
 *  shows through, and the driver spends no frames on a layer that cannot draw.
 *  Returns the live set of layers that can draw. */
function trackContexts(layers) {
  const drawable = new Set(layers);
  for (const layer of layers) {
    layer.canvas.addEventListener("webglcontextlost", () => {
      drawable.delete(layer);
      layer.canvas.removeAttribute("data-live");
    });
    layer.canvas.addEventListener("webglcontextrestored", () => {
      drawable.add(layer);
      layer.canvas.setAttribute("data-live", "");
      if (!document.hidden) layer.render(0);
    });
  }
  return drawable;
}

/** ResizeObserver on the document element rather than a window listener: it
 *  also catches the mobile URL bar collapsing, which changes the viewport
 *  height without firing resize on every browser. */
function observeResize(fn) {
  const run = debounce(fn, 140);
  if ("ResizeObserver" in window) new ResizeObserver(run).observe(document.documentElement);
  else window.addEventListener("resize", run);
}

function debounce(fn, ms) {
  let timer = 0;
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => fn(...args), ms);
  };
}
