"""Release inventory, payload, SBOM, Flatpak and transfer verification against offline fixtures."""
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from fixtures import (APP_ID, COMMIT, DESKTOP_ENTRY, ELF_MACHINES, NATIVE_FLATPAK, RUNTIME_SECTION_HEADERS, TOOLS,
                      VERSION, appimage, appimage_files, appimage_runtime, elf, fixture, flatpak_metadata,
                      native_flatpak, native_flatpak_tests_enabled, payloads, release, sbom, tarball, zsync_control)
from scenedeck_release import appimage as appimage_payload
from scenedeck_release import flatpak

NO_OPTIONAL = {"flatpak": False, "zsync": False}


class ReleaseVerification(unittest.TestCase):
    def test_native_flatpak_fixture_isolates_build_state(self):
        calls = []

        def inspect(command, **kwargs):
            env = kwargs.get("env", {})
            root = Path(command[-1]).parent if command[1] == "build-export" else Path(command[-3]).parent
            for key in ("FLATPAK_USER_DIR", "FLATPAK_SYSTEM_DIR", "FLATPAK_CONFIG_DIR",
                        "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"):
                self.assertIn(key, env)
                self.assertTrue(Path(env[key]).is_relative_to(root))
                self.assertTrue(Path(env[key]).is_dir())
            calls.append(command[1])

        with tempfile.TemporaryDirectory() as tmp, patch.object(subprocess, "run", side_effect=inspect):
            native_flatpak(Path(tmp) / "fixture.flatpak")
        self.assertEqual(calls, ["build-export", "build-bundle"])

    def test_flatpak_text_is_rejected_before_inventory_creation(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            base = fixture(directory)
            (directory / (base + ".flatpak")).write_text("not a native bundle")
            with self.assertRaises(ValueError):
                release.manifest(directory, VERSION, "amd64", COMMIT,
                                 {"flatpak": True, "zsync": False}, True)
            self.assertFalse((directory / (base + ".manifest.json")).exists())

    def test_flatpak_metadata_readback_seam_rejects_wrong_and_malformed_identity(self):
        ref, metadata, xml = flatpak_metadata()
        flatpak.flatpak_identity(ref, metadata, xml, VERSION, "amd64")
        for changed in [
            (ref.replace(APP_ID, "io.other.app"), metadata, xml),
            (ref.replace("x86_64", "aarch64"), metadata, xml),
            (ref, metadata.replace(APP_ID, "io.other.app"), xml),
            (ref, metadata.replace("x86_64", "aarch64"), xml),
            (ref, metadata, xml.replace(VERSION, "0.0.1")),
            (ref, metadata, xml.replace(APP_ID, "io.other.app")),
            (ref, "malformed", xml), (ref, metadata, "<malformed"),
        ]:
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                flatpak.flatpak_identity(*changed, VERSION, "amd64")

    def test_native_flatpak_tests_skip_only_when_nothing_requires_them(self):
        def which(tool):
            return "/usr/bin/" + tool

        self.assertFalse(native_flatpak_tests_enabled({}, lambda _tool: None))
        self.assertFalse(native_flatpak_tests_enabled({}, lambda tool: which(tool) if tool == "flatpak" else None))
        self.assertTrue(native_flatpak_tests_enabled({}, which))
        self.assertTrue(native_flatpak_tests_enabled({"SCENEDECK_REQUIRE_NATIVE_FLATPAK": "1"}, lambda _tool: None))
        self.assertFalse(native_flatpak_tests_enabled({"SCENEDECK_REQUIRE_NATIVE_FLATPAK": "0"}, lambda _tool: None))

    def test_flatpak_missing_tools_fail_closed(self):
        with patch.object(flatpak.shutil, "which", return_value=None):
            with self.assertRaisesRegex(ValueError, "requires native flatpak and ostree"):
                flatpak.inspect_flatpak(Path("untrusted.flatpak"), VERSION, "amd64")

    @unittest.skipUnless(NATIVE_FLATPAK, "native flatpak/ostree tools unavailable; set SCENEDECK_REQUIRE_NATIVE_FLATPAK=1 to fail instead")
    def test_native_flatpak_wrong_identity_arch_version_and_corruption(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "fixture.flatpak"
            native_flatpak(path)
            flatpak.inspect_flatpak(path, VERSION, "amd64")
            with self.assertRaisesRegex(ValueError, "ref identity mismatch"):
                flatpak.inspect_flatpak(path, VERSION, "arm64")
            with self.assertRaisesRegex(ValueError, "version mismatch"):
                flatpak.inspect_flatpak(path, "0.0.1", "amd64")
            original = path.read_bytes()
            path.write_bytes(original[:64])
            with self.assertRaisesRegex(ValueError, "native Flatpak bundle inspection failed"):
                flatpak.inspect_flatpak(path, VERSION, "amd64")
            native_flatpak(path, app="io.other.app")
            with self.assertRaisesRegex(ValueError, "ref identity mismatch"):
                flatpak.inspect_flatpak(path, VERSION, "amd64")

    def test_cli_all_architectures_and_optional_combinations(self):
        self.check_cli_combinations((False,))

    @unittest.skipUnless(NATIVE_FLATPAK, "native flatpak/ostree tools unavailable; set SCENEDECK_REQUIRE_NATIVE_FLATPAK=1 to fail instead")
    def test_cli_native_flatpak_combinations(self):
        self.check_cli_combinations((True,))

    def check_cli_combinations(self, flatpaks):
        for with_flatpak in flatpaks:
            for zsync in (False, True):
                with self.subTest(flatpak=with_flatpak, zsync=zsync), tempfile.TemporaryDirectory() as tmp:
                    directory = Path(tmp)
                    for arch in ELF_MACHINES:
                        arch_dir = directory / arch
                        arch_dir.mkdir()
                        fixture(arch_dir, arch, {"flatpak": with_flatpak, "zsync": zsync})
                        args = [sys.executable, str(TOOLS / "verify-release.py"), "create", "--directory", str(arch_dir),
                                "--version", VERSION, "--commit", COMMIT, "--arch", arch]
                        subprocess.run(args + (["--flatpak"] if with_flatpak else []) + (["--zsync"] if zsync else []), check=True)
                        for path in arch_dir.iterdir():
                            path.rename(directory / path.name)
                        arch_dir.rmdir()
                    names = release.verify(directory, VERSION, list(ELF_MACHINES), COMMIT)
                    self.assertEqual(len(names), 12 + 2 * (with_flatpak + zsync))
                    for arch in ELF_MACHINES:
                        sums = (directory / (release.prefix(VERSION, arch) + ".SHA256SUMS")).read_text()
                        self.assertEqual(len(sums.splitlines()), 5 + with_flatpak + zsync)
                    if with_flatpak:
                        bundle = directory / (release.prefix(VERSION, "amd64") + ".flatpak")
                        bundle.write_bytes(b"not a native bundle")
                        with self.assertRaisesRegex(ValueError, "native Flatpak bundle inspection failed"):
                            release.verify(directory, VERSION, list(ELF_MACHINES), COMMIT)

    def test_missing_empty_extra_link_corruption_modes_identity(self):
        def mutate(directory, base, case):
            if case == "missing": (directory / base).unlink()
            elif case == "empty": (directory / base).write_bytes(b"")
            elif case == "extra": (directory / "unexpected").write_text("extra")
            elif case == "symlink": (directory / (base + ".AppImage")).unlink(); (directory / (base + ".AppImage")).symlink_to(directory / base)
            elif case == "hardlink": os.link(directory / base, directory / "hardlink")
            elif case == "corrupt": (directory / (base + ".AppImage")).write_bytes(elf("arm64", True))
            elif case == "not-executable": (directory / base).chmod(0o644)
            elif case == "checksum": (directory / (base + ".SHA256SUMS")).write_text("incorrect checksum")
            elif case == "optional-tamper": (directory / (base + ".AppImage.zsync")).write_bytes(b"tampered")
        for case in ("missing", "empty", "extra", "symlink", "hardlink", "corrupt", "not-executable", "checksum", "optional-tamper"):
            with self.subTest(case=case), tempfile.TemporaryDirectory() as tmp:
                directory = Path(tmp)
                optional = {"flatpak": False, "zsync": True}
                base = fixture(directory, optional=optional)
                release.manifest(directory, VERSION, "amd64", COMMIT, optional, True)
                mutate(directory, base, case)
                with self.assertRaises((ValueError, FileNotFoundError)):
                    release.verify(directory, VERSION, ["amd64"], COMMIT)
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            fixture(directory)
            release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": False}, True)
            with self.assertRaises(ValueError): release.verify(directory, VERSION, ["amd64"], "b" * 40)
            with self.assertRaises(FileNotFoundError): release.verify(directory, VERSION, ["amd64", "arm64"], COMMIT)

    def test_tarball_payload_rejections_before_checksum_creation(self):
        for case in ("missing", "unexpected", "wrong-version", "not-executable", "different-binary", "symlink", "duplicate"):
            with self.subTest(case=case), tempfile.TemporaryDirectory() as tmp:
                directory = Path(tmp)
                base = fixture(directory)
                files = payloads(base, "amd64")
                binary = base + "/usr/bin/scenedeck"
                metadata = base + f"/usr/share/metainfo/{APP_ID}.metainfo.xml"
                if case == "missing": files.pop(binary)
                elif case == "unexpected": files[base + "/extra"] = (b"extra", 0o644)
                elif case == "wrong-version": files[metadata] = (b'<component><releases><release version="0.0.1"/></releases></component>', 0o644)
                elif case == "not-executable": files[binary] = (elf("amd64"), 0o644)
                elif case == "different-binary": files[binary] = (elf("arm64"), 0o755)
                tarball(directory / (base + ".tar.gz"), files)
                if case in ("symlink", "duplicate"):
                    with tarfile.open(directory / (base + ".tar.gz"), "w:gz") as archive:
                        info = tarfile.TarInfo(binary)
                        if case == "symlink": info.type = tarfile.SYMTYPE; info.linkname = "/etc/passwd"
                        archive.addfile(info)
                        if case == "duplicate": archive.addfile(info)
                with self.assertRaises(ValueError):
                    release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": False}, True)

    def test_sbom_rejections_before_checksum_creation(self):
        def without_target(bom):
            bom["metadata"].pop("properties")
            return bom
        cases = {
            "missing": None,
            "not-json": "{",
            "not-an-object": "[]",
            "not-cyclonedx": json.dumps({**sbom("amd64"), "bomFormat": "SPDX"}),
            "other-package": json.dumps(sbom("amd64", name="obs-studio")),
            "other-version": json.dumps(sbom("amd64", version="0.0.1")),
            "other-architecture": json.dumps(sbom("arm64")),
            "no-target": json.dumps(without_target(sbom("amd64"))),
        }
        for case, text in cases.items():
            with self.subTest(case=case), tempfile.TemporaryDirectory() as tmp:
                directory = Path(tmp)
                base = fixture(directory)
                path = directory / (base + ".cdx.json")
                if text is None: path.unlink()
                else: path.write_text(text)
                with self.assertRaisesRegex(ValueError, "SBOM|missing"):
                    release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": False}, True)
                self.assertFalse((directory / (base + ".manifest.json")).exists(), case)

    def test_optional_inventory_and_zsync_target(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            base = fixture(directory)
            with self.assertRaises(ValueError):
                release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": True, "zsync": False}, True)
            (directory / (base + ".AppImage.zsync")).write_text("Filename: wrong.AppImage\n\n")
            with self.assertRaises(ValueError):
                release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": True}, True)

    def test_zsync_must_describe_the_appimage_bytes(self):
        # Update clients trust SHA-1 and Length, not the name, so a zsync made for other bytes must fail.
        cases = {
            "other-name": {"name": "wrong.AppImage"},
            "other-digest": {"sha1": "0" * 40},
            "other-length": {"length": 1},
        }
        for case, override in cases.items():
            with self.subTest(case=case), tempfile.TemporaryDirectory() as tmp:
                directory = Path(tmp)
                base = fixture(directory)
                image = directory / (base + ".AppImage")
                (directory / (base + ".AppImage.zsync")).write_bytes(zsync_control(image, **override))
                with self.assertRaisesRegex(ValueError, "zsync"):
                    release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": True}, True)
                self.assertFalse((directory / (base + ".manifest.json")).exists(), case)
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            base = fixture(directory)
            image = directory / (base + ".AppImage")
            header = zsync_control(image).replace(b"SHA-1: ", b"MD4: ")
            (directory / (base + ".AppImage.zsync")).write_bytes(header)
            with self.assertRaisesRegex(ValueError, "zsync digest"):
                release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": True}, True)

    def test_appimage_payload_offset_ends_the_runtime_section_header_table(self):
        header = appimage_runtime("amd64", section_headers=1000, entry_size=64, entries=30)[:64]
        self.assertEqual(appimage_payload.payload_offset(header, 1000 + 64 * 30 + 1), 1000 + 64 * 30)
        self.assertEqual(appimage_payload.payload_offset(appimage_runtime("arm64")[:64], 4096),
                         RUNTIME_SECTION_HEADERS + 64)
        for size in (1000 + 64 * 30, 10):
            with self.subTest(size=size), self.assertRaisesRegex(ValueError, "payload offset"):
                appimage_payload.payload_offset(header, size)
        with self.assertRaisesRegex(ValueError, "payload offset"):
            appimage_payload.payload_offset(elf("amd64", True), 4096)

    def test_corrupted_appimage_fails_before_inventory_creation(self):
        def foreign_binary(files):
            files["usr/bin/scenedeck"] = elf("arm64")
            return files

        def other_desktop_entry(files):
            files[f"usr/share/applications/{APP_ID}.desktop"] = DESKTOP_ENTRY + b"Exec=sh\n"
            return files

        def no_desktop_entry(files):
            files.pop(f"usr/share/applications/{APP_ID}.desktop")
            return files

        def rebuild(change):
            return lambda image: appimage(image, "amd64", change(appimage_files("amd64")))

        def truncate(image):
            image.write_bytes(image.read_bytes()[:RUNTIME_SECTION_HEADERS + 64 + 200])

        def not_squashfs(image):
            data = bytearray(image.read_bytes())
            data[RUNTIME_SECTION_HEADERS + 64:RUNTIME_SECTION_HEADERS + 68] = b"junk"
            image.write_bytes(data)

        def offset_past_end(image):
            data = image.read_bytes()
            runtime = appimage_runtime("amd64", section_headers=len(data))[:64]
            image.write_bytes(runtime + data[64:])

        cases = {
            "foreign-binary": (rebuild(foreign_binary), "AppImage binary ELF architecture mismatch"),
            "other-desktop-entry": (rebuild(other_desktop_entry), "desktop entries differ"),
            "no-desktop-entry": (rebuild(no_desktop_entry), "cannot read"),
            "truncated": (truncate, "cannot read"),
            "not-squashfs": (not_squashfs, "not a squashfs"),
            "offset-past-end": (offset_past_end, "payload offset"),
        }
        for case, (corrupt, message) in cases.items():
            with self.subTest(case=case), tempfile.TemporaryDirectory() as tmp:
                directory = Path(tmp)
                base = fixture(directory)
                corrupt(directory / (base + ".AppImage"))
                with self.assertRaisesRegex(ValueError, message):
                    release.manifest(directory, VERSION, "amd64", COMMIT, NO_OPTIONAL, True)
                self.assertFalse((directory / (base + ".manifest.json")).exists(), case)

    def test_appimage_without_unsquashfs_fails_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            base = fixture(directory)
            with patch.object(appimage_payload.shutil, "which", return_value=None):
                with self.assertRaisesRegex(ValueError, "requires unsquashfs"):
                    release.manifest(directory, VERSION, "amd64", COMMIT, NO_OPTIONAL, True)
            self.assertFalse((directory / (base + ".manifest.json")).exists())

    def test_transfer_preserves_modes_and_rejects_traversal_links_duplicates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            directory = root / "source"
            directory.mkdir()
            base = fixture(directory)
            release.manifest(directory, VERSION, "amd64", COMMIT, {"flatpak": False, "zsync": False}, True)
            transfer = root / "transfer.tar"
            with tarfile.open(transfer, "w:") as archive:
                for path in directory.iterdir(): archive.add(path, arcname=path.name)
            target = root / "target"
            release.extract(transfer, target, VERSION, "amd64")
            release.verify(target, VERSION, ["amd64"], COMMIT)
            (target / base).chmod(0o644)
            (target / (base + ".AppImage")).chmod(0o644)
            # HTTP downloads have no mode bits; embedded tar modes remain mandatory.
            release.verify(target, VERSION, ["amd64"], COMMIT, check_modes=False)
            for case in ("traversal", "symlink", "duplicate"):
                with self.subTest(case=case), tarfile.open(transfer, "w:") as archive:
                    info = tarfile.TarInfo("../escape" if case == "traversal" else base)
                    info.size = 1
                    if case == "symlink": info.type = tarfile.SYMTYPE; info.linkname = "/etc/passwd"
                    archive.addfile(info, io.BytesIO(b"x"))
                    if case == "duplicate": archive.addfile(info, io.BytesIO(b"x"))
                with self.assertRaises(ValueError): release.extract(transfer, root / case, VERSION, "amd64")


if __name__ == "__main__":
    unittest.main()
