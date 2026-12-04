// Shared by deploy stamping and the optional browser refresh. Never infer an
// asset from a tag: optional formats and architectures can be missing.
export const RELEASE_API = "https://api.github.com/repos/worxbend/scenedeck/releases/latest";
const RELEASES = "https://github.com/worxbend/scenedeck/releases";
const FORMATS = { binary: "", tar: ".tar.gz", appimage: ".AppImage", flatpak: ".flatpak" };

export function normalizeRelease(raw) {
  if (!/^v\d+\.\d+\.\d+$/.test(raw?.tag_name) || !Array.isArray(raw.assets) || raw.draft || raw.prerelease) {
    throw new Error("Expected a published vX.Y.Z release with an asset inventory");
  }
  const tag = raw.tag_name;
  const version = tag.slice(1);
  const assets = {};
  for (const [format, suffix] of Object.entries(FORMATS)) {
    for (const arch of ["amd64", "arm64"]) {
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
  const asset = (key) => release.assets[key] ?? null;
  return {
    version: release.tag,
    page: release.url,
    metadata: { softwareVersion: release.version, downloadUrl: release.url },
    asset: (key) => ({ href: asset(key), hidden: !asset(key) }),
    requires: (key) => ({ hidden: !asset(key) }),
    unavailable: (format) => ({ hidden: !unavailable(release, format) }),
    command: (key) => command[key],
  };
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
