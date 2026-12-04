// Applies a normalized release to the authored HTML text, for deploy stamping
// and the check that the authored fallback matches release.json.
import { commands, unavailable } from "./model.js";

const escapeHTML = (text) => text.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
const attribute = (tag, name) => tag.match(new RegExp(`\\b${name}="([^"]*)"`))?.[1];
function setAttribute(tag, name, value) {
  tag = tag.replace(new RegExp(` ${name}(?:="[^"]*")?(?=[\\s>])`, "g"), "");
  return value === null ? tag : tag.replace(/>$/, ` ${name}${value === "" ? "" : `="${escapeHTML(value)}"`}>`);
}

// Only our explicit markers are rewritten; no broad filename substitution.
export function renderReleaseHTML(html, release) {
  const command = commands(release);
  html = html.replace(/<[^!][^>]*\bdata-release-[^>]*>/g, (tag) => {
    const asset = attribute(tag, "data-release-asset");
    if (asset) {
      tag = setAttribute(tag, "href", release.assets[asset] ?? null);
      tag = setAttribute(tag, "hidden", release.assets[asset] ? null : "");
    }
    const required = attribute(tag, "data-release-requires");
    if (required) tag = setAttribute(tag, "hidden", release.assets[required] ? null : "");
    const format = attribute(tag, "data-release-unavailable");
    if (format) tag = setAttribute(tag, "hidden", unavailable(release, format) ? null : "");
    const copy = attribute(tag, "data-release-copy");
    if (copy) tag = setAttribute(tag, "data-copy", command[copy]);
    if (tag.includes("data-release-page")) tag = setAttribute(tag, "href", release.url);
    return tag;
  });
  html = html.replace(/(<[^>]+\bdata-release-version[^>]*>)[^<]*/g, `$1${release.tag}`);
  html = html.replace(/(<code\b[^>]*data-release-command="([^"]+)"[^>]*><span[^>]*>\$<\/span>)[^<]*/g,
    (_, prompt, key) => `${prompt} ${escapeHTML(command[key])}`);
  return html.replace(/("softwareVersion"\s*:\s*")[^"]*(")/, `$1${release.version}$2`)
    .replace(/("downloadUrl"\s*:\s*")[^"]*(")/, `$1${release.url}$2`);
}
