/* ---- Release stamping ---------------------------------------------------- */
/* The markup already carries working links for the release that was current
   when the page was built, and the deploy rewrites them. This is a third
   layer: if the API answers, the page matches the newest release even between
   deploys. If it does not, nothing changes and every link still works. */

import { RELEASE_API, normalizeRelease } from "./model.js";
import { applyRelease } from "./dom.js";

export async function refreshRelease() {
  // A failed optional lookup deliberately leaves the immutable authored links.
  let release;
  try {
    const response = await fetch(RELEASE_API, {
      headers: { Accept: "application/vnd.github+json" },
      signal: AbortSignal.timeout(8000),
    });
    if (!response.ok) return;
    release = normalizeRelease(await response.json());
  } catch (error) {
    return; // Offline, malformed, timed out or rate-limited: use the fallback.
  }
  try {
    applyRelease(document, release);
  } catch (error) {
    // The API answered but this page's own markup could not take the update,
    // such as a malformed JSON-LD block: say so and keep the authored links.
    console.warn("[scenedeck] release refresh skipped", error);
  }
}
