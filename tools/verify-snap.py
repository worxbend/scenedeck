#!/usr/bin/env python3
"""Verify Snap identity/checksums, prevent channel downgrades and read back Store bytes."""
import argparse
import json
import subprocess
import time
import urllib.request
from pathlib import Path

from scenedeck_release.common import ELF_MACHINES, check_commit, check_elf64, check_version, file_sha, require

STORE_INFO = "https://api.snapcraft.io/v2/snaps/info/scenedeck"
READBACK_ATTEMPTS = 20
READBACK_DELAY_SECONDS = 15


def check_snap_metadata(metadata, version, arch):
    require(metadata["name"] == "scenedeck" and str(metadata["version"]) == version,
            "Snap name/version mismatch")
    require(metadata["architectures"] == [arch], "Snap architecture mismatch")
    require(metadata["confinement"] == "strict" and metadata["base"] == "core24", "Snap confinement/base changed")
    require(metadata["apps"]["scenedeck"]["command"] == "bin/scenedeck", "unexpected Snap launcher")


def inspect(path, version, arch):
    import yaml  # Ubuntu's python3-yaml; no remote runtime dependencies.
    try:
        metadata = yaml.safe_load(subprocess.check_output(["unsquashfs", "-cat", str(path), "meta/snap.yaml"]))
        check_snap_metadata(metadata, version, arch)
    except (yaml.YAMLError, KeyError, TypeError) as error:
        raise ValueError("malformed Snap metadata") from error
    binary = subprocess.check_output(["unsquashfs", "-cat", str(path), "bin/scenedeck"])
    check_elf64(binary, arch, "Snap binary")


def inventory(directory, version, arches, commit, create=False):
    check_version(version)
    check_commit(commit)
    expected = set()
    for arch in arches:
        name = f"scenedeck_{version}_{arch}.snap"
        path = directory / name
        require(path.is_file() and not path.is_symlink() and path.stat().st_size > 0, "missing or empty Snap")
        inspect(path, version, arch)
        manifest = {"schema": 1, "commit": commit, "name": "scenedeck", "version": version,
                    "arch": arch, "filename": name, "size": path.stat().st_size, "sha256": file_sha(path)}
        manifest_path = directory / (name + ".manifest.json")
        sums_path = directory / (name + ".SHA256SUMS")
        if create:
            require(not manifest_path.exists() and not sums_path.exists(), "refuse replacing verification data")
            manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
        else:
            require(json.loads(manifest_path.read_text()) == manifest, "Snap manifest/source mismatch")
        sums = f"{file_sha(path)}  {name}\n{file_sha(manifest_path)}  {manifest_path.name}\n"
        if create:
            sums_path.write_text(sums)
        else:
            require(sums_path.read_text() == sums, "Snap checksums mismatch")
        expected.update([name, manifest_path.name, sums_path.name])
    require({p.name for p in directory.iterdir()} == expected, "unexpected or missing Snap artifacts")
    require(all(p.is_file() and not p.is_symlink() for p in directory.iterdir()), "linked Snap artifact")


class StoreNotReady(ValueError):
    """The Store does not serve the candidate yet; a later readback can still succeed."""


def store_entries(data, channel):
    require(data.get("name") == "scenedeck", "unexpected Store name")
    entries = {}
    for entry in data["channel-map"]:
        item = entry["channel"]
        if item["track"] == "latest" and item["risk"] == channel:
            arch = item["architecture"]
            require(arch not in entries, "duplicate Store architecture/channel")
            entries[arch] = entry
    return entries


def current_store_version(entry, channel):
    current = entry["version"]
    try:
        return check_version(current)
    except (TypeError, ValueError) as error:
        raise ValueError(f"current Store {channel} revision has non-numeric version {current!r}; "
                         "refusing to compare") from error


def check_no_downgrade(entries, channel, version):
    for arch in ELF_MACHINES:
        entry = entries.get(arch)
        if entry is not None:
            require(current_store_version(entry, channel) <= check_version(version), "refuse Snap channel downgrade")


def check_readback(entries, version, directory):
    for arch in ELF_MACHINES:
        entry = entries.get(arch)
        if entry is None or entry["version"] != version:
            raise StoreNotReady("Store version is not yet the candidate")
        path = directory / f"scenedeck_{version}_{arch}.snap"
        # A re-run can upload a new revision under the same version, and the
        # Store keeps serving the older same-version bytes until the release
        # propagates, so a byte or size mismatch can still resolve.
        if entry["download"]["sha3-384"] != file_sha(path, "sha3_384"):
            raise StoreNotReady("Store bytes differ from validated Snap")
        if entry["download"]["size"] != path.stat().st_size:
            raise StoreNotReady("Store size mismatch")


def verify_store(data, channel, version, directory=None):
    """Check the downgrade rule, or with `directory` the exact Store readback of those Snaps."""
    try:
        entries = store_entries(data, channel)
        if directory is None:
            check_no_downgrade(entries, channel, version)
        else:
            check_readback(entries, version, directory)
    except (AttributeError, KeyError, TypeError) as error:
        raise ValueError("malformed Store metadata") from error


def fetch_store():
    request = urllib.request.Request(STORE_INFO, headers={"Snap-Device-Series": "16"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def check_store(channel, version, directory=None, attempts=1):
    """Read the Store until it verifies; retry only answers that can still change."""
    for attempt in range(1, attempts + 1):
        try:
            verify_store(fetch_store(), channel, version, directory)
            return
        # A network failure or a cut-off reply is transient; malformed or
        # mismatching metadata is the Store's answer and fails at once.
        except (StoreNotReady, OSError, json.JSONDecodeError):
            if attempt == attempts:
                raise
            time.sleep(READBACK_DELAY_SECONDS)


def require_store_scope(args):
    require(args.channel is not None and set(args.arch) == set(ELF_MACHINES),
            "Store verification requires both architectures/channel")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["create", "verify", "store-check", "store-readback"])
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--arch", choices=ELF_MACHINES, action="append", required=True)
    parser.add_argument("--channel", choices=["edge", "beta", "candidate", "stable"])
    args = parser.parse_args(argv)
    require(len(args.arch) == len(set(args.arch)), "duplicate architectures")
    inventory(args.directory, args.version, args.arch, args.commit, args.command == "create")
    if args.command == "store-check":
        require_store_scope(args)
        check_store(args.channel, args.version)
    elif args.command == "store-readback":
        require_store_scope(args)
        check_store(args.channel, args.version, args.directory, READBACK_ATTEMPTS)
    print(f"Verified {args.command}: SceneDeck {args.version}, {', '.join(args.arch)}")


if __name__ == "__main__":
    main()
