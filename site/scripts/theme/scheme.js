/* ---- Colour scheme ------------------------------------------------------- */

import { reducedMotion } from "../activity.js";

export function initTheme() {
  const root = document.documentElement;
  const toggle = document.getElementById("theme-toggle");
  const system = window.matchMedia("(prefers-color-scheme: dark)");

  const isDark = () => root.dataset.theme === "dark";

  // The accessible name stays fixed in index.html; only aria-pressed carries the
  // state, so the name never contradicts it.
  const sync = () => {
    toggle.setAttribute("aria-pressed", String(isDark()));
  };

  const apply = (dark) => {
    if (dark) root.dataset.theme = "dark";
    else root.dataset.theme = "light";
    sync();
    window.dispatchEvent(new CustomEvent("scenedeck:theme", { detail: { dark } }));
  };

  toggle.addEventListener("click", () => {
    const next = !isDark();
    try {
      localStorage.setItem("scenedeck-theme", next ? "dark" : "light");
    } catch (e) {
      /* Storage blocked; the choice just will not persist. */
    }

    // The View Transition is pure decoration — if the browser lacks it, or the
    // visitor asked for less motion, the swap simply happens.
    if (document.startViewTransition && !reducedMotion.matches) {
      document.startViewTransition(() => apply(next));
    } else {
      apply(next);
    }
  });

  // Follow the system only while the visitor has not made an explicit choice.
  system.addEventListener("change", (event) => {
    let stored = null;
    try {
      stored = localStorage.getItem("scenedeck-theme");
    } catch (e) {
      /* ignore */
    }
    if (!stored) apply(event.matches);
  });

  sync();
}
