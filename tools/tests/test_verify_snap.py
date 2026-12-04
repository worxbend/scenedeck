"""Snap inventory, metadata and Store readback checks of verify-snap.py."""
import copy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from fixtures import COMMIT, ELF_MACHINES, VERSION, elf, load
from scenedeck_release.common import file_sha

snap = load("verify-snap")


class SnapVerification(unittest.TestCase):
    def test_manifest_exact_pair_and_tampering(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for arch in ELF_MACHINES:
                arch_dir = directory / arch
                arch_dir.mkdir()
                (arch_dir / f"scenedeck_{VERSION}_{arch}.snap").write_bytes(b"Snap checksum fixture")
                with patch.object(snap, "inspect"):
                    snap.inventory(arch_dir, VERSION, [arch], COMMIT, True)
                for path in arch_dir.iterdir(): path.rename(directory / path.name)
                arch_dir.rmdir()
            with patch.object(snap, "inspect"):
                snap.inventory(directory, VERSION, list(ELF_MACHINES), COMMIT)
                (directory / f"scenedeck_{VERSION}_amd64.snap").write_bytes(b"tampered")
                with self.assertRaises(ValueError): snap.inventory(directory, VERSION, list(ELF_MACHINES), COMMIT)

    def test_snap_metadata_and_elf_rejections(self):
        metadata = {"name": "scenedeck", "version": VERSION, "architectures": ["amd64"], "confinement": "strict",
                    "base": "core24", "apps": {"scenedeck": {"command": "bin/scenedeck"}}}
        import yaml
        for field, value in [(None, None), ("name", "other"), ("version", "0.0.1"), ("architectures", ["arm64"]), ("confinement", "classic")]:
            changed = copy.deepcopy(metadata)
            if field: changed[field] = value
            with self.subTest(field=field), patch.object(snap.subprocess, "check_output", side_effect=[yaml.safe_dump(changed).encode(), elf("amd64")]):
                if field:
                    with self.assertRaises(ValueError): snap.inspect(Path("fixture.snap"), VERSION, "amd64")
                else: snap.inspect(Path("fixture.snap"), VERSION, "amd64")
        with patch.object(snap.subprocess, "check_output", side_effect=[yaml.safe_dump(metadata).encode(), elf("arm64")]):
            with self.assertRaises(ValueError): snap.inspect(Path("fixture.snap"), VERSION, "amd64")

    def test_store_downgrade_and_exact_readback(self):
        data = {"name": "scenedeck", "channel-map": []}
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for arch in ELF_MACHINES:
                path = directory / f"scenedeck_{VERSION}_{arch}.snap"
                path.write_bytes(arch.encode())
                data["channel-map"].append({"channel": {"track": "latest", "risk": "stable", "architecture": arch},
                                            "version": VERSION, "download": {"sha3-384": file_sha(path, "sha3_384"), "size": path.stat().st_size}})
            snap.verify_store(data, "stable", VERSION)
            snap.verify_store(data, "stable", VERSION, directory)
            with self.assertRaises(ValueError): snap.verify_store(data, "stable", "1.2.2")
            changed = copy.deepcopy(data)
            changed["channel-map"][0]["download"]["sha3-384"] = "bad"
            with self.assertRaises(ValueError): snap.verify_store(changed, "stable", VERSION, directory)
            with self.assertRaises(ValueError): snap.verify_store(data, "edge", VERSION, directory)


if __name__ == "__main__":
    unittest.main()
