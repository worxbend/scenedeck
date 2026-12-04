"""The checks every release verifier shares."""
import hashlib
import tempfile
import unittest
from pathlib import Path

from fixtures import COMMIT, elf
from scenedeck_release.common import check_commit, check_elf64, check_version, file_sha


class SharedReleaseChecks(unittest.TestCase):
    def test_version_accepts_only_numeric_stable_versions(self):
        self.assertEqual(check_version("1.20.3"), (1, 20, 3))
        for invalid in ("1.2", "1.2.3.4", "v1.2.3", "1.2.3-rc1", "1.2.3\n", "", "a.b.c"):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "numeric stable"):
                check_version(invalid)

    def test_commit_must_be_a_full_lowercase_sha(self):
        check_commit(COMMIT)
        for invalid in ("a" * 39, "a" * 41, "A" * 40, "g" * 40, ""):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "source commit"):
                check_commit(invalid)

    def test_elf64_rejects_short_foreign_and_wrong_architecture_headers(self):
        check_elf64(elf("amd64"), "amd64", "binary")
        check_elf64(elf("arm64"), "arm64", "binary")
        big_endian = bytearray(elf("amd64"))
        big_endian[5] = 2
        for header, reason in [(elf("amd64")[:63], "ELF64"), (b"\x00" * 64, "ELF64"),
                               (bytes(big_endian), "ELF64"), (elf("arm64"), "architecture mismatch")]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, "^binary .*" + reason):
                check_elf64(header, "amd64", "binary")

    def test_file_sha_streams_the_named_algorithm(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "payload"
            path.write_bytes(b"release bytes")
            self.assertEqual(file_sha(path), hashlib.sha256(b"release bytes").hexdigest())
            self.assertEqual(file_sha(path, "sha3_384"), hashlib.sha3_384(b"release bytes").hexdigest())


if __name__ == "__main__":
    unittest.main()
