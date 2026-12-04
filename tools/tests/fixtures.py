"""Offline fixtures shared by the release tooling tests (never presented as built release artifacts)."""
import importlib.util
import io
import json
import os
import shutil
import subprocess
import tarfile
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
VERSION = "1.2.3"
COMMIT = "a" * 40


def load(name):
    """Import a hyphenated tools/ script as a module."""
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), TOOLS / (name + ".py"))
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


release = load("verify-release")


def elf(arch, appimage=False):
    data = bytearray(64)
    data[:6] = b"\x7fELF\x02\x01"
    data[18:20] = release.MACHINES[arch].to_bytes(2, "little")
    if appimage:
        data[8:11] = b"AI\x02"
    return bytes(data)


def payloads(base, arch):
    app = release.APP_ID
    return {
        f"{base}/usr/bin/scenedeck": (elf(arch), 0o755),
        f"{base}/usr/share/applications/{app}.desktop": (b"[Desktop Entry]\nExec=scenedeck\n", 0o644),
        f"{base}/usr/share/metainfo/{app}.metainfo.xml": (
            f'<component><releases><release version="{VERSION}"/></releases></component>'.encode(), 0o644),
        f"{base}/usr/share/icons/hicolor/scalable/apps/{app}.svg": (b"<svg/>", 0o644),
        f"{base}/usr/share/icons/hicolor/256x256/apps/{app}.png": (b"fixture-png", 0o644),
    }


def sbom(arch, version=VERSION, name="scenedeck"):
    """The fields of a cargo-cyclonedx SBOM that verify-release.py checks."""
    return {"bomFormat": "CycloneDX", "specVersion": "1.5",
            "metadata": {"component": {"type": "application", "name": name, "version": version},
                         "properties": [{"name": release.SBOM_TARGET_PROPERTY, "value": release.TARGET_TRIPLES[arch]}]},
            "components": []}


def tarball(path, contents):
    with tarfile.open(path, "w:gz") as archive:
        for name, (data, mode) in contents.items():
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), mode
            archive.addfile(info, io.BytesIO(data))


def native_flatpak_tests_enabled(environ=os.environ, which=shutil.which):
    """Run the native Flatpak tests when the tools exist; CI requires them, so a missing tool fails there."""
    return environ.get("SCENEDECK_REQUIRE_NATIVE_FLATPAK") == "1" or bool(which("flatpak") and which("ostree"))


NATIVE_FLATPAK = native_flatpak_tests_enabled()


def flatpak_metadata(app=release.APP_ID, arch="amd64", version=VERSION):
    native_arch = release.FLATPAK_ARCHES[arch]
    ref = f"app/{app}/{native_arch}/master"
    metadata = (f"[Application]\nname={app}\nruntime=org.gnome.Platform/{native_arch}/48\n"
                f"sdk=org.gnome.Sdk/{native_arch}/48\ncommand=scenedeck\n")
    xml = (f'<component type="desktop-application"><id>{app}</id><name>SceneDeck fixture</name>'
           '<summary>Native container fixture only, not an application build</summary>'
           f'<releases><release version="{version}"/></releases></component>')
    return ref, metadata, xml


def native_flatpak(path, arch="amd64", app=release.APP_ID, version=VERSION):
    """Build a REAL native container with metadata only; never install or run it."""
    with tempfile.TemporaryDirectory(prefix="scenedeck-flatpak-fixture-") as tmp:
        root = Path(tmp)
        build = root / "build"
        metadata_dir = build / "files/share/metainfo"
        metadata_dir.mkdir(parents=True)
        (build / "export").mkdir()
        _, metadata, xml = flatpak_metadata(app, arch, version)
        (build / "metadata").write_text(metadata)
        (metadata_dir / f"{app}.metainfo.xml").write_text(xml)
        repo = root / "repo"
        # Native fixture creation must not scan or mutate host Flatpak state.
        env = os.environ.copy()
        for key in ("FLATPAK_USER_DIR", "FLATPAK_SYSTEM_DIR", "FLATPAK_CONFIG_DIR",
                    "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"):
            location = root / key
            location.mkdir(mode=0o700)
            env[key] = str(location)
        for command in (["flatpak", "build-export", "--disable-sandbox",
                         f"--arch={release.FLATPAK_ARCHES[arch]}", str(repo), str(build)],
                        ["flatpak", "build-bundle", f"--arch={release.FLATPAK_ARCHES[arch]}",
                         str(repo), str(path), app]):
            subprocess.run(command, env=env, check=True, capture_output=True, text=True, timeout=30)


def fixture(directory, arch="amd64", optional=None):
    optional = optional or {"flatpak": False, "zsync": False}
    base = release.prefix(VERSION, arch)
    (directory / base).write_bytes(elf(arch))
    (directory / base).chmod(0o755)
    (directory / (base + ".AppImage")).write_bytes(elf(arch, True))
    (directory / (base + ".AppImage")).chmod(0o755)
    tarball(directory / (base + ".tar.gz"), payloads(base, arch))
    (directory / (base + ".cdx.json")).write_text(json.dumps(sbom(arch)))
    if optional["flatpak"]:
        native_flatpak(directory / (base + ".flatpak"), arch)
    if optional["zsync"]:
        (directory / (base + ".AppImage.zsync")).write_bytes(f"zsync: 0.6.2\nFilename: {base}.AppImage\n\nfixture".encode())
    return base
