// Applies a normalized release to the live page, for the browser refresh.
import { releaseMarkers } from "./model.js";

// Each planner reads its marker's state first and returns the change, so the
// page is touched only after every marker has been resolved.
const PLANNERS = {
  "[data-release-version]": (el, markers) => () => { el.textContent = markers.version; },
  "[data-release-page]": (el, markers) => () => { el.href = markers.page; },
  "[data-release-asset]": (el, markers) => {
    const { href, hidden } = markers.asset(el.dataset.releaseAsset);
    return () => {
      el.hidden = hidden;
      if (href) el.setAttribute("href", href);
      else el.removeAttribute("href");
    };
  },
  "[data-release-requires]": (el, markers) => {
    const { hidden } = markers.requires(el.dataset.releaseRequires);
    return () => { el.hidden = hidden; };
  },
  "[data-release-unavailable]": (el, markers) => {
    const { hidden } = markers.unavailable(el.dataset.releaseUnavailable);
    return () => { el.hidden = hidden; };
  },
  "[data-release-command]": (el, markers) => {
    const text = ` ${markers.command(el.dataset.releaseCommand)}`;
    // Preserve the coloured prompt, but replace only the command text.
    return () => { el.lastChild.nodeValue = text; };
  },
  "[data-release-copy]": (el, markers) => {
    const text = markers.command(el.dataset.releaseCopy);
    return () => { el.setAttribute("data-copy", text); };
  },
};

export function applyRelease(document, release) {
  const markers = releaseMarkers(release);
  // Parse before any change, so a malformed block leaves the page as authored.
  const json = document.querySelector('script[type="application/ld+json"]');
  const metadata = json ? JSON.parse(json.textContent) : null;
  const changes = Object.entries(PLANNERS).flatMap(([selector, plan]) =>
    [...document.querySelectorAll(selector)].map((el) => plan(el, markers)));
  changes.forEach((change) => change());
  if (json) json.textContent = JSON.stringify(Object.assign(metadata, markers.metadata), null, 2);
}
