// Applies a normalized release to the live page, for the browser refresh.
import { commands, unavailable } from "./model.js";

export function applyRelease(document, release) {
  const command = commands(release);
  // Parse before any change, so a malformed block leaves the page as authored.
  const json = document.querySelector('script[type="application/ld+json"]');
  const metadata = json ? JSON.parse(json.textContent) : null;
  document.querySelectorAll("[data-release-version]").forEach((el) => { el.textContent = release.tag; });
  document.querySelectorAll("[data-release-page]").forEach((el) => { el.href = release.url; });
  document.querySelectorAll("[data-release-asset]").forEach((el) => {
    const url = release.assets[el.dataset.releaseAsset];
    el.hidden = !url;
    if (url) el.setAttribute("href", url);
    else el.removeAttribute("href");
  });
  document.querySelectorAll("[data-release-requires]").forEach((el) => {
    el.hidden = !release.assets[el.dataset.releaseRequires];
  });
  document.querySelectorAll("[data-release-unavailable]").forEach((el) => {
    el.hidden = !unavailable(release, el.dataset.releaseUnavailable);
  });
  document.querySelectorAll("[data-release-command]").forEach((el) => {
    // Preserve the coloured prompt, but replace only the command text.
    el.lastChild.nodeValue = ` ${command[el.dataset.releaseCommand]}`;
  });
  document.querySelectorAll("[data-release-copy]").forEach((el) => {
    el.setAttribute("data-copy", command[el.dataset.releaseCopy]);
  });
  if (json) {
    metadata.softwareVersion = release.version;
    metadata.downloadUrl = release.url;
    json.textContent = JSON.stringify(metadata, null, 2);
  }
}
