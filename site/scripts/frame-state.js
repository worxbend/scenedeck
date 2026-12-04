/** Shared scroll/pointer snapshot. Written once per frame, read by everything
 *  else — so nothing else is allowed to touch scrollY during a frame. */
export const frameState = {
  progress: 0,
  pointerX: 0,
  pointerY: 0,
};

/* ---- Scroll progress ----------------------------------------------------- */
/* One rAF-throttled scroll handler for the whole page. It reads at the top of
   the frame and writes only custom properties, so nothing here can trigger a
   synchronous layout in the middle of a frame. */

export function initScroll() {
  const root = document.documentElement;
  const rail = document.getElementById("rail");
  let queued = false;

  const measure = () => {
    queued = false;
    const max = root.scrollHeight - window.innerHeight;
    const progress = max > 0 ? Math.min(1, Math.max(0, window.scrollY / max)) : 0;
    frameState.progress = progress;
    root.style.setProperty("--sp", progress.toFixed(4));
    rail.toggleAttribute("data-scrolled", window.scrollY > 40);
  };

  const onScroll = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(measure);
  };

  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll, { passive: true });
  measure();
}

/* ---- Pointer ------------------------------------------------------------- */
/* A single passive listener that only records values. The background samples
   them once per frame rather than reacting per event. */

export function initPointer() {
  window.addEventListener(
    "pointermove",
    (event) => {
      frameState.pointerX = (event.clientX / window.innerWidth) * 2 - 1;
      frameState.pointerY = (event.clientY / window.innerHeight) * 2 - 1;
    },
    { passive: true }
  );
}
