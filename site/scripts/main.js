/* ============================================================================
   Entry point.
   ============================================================================
   Order matters here. Everything that affects what the visitor sees and can
   operate runs immediately; the two renderers are deferred until after the
   load event and an idle slot, so WebGL code never competes with the
   hero for bandwidth or main thread.
   ========================================================================== */

import { initScroll, initPointer } from "./frame-state.js";
import { initTheme } from "./theme/scheme.js";
import { initMotion } from "./chrome/motion.js";
import { initReveals } from "./chrome/reveals.js";
import { initCopy } from "./chrome/copy.js";
import { initTabs } from "./chrome/tabs.js";
import { initLightbox } from "./chrome/lightbox.js";
import { refreshRelease } from "./release/refresh.js";
import { initLive } from "./demos/live.js";
import { initMixer } from "./demos/mixer.js";
import { initStats } from "./demos/stats.js";
import { initGraph } from "./demos/graph.js";
import { initDeck } from "./demos/deck.js";
import { holdLoopsWhileIdle } from "./activity.js";

initTheme();
initMotion();
initScroll();
initPointer();
initCopy();
initTabs();
initLightbox();

initDeck();
initLive();
initMixer();
initStats();
initGraph();

document.querySelectorAll("[data-loops]").forEach(holdLoopsWhileIdle);

// Reveals are wired after the demos so the nodes they create are observed too.
initReveals();

const idle = window.requestIdleCallback || ((fn) => setTimeout(fn, 200));

// The deploy already stamped the current release into the markup; this only
// catches the window between a release and the next deploy. It is strictly a
// nice-to-have, so it waits for an idle slot rather than opening a
// third-party connection while the hero is still painting.
idle(() => refreshRelease());

const bootBackground = () => {
  idle(() => {
    import("./background/index.js")
      .then((module) => module.initBackground())
      .catch((error) => console.warn("[scenedeck] background unavailable:", error));
  });
};

if (document.readyState === "complete") bootBackground();
else window.addEventListener("load", bootBackground, { once: true });
