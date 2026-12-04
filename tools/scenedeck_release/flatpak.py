"""Inspect a Flatpak single-file bundle by importing it natively into a private repository."""
import configparser
import os
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

from scenedeck_release.common import APP_ID, require

FLATPAK_ARCHES = {"amd64": "x86_64", "arm64": "aarch64"}
PRIVATE_STATE = ("FLATPAK_USER_DIR", "FLATPAK_SYSTEM_DIR", "FLATPAK_CONFIG_DIR",
                 "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR")


def isolated_env(root):
    """An environment whose Flatpak and XDG state lives under `root`, so host installations stay untouched."""
    env = os.environ.copy()
    for key in PRIVATE_STATE:
        location = root / key
        location.mkdir(mode=0o700)
        env[key] = str(location)
    return env


def flatpak_identity(ref, metadata, appstream, version, arch):
    """Validate native-import readback; this seam alone does not validate bytes."""
    native_arch = FLATPAK_ARCHES[arch]
    require(ref.strip() == f"app/{APP_ID}/{native_arch}/master", "Flatpak ref identity mismatch")
    try:
        config = configparser.ConfigParser(interpolation=None)
        config.read_string(metadata)
        application = config["Application"]
        require(application["name"] == APP_ID and application["command"] == "scenedeck",
                "Flatpak application identity mismatch")
        runtime = application["runtime"].split("/")
        require(len(runtime) == 3 and runtime[1] == native_arch, "Flatpak runtime architecture mismatch")
        component = ET.fromstring(appstream)
        require(component.tag == "component" and component.findtext("id") == APP_ID,
                "Flatpak AppStream identity mismatch")
        release = component.find("releases/release")
        require(release is not None and release.attrib.get("version") == version,
                "Flatpak AppStream version mismatch")
    except (configparser.Error, KeyError, ET.ParseError) as error:
        raise ValueError("malformed Flatpak identity metadata") from error


def inspect_flatpak(path, version, arch):
    # Native import verifies the actual single-file format/objects, offline.
    # https://docs.flatpak.org/en/latest/single-file-bundles.html
    require(all(shutil.which(tool) for tool in ("flatpak", "ostree")),
            "Flatpak verification requires native flatpak and ostree tools; refusing optional bundle")
    with tempfile.TemporaryDirectory(prefix="scenedeck-flatpak-verify-") as tmp:
        root = Path(tmp)
        env = isolated_env(root)
        repo = root / "repo"

        def run(*command):
            try:
                return subprocess.run(command, env=env, check=True, capture_output=True,
                                      text=True, timeout=120).stdout
            except (OSError, subprocess.SubprocessError, UnicodeError) as error:
                raise ValueError("native Flatpak bundle inspection failed") from error

        run("ostree", f"--repo={repo}", "init", "--mode=archive-z2")
        run("flatpak", "build-import-bundle", str(repo), str(path.resolve()))
        ref = run("ostree", f"--repo={repo}", "refs").strip()
        require(ref == f"app/{APP_ID}/{FLATPAK_ARCHES[arch]}/master", "Flatpak ref identity mismatch")
        metadata = run("flatpak", "repo", f"--metadata={ref}", str(repo))
        appstream = run("ostree", f"--repo={repo}", "cat", ref,
                        f"/files/share/metainfo/{APP_ID}.metainfo.xml")
        flatpak_identity(ref, metadata, appstream, version, arch)
