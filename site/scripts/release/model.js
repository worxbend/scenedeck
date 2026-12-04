// Shared by deploy stamping and the optional browser refresh. Never infer an
// asset from a tag: optional formats and architectures can be missing.
export const RELEASE_API = "https://api.github.com/repos/worxbend/scenedeck/releases/latest";
const RELEASES = "https://github.com/worxbend/scenedeck/releases";
const FORMATS = { binary: "", tar: ".tar.gz", appimage: ".AppImage", flatpak: ".flatpak" };
const ARCHES = ["amd64", "arm64"];
// Every key a marker may name. Anything else is an authoring mistake, and both
// renderers refuse it rather than silently hiding a block or copying "undefined".
const RELEASE_KEYS = {
  formats: Object.keys(FORMATS),
  assets: Object.keys(FORMATS).flatMap((format) => ARCHES.map((arch) => `${format}-${arch}`)),
  commands: Object.keys(commands({ assets: {} })),
};

export function normalizeRelease(raw) {
  if (!/^v\d+\.\d+\.\d+$/.test(raw?.tag_name) || !Array.isArray(raw.assets) || raw.draft || raw.prerelease) {
    throw new Error("Expected a published vX.Y.Z release with an asset inventory");
  }
  const tag = raw.tag_name;
  const version = tag.slice(1);
  const assets = {};
  for (const [format, suffix] of Object.entries(FORMATS)) {
    for (const arch of ARCHES) {
      const name = `scenedeck-${version}-linux-${arch}${suffix}`;
      const url = `${RELEASES}/download/${tag}/${name}`;
      if (raw.assets.some((asset) => asset.name === name && asset.browser_download_url === url)) {
        assets[`${format}-${arch}`] = url;
      }
    }
  }
  return { tag, version, url: `${RELEASES}/tag/${tag}`, assets };
}

// The state each data-release-* marker takes for a release. The deploy stamp
// and the browser refresh both read this one table, so they cannot drift.
export function releaseMarkers(release) {
  const command = commands(release);
  const asset = (marker, key) => release.assets[known(marker, RELEASE_KEYS.assets, key)] ?? null;
  return {
    version: release.tag,
    page: release.url,
    metadata: { softwareVersion: release.version, downloadUrl: release.url },
    asset: (key) => {
      const href = asset("asset", key);
      return { href, hidden: !href };
    },
    requires: (key) => ({ hidden: !asset("requires", key) }),
    unavailable: (format) => ({ hidden: !unavailable(release, known("unavailable", RELEASE_KEYS.formats, format)) }),
    command: (key) => command[known("command", RELEASE_KEYS.commands, key)],
    copy: (key) => command[known("copy", RELEASE_KEYS.commands, key)],
  };
}

function known(marker, keys, key) {
  if (!keys.includes(key)) throw new Error(`Unknown release marker: data-release-${marker}="${key}"`);
  return key;
}

function commands(release) {
  const file = (key) => release.assets[key]?.split("/").pop();
  const appimage = file("appimage-amd64");
  const binary = file("binary-amd64");
  const flatpak = file("flatpak-amd64");
  return {
    "appimage-chmod": appimage ? `chmod +x ${appimage}` : "",
    "appimage-run": appimage ? `./${appimage}` : "",
    "binary-run": binary ? `chmod +x ${binary} && ./${binary}` : "",
    "flatpak-install": flatpak ? `flatpak install --user ./${flatpak}` : "",
  };
}

function unavailable(release, format) {
  return !Object.keys(release.assets).some((key) => key.startsWith(`${format}-`));
}
