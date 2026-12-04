/* ---- Reveals ------------------------------------------------------------- */

import { reducedMotion } from "../activity.js";

export function initReveals() {
  const root = document.documentElement;
  const targets = [...document.querySelectorAll("[data-reveal]")];

  if (reducedMotion.matches || !("IntersectionObserver" in window)) return;

  // Opting in here is what arms the CSS. Until this attribute exists every
  // target renders normally, so the page is never blank waiting on a script.
  root.setAttribute("data-reveal-active", "");

  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        entry.target.setAttribute("data-shown", "");
        observer.unobserve(entry.target);
      }
    },
    { rootMargin: "-8% 0px -12% 0px", threshold: 0 }
  );

  targets.forEach((el) => observer.observe(el));

  // Watchdog. If the observer has not reported anything a second in — a
  // starved main thread, a browser quirk — drop the gate entirely rather than
  // leave the page hidden. Correctness of content beats the animation.
  setTimeout(() => {
    if (!document.querySelector("[data-reveal][data-shown]")) {
      observer.disconnect();
      root.removeAttribute("data-reveal-active");
    }
  }, 1000);
}
