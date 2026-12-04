"""Snap inventory, metadata and Store readback checks of verify-snap.py."""
import contextlib
import copy
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from fixtures import COMMIT, ELF_MACHINES, VERSION, elf, load
from scenedeck_release.common import file_sha

snap = load("verify-snap")
SNAP_METADATA = {"name": "scenedeck", "version": VERSION, "architectures": ["amd64"], "confinement": "strict",
                 "base": "core24", "apps": {"scenedeck": {"command": "bin/scenedeck"}}}


def store_fixture(directory, channel="stable"):
    """Store info that serves exactly the Snaps written into `directory`."""
    data = {"name": "scenedeck", "channel-map": []}
    for arch in ELF_MACHINES:
        path = directory / f"scenedeck_{VERSION}_{arch}.snap"
        path.write_bytes(arch.encode())
        data["channel-map"].append({"channel": {"track": "latest", "risk": channel, "architecture": arch},
                                    "version": VERSION,
                                    "download": {"sha3-384": file_sha(path, "sha3_384"), "size": path.stat().st_size}})
    return data


def store_response(data):
    return io.BytesIO(json.dumps(data).encode())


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
        metadata = SNAP_METADATA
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


class SnapMalformedInput(unittest.TestCase):
    def test_malformed_snap_yaml_is_a_verification_error(self):
        import yaml
        without_apps = {key: value for key, value in SNAP_METADATA.items() if key != "apps"}
        for case, text in [("missing-key", yaml.safe_dump(without_apps)), ("not-a-mapping", "- scenedeck\n"),
                           ("apps-not-a-mapping", yaml.safe_dump({**SNAP_METADATA, "apps": ["scenedeck"]})),
                           ("not-yaml", "name: [unclosed\n")]:
            with self.subTest(case=case), patch.object(snap.subprocess, "check_output",
                                                       side_effect=[text.encode(), elf("amd64")]):
                with self.assertRaisesRegex(ValueError, "malformed Snap metadata"):
                    snap.inspect(Path("fixture.snap"), VERSION, "amd64")

    def test_malformed_store_metadata_is_a_verification_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            data = store_fixture(directory)
            entry = data["channel-map"][0]
            cases = {
                "not-an-object": [],
                "no-channel-map": {"name": "scenedeck"},
                "entry-without-channel": {**data, "channel-map": [{"version": VERSION}]},
                "entry-not-an-object": {**data, "channel-map": ["stable"]},
                "no-version": {**data, "channel-map": [{k: v for k, v in entry.items() if k != "version"}]},
            }
            for case, changed in cases.items():
                for readback in (None, directory):
                    with self.subTest(case=case, readback=readback is not None):
                        with self.assertRaisesRegex(ValueError, "malformed Store metadata"):
                            snap.verify_store(changed, "stable", VERSION, readback)
            # Only a readback compares the served bytes.
            entry.pop("download")
            with self.assertRaisesRegex(ValueError, "malformed Store metadata"):
                snap.verify_store(data, "stable", VERSION, directory)

    def test_a_non_numeric_current_store_version_is_named(self):
        with tempfile.TemporaryDirectory() as tmp:
            data = store_fixture(Path(tmp))
            for version in ("1.2.4-rc1", 5):
                data["channel-map"][0]["version"] = version
                with self.subTest(version=version), self.assertRaisesRegex(ValueError, f"non-numeric.*{version!r}"):
                    snap.verify_store(data, "stable", VERSION)


class SnapStoreRetries(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.ready = store_fixture(self.directory)

    @contextlib.contextmanager
    def store(self, *answers):
        replies = [answer if isinstance(answer, (Exception, io.BytesIO)) else store_response(answer) for answer in answers]
        with patch.object(snap.urllib.request, "urlopen", side_effect=replies) as urlopen, \
                patch.object(snap.time, "sleep") as sleep:
            yield urlopen, sleep

    def changed(self, edit):
        data = copy.deepcopy(self.ready)
        edit(data["channel-map"][0])
        return data

    def test_readback_waits_for_answers_that_can_still_change(self):
        not_yet = self.changed(lambda entry: entry.update(version="1.2.2"))
        older_same_version = self.changed(lambda entry: entry["download"].update({"sha3-384": "previous"}))
        for case, first in [("not-yet-candidate", not_yet), ("older-same-version-bytes", older_same_version),
                            ("offline", OSError("offline")), ("truncated", io.BytesIO(b"{"))]:
            with self.subTest(case=case), self.store(first, self.ready) as (urlopen, sleep):
                snap.check_store("stable", VERSION, self.directory, attempts=3)
                self.assertEqual(urlopen.call_count, 2)
                sleep.assert_called_once()

    def test_definitive_store_answers_fail_on_the_first_read(self):
        malformed = self.changed(lambda entry: entry.pop("download"))
        renamed = {**self.ready, "name": "other"}
        for case, answer in [("malformed", malformed), ("renamed", renamed)]:
            with self.subTest(case=case), self.store(answer, self.ready) as (urlopen, sleep):
                with self.assertRaises(ValueError):
                    snap.check_store("stable", VERSION, self.directory, attempts=3)
                self.assertEqual(urlopen.call_count, 1)
                sleep.assert_not_called()

    def test_readback_gives_up_with_the_last_reason(self):
        not_yet = self.changed(lambda entry: entry.update(version="1.2.2"))
        with self.store(not_yet, not_yet) as (urlopen, sleep):
            with self.assertRaisesRegex(ValueError, "not yet the candidate"):
                snap.check_store("stable", VERSION, self.directory, attempts=2)
        self.assertEqual(urlopen.call_count, 2)
        self.assertEqual(sleep.call_count, 1)

    def test_main_reads_the_store_once_for_a_check_and_retries_a_readback(self):
        argv = ["--directory", str(self.directory), "--version", VERSION, "--commit", COMMIT,
                "--arch", "amd64", "--arch", "arm64", "--channel", "stable"]
        not_yet = self.changed(lambda entry: entry.update(version="1.2.2"))
        with patch.object(snap, "inventory"), contextlib.redirect_stdout(io.StringIO()):
            with self.store(not_yet, self.ready) as (urlopen, _sleep):
                snap.main(["store-readback", *argv])
            self.assertEqual(urlopen.call_count, 2)
            newer = self.changed(lambda entry: entry.update(version="9.0.0"))
            with self.store(newer, self.ready) as (urlopen, sleep):
                with self.assertRaisesRegex(ValueError, "downgrade"):
                    snap.main(["store-check", *argv])
            self.assertEqual(urlopen.call_count, 1)
            sleep.assert_not_called()


if __name__ == "__main__":
    unittest.main()
