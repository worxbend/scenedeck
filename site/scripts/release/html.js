// Applies a normalized release to the authored HTML text, for deploy stamping
// and the check that the authored fallback matches release.json.
import { releaseMarkers } from "./model.js";

const MARKER_TAG = /<[^!][^>]*\bdata-release-[^>]*>/g;
const VERSION_TEXT = /(<[^>]+\bdata-release-version[^>]*>)[^<]*/g;
const COMMAND_TEXT = /(<code\b[^>]*\sdata-release-command(?:="([^"]*)")?[^>]*><span[^>]*>\$<\/span>)[^<]*/g;

const escapeHTML = (text) => text.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
// A bare attribute reads as "", as it does in the DOM's dataset.
function attribute(tag, name) {
  const match = tag.match(new RegExp(`\\s${name}(?:="([^"]*)")?(?=[\\s/>])`));
  return match ? (match[1] ?? "") : undefined;
}
const hiddenValue = (hidden) => (hidden ? "" : null);
function setAttribute(tag, name, value) {
  tag = tag.replace(new RegExp(` ${name}(?:="[^"]*")?(?=[\\s>])`, "g"), "");
  return value === null ? tag : tag.replace(/>$/, ` ${name}${value === "" ? "" : `="${escapeHTML(value)}"`}>`);
}

function stampTag(tag, markers) {
  const asset = attribute(tag, "data-release-asset");
  if (asset !== undefined) {
    const { href, hidden } = markers.asset(asset);
    tag = setAttribute(tag, "href", href);
    tag = setAttribute(tag, "hidden", hiddenValue(hidden));
  }
  const required = attribute(tag, "data-release-requires");
  if (required !== undefined) tag = setAttribute(tag, "hidden", hiddenValue(markers.requires(required).hidden));
  const format = attribute(tag, "data-release-unavailable");
  if (format !== undefined) tag = setAttribute(tag, "hidden", hiddenValue(markers.unavailable(format).hidden));
  const copy = attribute(tag, "data-release-copy");
  if (copy !== undefined) tag = setAttribute(tag, "data-copy", markers.copy(copy));
  if (tag.includes("data-release-page")) tag = setAttribute(tag, "href", markers.page);
  return tag;
}

function stampMetadata(html, metadata) {
  for (const [field, text] of Object.entries(metadata)) {
    html = html.replace(new RegExp(`("${field}"\\s*:\\s*")[^"]*(")`), (_, open, close) => `${open}${text}${close}`);
  }
  return html;
}

// Only our explicit markers are rewritten; no broad filename substitution.
export function renderReleaseHTML(html, release) {
  const markers = releaseMarkers(release);
  html = html.replace(MARKER_TAG, (tag) => stampTag(tag, markers));
  html = html.replace(VERSION_TEXT, (_, open) => `${open}${markers.version}`);
  html = html.replace(COMMAND_TEXT, (_, prompt, key) => `${prompt} ${escapeHTML(markers.command(key ?? ""))}`);
  return stampMetadata(html, markers.metadata);
}
