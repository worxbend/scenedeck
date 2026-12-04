"""Offline fixtures shared by the release tooling tests (never presented as built release artifacts)."""
import hashlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
# The tools import their shared package the way `python3 tools/<script>.py` finds it.
sys.path.insert(0, str(TOOLS))

from scenedeck_release.common import APP_ID, ELF_MACHINES
from scenedeck_release.flatpak import FLATPAK_ARCHES, isolated_env
from scenedeck_release.payloads import SBOM_TARGET_PROPERTY, TARGET_TRIPLES

VERSION = "1.2.3"
COMMIT = "a" * 40
DESKTOP_ENTRY = b"[Desktop Entry]\nExec=scenedeck\n"
# Where the fixture runtime's section header table starts; the squashfs payload follows it.
RUNTIME_SECTION_HEADERS = 64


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
    data[18:20] = ELF_MACHINES[arch].to_bytes(2, "little")
    if appimage:
        data[8:11] = b"AI\x02"
    return bytes(data)


def payloads(base, arch):
    app = APP_ID
    return {
        f"{base}/usr/bin/scenedeck": (elf(arch), 0o755),
        f"{base}/usr/share/applications/{app}.desktop": (DESKTOP_ENTRY, 0o644),
        f"{base}/usr/share/metainfo/{app}.metainfo.xml": (
            f'<component><releases><release version="{VERSION}"/></releases></component>'.encode(), 0o644),
        f"{base}/usr/share/icons/hicolor/scalable/apps/{app}.svg": (b"<svg/>", 0o644),
        f"{base}/usr/share/icons/hicolor/256x256/apps/{app}.png": (b"fixture-png", 0o644),
    }


def appimage_runtime(arch, section_headers=RUNTIME_SECTION_HEADERS, entry_size=64, entries=1):
    """A type-2 runtime stub: an ELF64 header whose section header table ends where the payload starts."""
    header = bytearray(elf(arch, appimage=True))
    header[0x28:0x30] = section_headers.to_bytes(8, "little")
    header[0x3A:0x3C] = entry_size.to_bytes(2, "little")
    header[0x3C:0x3E] = entries.to_bytes(2, "little")
    return bytes(header) + bytes(section_headers + entry_size * entries - len(header))


def appimage_files(arch):
    """The AppDir files the verifier reads back, keyed by their path inside the payload."""
    return {"usr/bin/scenedeck": elf(arch), f"usr/share/applications/{APP_ID}.desktop": DESKTOP_ENTRY}


def appimage(path, arch, files=None):
    """Build an AppImage-shaped file with REAL squashfs bytes from mksquashfs; it never runs."""
    files = appimage_files(arch) if files is None else files
    with tempfile.TemporaryDirectory(prefix="scenedeck-appimage-fixture-") as tmp:
        root = Path(tmp) / "AppDir"
        root.mkdir()
        for name, data in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_bytes(data)
        squashfs = Path(tmp) / "payload.squashfs"
        subprocess.run(["mksquashfs", str(root), str(squashfs), "-quiet", "-no-progress", "-all-root"],
                       check=True, capture_output=True, timeout=30)
        path.write_bytes(appimage_runtime(arch) + squashfs.read_bytes())


def zsync_control(appimage_path, name=None, sha1=None, length=None):
    """The header of a zsync control file for `appimage_path`; each argument overrides one field."""
    data = appimage_path.read_bytes()
    name = appimage_path.name if name is None else name
    sha1 = hashlib.sha1(data).hexdigest() if sha1 is None else sha1
    length = len(data) if length is None else length
    return (f"zsync: 0.6.2\nFilename: {name}\nBlocksize: 2048\nLength: {length}\n"
            f"SHA-1: {sha1}\n\nfixture-checksums").encode()


def sbom(arch, version=VERSION, name="scenedeck"):
    """The fields of a cargo-cyclonedx SBOM that verify-release.py checks."""
    return {"bomFormat": "CycloneDX", "specVersion": "1.5",
            "metadata": {"component": {"type": "application", "name": name, "version": version},
                         "properties": [{"name": SBOM_TARGET_PROPERTY, "value": TARGET_TRIPLES[arch]}]},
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


def flatpak_metadata(app=APP_ID, arch="amd64", version=VERSION):
    native_arch = FLATPAK_ARCHES[arch]
    ref = f"app/{app}/{native_arch}/master"
    metadata = (f"[Application]\nname={app}\nruntime=org.gnome.Platform/{native_arch}/48\n"
                f"sdk=org.gnome.Sdk/{native_arch}/48\ncommand=scenedeck\n")
    xml = (f'<component type="desktop-application"><id>{app}</id><name>SceneDeck fixture</name>'
           '<summary>Native container fixture only, not an application build</summary>'
           f'<releases><release version="{version}"/></releases></component>')
    return ref, metadata, xml


def native_flatpak(path, arch="amd64", app=APP_ID, version=VERSION):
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
        env = isolated_env(root)
        for command in (["flatpak", "build-export", "--disable-sandbox",
                         f"--arch={FLATPAK_ARCHES[arch]}", str(repo), str(build)],
                        ["flatpak", "build-bundle", f"--arch={FLATPAK_ARCHES[arch]}",
                         str(repo), str(path), app]):
            subprocess.run(command, env=env, check=True, capture_output=True, text=True, timeout=30)


def fixture(directory, arch="amd64", optional=None):
    optional = optional or {"flatpak": False, "zsync": False}
    base = release.prefix(VERSION, arch)
    (directory / base).write_bytes(elf(arch))
    (directory / base).chmod(0o755)
    appimage(directory / (base + ".AppImage"), arch)
    (directory / (base + ".AppImage")).chmod(0o755)
    tarball(directory / (base + ".tar.gz"), payloads(base, arch))
    (directory / (base + ".cdx.json")).write_text(json.dumps(sbom(arch)))
    if optional["flatpak"]:
        native_flatpak(directory / (base + ".flatpak"), arch)
    if optional["zsync"]:
        (directory / (base + ".AppImage.zsync")).write_bytes(zsync_control(directory / (base + ".AppImage")))
    return base
