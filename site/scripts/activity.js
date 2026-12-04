// Retain intersection state: showing a tab need not trigger another observer
// entry. Every decorative loop reconciles the same visibility/motion policy.
export const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

// The visitor's own pause from the rail toggle. It stops what reduced motion
// stops without asking anyone to change an OS setting (WCAG 2.2.2).
const MOTION_CHANGE = "scenedeck:motion";

export const motionPaused = () => document.documentElement.dataset.motion === "off";

export const motionAllowed = () => !reducedMotion.matches && !motionPaused();

export function setMotionPaused(paused) {
  if (paused) document.documentElement.dataset.motion = "off";
  else delete document.documentElement.dataset.motion;
  window.dispatchEvent(new CustomEvent(MOTION_CHANGE));
}

export function watchActivity({ element, change, requireFocus = false }) {
  let intersecting = !element || !("IntersectionObserver" in window);
  let focused = requireFocus ? document.hasFocus() : true;
  const reconcile = () => change(intersecting && !document.hidden && motionAllowed() && focused);
  const focus = () => { focused = true; reconcile(); };
  const blur = () => { focused = false; reconcile(); };
  let observer;
  if (element && "IntersectionObserver" in window) {
    observer = new IntersectionObserver(([entry]) => {
      intersecting = entry.isIntersecting;
      reconcile();
    });
    observer.observe(element);
  }
  document.addEventListener("visibilitychange", reconcile);
  reducedMotion.addEventListener("change", reconcile);
  window.addEventListener(MOTION_CHANGE, reconcile);
  if (requireFocus) {
    window.addEventListener("focus", focus);
    window.addEventListener("blur", blur);
  }
  reconcile();
  return () => {
    observer?.disconnect();
    document.removeEventListener("visibilitychange", reconcile);
    reducedMotion.removeEventListener("change", reconcile);
    window.removeEventListener(MOTION_CHANGE, reconcile);
    window.removeEventListener("focus", focus);
    window.removeEventListener("blur", blur);
    change(false);
  };
}

export function whileVisible(element, ms, tick) {
  let timer = 0;
  return watchActivity({ element, change: (active) => {
    if (active && !timer) timer = setInterval(tick, ms);
    else if (!active && timer) { clearInterval(timer); timer = 0; }
  } });
}

/** CSS loops tick style every frame even off screen. `data-idle` holds them
 *  (base.css) while the region is off screen, the tab is hidden or motion is
 *  off; they resume from the held frame. */
export function holdLoopsWhileIdle(element) {
  return watchActivity({ element, change: (active) => element.toggleAttribute("data-idle", !active) });
}
