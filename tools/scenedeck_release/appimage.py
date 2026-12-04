"""Inspect a type-2 AppImage by reading files out of its squashfs payload in place.

Running the AppImage (`--appimage-extract`) would execute the artifact under test,
and the amd64 publish job cannot run the arm64 AppImage at all.
"""
import shutil
import subprocess

from scenedeck_release.common import APP_ID, check_elf64, require

ELF64_HEADER_SIZE = 64
SQUASHFS_MAGIC = b"hsqs"
BINARY = "usr/bin/scenedeck"
DESKTOP_ENTRY = f"usr/share/applications/{APP_ID}.desktop"


def payload_offset(header, size):
    """Where the squashfs payload starts: right after the runtime's ELF64 section header table."""
    section_headers = int.from_bytes(header[0x28:0x30], "little")
    entry_size = int.from_bytes(header[0x3A:0x3C], "little")
    entries = int.from_bytes(header[0x3C:0x3E], "little")
    offset = section_headers + entry_size * entries
    require(ELF64_HEADER_SIZE < offset < size, "AppImage payload offset lies outside the file")
    return offset


def read_member(path, offset, member):
    try:
        return subprocess.run(["unsquashfs", "-o", str(offset), "-cat", str(path.resolve()), member],
                              check=True, capture_output=True, timeout=120).stdout
    except (OSError, subprocess.SubprocessError) as error:
        raise ValueError(f"cannot read {member} from the AppImage payload") from error


def inspect_appimage(path, arch, desktop_entry):
    """Check the payload holds an `arch` binary and the same desktop entry as the tarball."""
    require(shutil.which("unsquashfs"),
            "AppImage verification requires unsquashfs from squashfs-tools; refusing the AppImage")
    with path.open("rb") as stream:
        offset = payload_offset(stream.read(ELF64_HEADER_SIZE), path.stat().st_size)
        stream.seek(offset)
        require(stream.read(len(SQUASHFS_MAGIC)) == SQUASHFS_MAGIC, "AppImage payload is not a squashfs image")
    # linuxdeploy strips the bundled binary and sets its RUNPATH, so it never equals the standalone executable.
    check_elf64(read_member(path, offset, BINARY)[:ELF64_HEADER_SIZE], arch, "AppImage binary")
    require(read_member(path, offset, DESKTOP_ENTRY) == desktop_entry, "AppImage and tarball desktop entries differ")
