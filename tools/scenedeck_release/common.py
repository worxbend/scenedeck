"""Checks every release verifier applies the same way: one policy, one place."""
import hashlib
import re

APP_ID = "io.scenedeck.app"
ELF_MACHINES = {"amd64": 62, "arm64": 183}
STABLE_VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")
SOURCE_COMMIT = re.compile(r"[0-9a-f]{40}")


def require(condition, message):
    """Fail verification with `message` unless `condition` holds."""
    if not condition:
        raise ValueError(message)


def file_sha(path, algorithm="sha256"):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, algorithm).hexdigest()


def check_version(version):
    """Return the numeric parts of a stable X.Y.Z version, the only kind SceneDeck releases."""
    require(STABLE_VERSION.fullmatch(version), f"expected a numeric stable X.Y.Z version, got {version!r}")
    return tuple(map(int, version.split(".")))


def check_commit(commit):
    require(SOURCE_COMMIT.fullmatch(commit), "expected a full 40-hex source commit")


def check_elf64(header, arch, subject):
    """Check the first 64 bytes name a little-endian ELF64 file for `arch`."""
    require(len(header) >= 64 and header[:6] == b"\x7fELF\x02\x01",
            f"{subject} is not a little-endian ELF64 executable")
    require(int.from_bytes(header[18:20], "little") == ELF_MACHINES[arch], f"{subject} ELF architecture mismatch")
