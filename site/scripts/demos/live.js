/* ---- Live page ----------------------------------------------------------- */

import { SCENES, ACCENTS } from "./fixtures.js";
import { cssVar } from "../theme/tokens.js";
import { applyAccent } from "../theme/accent.js";

export function initLive() {
  const cards = document.getElementById("live-cards");
  const chips = document.getElementById("accent-chips");
  const program = document.getElementById("live-program");
  if (!cards) return;

  SCENES.forEach((scene, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "scene-card";
    button.style.setProperty("--scene-accent", cssVar(scene.accent));
    button.setAttribute("aria-pressed", String(index === 0));
    if (index === 0) button.setAttribute("data-program", "");
    button.innerHTML = `
      <span class="scene-card__tally"><span class="pip pip--live"></span>PGM</span>
      <span class="scene-card__name">${scene.name}</span>
      <span class="legend">Primary</span>`;

    button.addEventListener("click", () => {
      cards.querySelectorAll(".scene-card").forEach((card) => {
        card.removeAttribute("data-program");
        card.setAttribute("aria-pressed", "false");
      });
      button.setAttribute("data-program", "");
      button.setAttribute("aria-pressed", "true");
      program.textContent = scene.name;

      // A program take is the one moment the background reacts to the page:
      // the tally lamps run across the panel wall.
      window.dispatchEvent(new CustomEvent("scenedeck:take", { detail: { index } }));
    });

    cards.append(button);
  });

  ACCENTS.forEach((accent, index) => {
    const hex = cssVar(accent.token);
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "chip";
    chip.setAttribute("aria-pressed", String(index === 0));
    chip.innerHTML = `<span class="chip__swatch" style="--swatch:${hex}"></span>${accent.label}`;

    chip.addEventListener("click", () => {
      chips.querySelectorAll(".chip").forEach((c) => c.setAttribute("aria-pressed", "false"));
      chip.setAttribute("aria-pressed", "true");
      applyAccent(hex);
    });

    chips.append(chip);
  });
}
