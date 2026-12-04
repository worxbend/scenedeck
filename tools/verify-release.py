#!/usr/bin/env python3
"""Create/verify an exact release inventory; extract only flat, regular transfer files."""
import argparse
import json
import stat
from pathlib import Path

from scenedeck_release.common import ELF_MACHINES, check_commit, check_version, file_sha, require
from scenedeck_release.payloads import inspect_payloads
from scenedeck_release.transfer import extract_flat

MANDATORY = ("", ".tar.gz", ".AppImage", ".cdx.json")
OPTIONAL = {"flatpak": ".flatpak", "zsync": ".AppImage.zsync"}


def prefix(version, arch):
    check_version(version)
    require(arch in ELF_MACHINES, "unsupported architecture")
    return f"scenedeck-{version}-linux-{arch}"


def manifest(directory, version, arch, commit, optional, create, check_modes=True):
    check_commit(commit)
    base = prefix(version, arch)
    path = directory / (base + ".manifest.json")
    payloads = {base + suffix for suffix in MANDATORY}
    payloads.update(base + suffix for key, suffix in OPTIONAL.items() if optional[key])
    for name in payloads:
        item = directory / name
        require(item.is_file() and not item.is_symlink() and item.stat().st_size > 0,
                f"missing, linked or empty artifact: {name}")
    inspect_payloads(directory, base, arch, optional, check_modes)
    data = {"schema": 1, "version": version, "arch": arch, "commit": commit,
            "optional": optional,
            "assets": [{"name": name, "size": (directory / name).stat().st_size,
                        "sha256": file_sha(directory / name)} for name in sorted(payloads)]}
    if create:
        require(not path.exists(), "refuse replacing an existing manifest")
        path.write_text(json.dumps(data, indent=2) + "\n")
    else:
        require(json.loads(path.read_text()) == data, "release manifest differs from actual bytes or source identity")
    checksums = "".join(f"{file_sha(directory / name)}  {name}\n" for name in sorted(payloads | {path.name}))
    sums = directory / (base + ".SHA256SUMS")
    if create:
        require(not sums.exists(), "refuse replacing existing checksums")
        sums.write_text(checksums)
    else:
        require(sums.read_text() == checksums, "checksum inventory or bytes do not match")
    return payloads | {path.name, sums.name}


def verify(directory, version, arches, commit, check_modes=True):
    require(directory.is_dir() and not directory.is_symlink(), "expected a real artifact directory")
    require(all(stat.S_ISREG(item.lstat().st_mode) and item.stat().st_nlink == 1
                for item in directory.iterdir()), "linked or non-file artifact")
    expected = set()
    for arch in arches:
        data = json.loads((directory / (prefix(version, arch) + ".manifest.json")).read_text())
        optional = data.get("optional", {})
        require(set(optional) == set(OPTIONAL) and all(type(v) is bool for v in optional.values()),
                "invalid optional-format inventory")
        expected |= manifest(directory, version, arch, commit, optional, False, check_modes)
    actual = {item.name for item in directory.iterdir()}
    require(actual == expected, f"artifact set mismatch: missing={expected - actual}, unexpected={actual - expected}")
    return sorted(expected)


def extract(archive_path, directory, version, arch):
    base = prefix(version, arch)
    allowed = {base + suffix for suffix in (*MANDATORY, *OPTIONAL.values(), ".manifest.json", ".SHA256SUMS")}
    extract_flat(archive_path, directory, allowed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["create", "verify", "extract"])
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--arch", action="append", choices=ELF_MACHINES, required=True)
    parser.add_argument("--flatpak", action="store_true")
    parser.add_argument("--zsync", action="store_true")
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--downloaded", action="store_true",
                        help="HTTP downloads have no Unix modes; still check tar payload executability")
    args = parser.parse_args()
    require(len(args.arch) == len(set(args.arch)), "duplicate architectures")
    if args.command == "extract":
        require(len(args.arch) == 1 and args.archive, "extract requires one arch and archive")
        extract(args.archive, args.directory, args.version, args.arch[0])
    elif args.command == "create":
        require(len(args.arch) == 1, "create requires one arch")
        manifest(args.directory, args.version, args.arch[0], args.commit,
                 {"flatpak": args.flatpak, "zsync": args.zsync}, True)
        verify(args.directory, args.version, args.arch, args.commit)
    else:
        for name in verify(args.directory, args.version, args.arch, args.commit, not args.downloaded):
            print(name)


if __name__ == "__main__":
    main()
