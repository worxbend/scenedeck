"""Inspect the bytes of one architecture's release payloads before they enter the inventory."""
import hashlib
import json
import re
import tarfile
import xml.etree.ElementTree as ET
from pathlib import Path

from scenedeck_release.common import APP_ID, check_elf64, file_sha, require
from scenedeck_release.flatpak import inspect_flatpak

TARGET_TRIPLES = {"amd64": "x86_64-unknown-linux-gnu", "arm64": "aarch64-unknown-linux-gnu"}
SBOM_TARGET_PROPERTY = "cdx:rustc:sbom:target:triple"


def check_executable(header, arch, name):
    check_elf64(header, arch, name)
    if name.endswith(".AppImage"):
        require(header[8:11] == b"AI\x02", "expected a type-2 AppImage")


def inspect_sbom(path, version, arch):
    """Check the cargo-cyclonedx SBOM describes this package version on this architecture."""
    try:
        bom = json.loads(path.read_text())
        component = bom["metadata"]["component"]
        identity = (bom["bomFormat"], component["name"], component["version"])
        properties = {item["name"]: item["value"] for item in bom["metadata"]["properties"]}
    except (ValueError, KeyError, TypeError) as error:
        raise ValueError("malformed CycloneDX SBOM") from error
    require(identity == ("CycloneDX", "scenedeck", version), "SBOM package identity mismatch")
    require(properties.get(SBOM_TARGET_PROPERTY) == TARGET_TRIPLES[arch], "SBOM target architecture mismatch")


def inspect_executables(directory, base, arch, check_modes):
    for name in (base, base + ".AppImage"):
        path = directory / name
        if check_modes:
            require(path.stat().st_mode & 0o111, f"not executable: {name}")
        with path.open("rb") as stream:
            check_executable(stream.read(64), arch, name)


def tarball_layout(base):
    """The exact files the tarball carries, and every directory above them."""
    files = {
        f"{base}/usr/bin/scenedeck",
        f"{base}/usr/share/applications/{APP_ID}.desktop",
        f"{base}/usr/share/metainfo/{APP_ID}.metainfo.xml",
        f"{base}/usr/share/icons/hicolor/scalable/apps/{APP_ID}.svg",
        f"{base}/usr/share/icons/hicolor/256x256/apps/{APP_ID}.png",
    }
    directories = {str(parent) for name in files for parent in Path(name).parents if str(parent) != "."}
    return files, directories


def inspect_tarball(directory, base, version):
    files, directories = tarball_layout(base)
    binary_sha = file_sha(directory / base)
    with tarfile.open(directory / (base + ".tar.gz"), "r:gz") as archive:
        seen = set()
        found = set()
        for member in archive:
            name = member.name.rstrip("/")
            require(name not in seen, "duplicate tarball member")
            seen.add(name)
            require((member.isdir() and name in directories) or (member.isfile() and name in files),
                    f"unexpected or linked tarball member: {name}")
            if not member.isfile():
                continue
            found.add(name)
            require(member.size > 0, "empty tarball payload")
            stream = archive.extractfile(member)
            assert stream is not None
            with stream:
                if name.endswith("/usr/bin/scenedeck"):
                    require(member.mode & 0o111, "tarball binary is not executable")
                    require(hashlib.file_digest(stream, "sha256").hexdigest() == binary_sha,
                            "tarball and standalone binary differ")
                elif name.endswith(".metainfo.xml"):
                    release = ET.fromstring(stream.read()).find("releases/release")
                    require(release is not None and release.attrib.get("version") == version,
                            "tarball AppStream version mismatch")
        require(found == files, "tarball missing required payloads")


def inspect_zsync(path, appimage):
    with path.open("rb") as stream:
        header = stream.read(8192).split(b"\n\n", 1)[0].decode("ascii")
    filenames = re.findall(r"^Filename: (.+)$", header, re.MULTILINE)
    require(filenames == [appimage], "zsync names a different AppImage")


def inspect_payloads(directory, base, arch, optional, check_modes=True):
    version = base.removeprefix("scenedeck-").removesuffix(f"-linux-{arch}")
    inspect_executables(directory, base, arch, check_modes)
    inspect_tarball(directory, base, version)
    inspect_sbom(directory / (base + ".cdx.json"), version, arch)
    if optional["flatpak"]:
        inspect_flatpak(directory / (base + ".flatpak"), version, arch)
    if optional["zsync"]:
        inspect_zsync(directory / (base + ".AppImage.zsync"), base + ".AppImage")
