/* ---- Motion pause -------------------------------------------------------- */
/* The inline head script applies a stored pause before first paint; this only
   wires the button. Like the theme toggle, the name stays fixed and
   aria-pressed carries the state. */

import { motionPaused, setMotionPaused } from "../activity.js";

export function initMotion() {
  const toggle = document.getElementById("motion-toggle");
  const sync = () => toggle.setAttribute("aria-pressed", String(motionPaused()));

  toggle.addEventListener("click", () => {
    const paused = !motionPaused();
    try {
      if (paused) localStorage.setItem("scenedeck-motion", "off");
      else localStorage.removeItem("scenedeck-motion");
    } catch (e) {
      /* Storage blocked; the choice just will not persist. */
    }
    setMotionPaused(paused);
    sync();
  });

  sync();
}
