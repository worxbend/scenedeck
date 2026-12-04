/* ---- Dynamic colour ------------------------------------------------------ */
/* Picking a scene accent re-derives the whole primary tonal family from that
   one hue and writes it back as custom properties — which is what Material You
   does, done in the open. The WebGL layer reads the same hue, so the metal and
   the signal retint with the page in one motion. */

import { hexToOklch, oklchToHex, contrast } from "./color.js";
import { cssVar } from "./tokens.js";

let selectedAccent = null;
let watchingTheme = false;

export function applyAccent(hex) {
  selectedAccent = hex;
  if (!watchingTheme) {
    watchingTheme = true;
    // Retain the selected hue, not the mode-specific roles derived from it.
    window.addEventListener("scenedeck:theme", () => applyAccent(selectedAccent));
  }
  const root = document.documentElement;
  const { C, H } = hexToOklch(hex);
  const chroma = Math.min(C, 0.2);
  const dark = root.dataset.theme === "dark";

  const tone = (L, scale = 1) => oklchToHex(L, chroma * scale, H);

  const roles = dark
    ? {
        "--md-primary": tone(0.82),
        "--md-on-primary": tone(0.26),
        "--md-primary-container": tone(0.4),
        "--md-on-primary-container": tone(0.9, 0.9),
      }
    : {
        "--md-primary": tone(0.48),
        "--md-on-primary": "#ffffff",
        "--md-primary-container": tone(0.92, 0.55),
        "--md-on-primary-container": tone(0.22),
      };

  // The palette is generated, so it gets checked rather than trusted. If a hue
  // lands short of AA against the surface it is darkened (light) or lightened
  // (dark) until it clears — the accent still reads, the text stays legible.
  // Without the surface token there is nothing true to measure against, so the
  // tone is left as derived rather than checked against a guessed colour.
  const surface = cssVar("--md-surface");
  if (!surface) console.warn("[scenedeck] --md-surface unset; accent contrast unchecked");
  let L = dark ? 0.82 : 0.48;
  while (surface && contrast(roles["--md-primary"], surface) < 4.5 && L > 0.1 && L < 0.98) {
    L += dark ? 0.02 : -0.02;
    roles["--md-primary"] = tone(L);
  }

  for (const [name, value] of Object.entries(roles)) root.style.setProperty(name, value);
  root.style.setProperty("--src-h", H.toFixed(2));
  root.style.setProperty("--src-c", chroma.toFixed(4));

  window.dispatchEvent(new CustomEvent("scenedeck:accent", { detail: { hex, hue: H, chroma } }));
}
