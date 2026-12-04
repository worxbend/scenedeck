"""Package and tag identity checks of verify-source.py."""
import contextlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from fixtures import COMMIT, VERSION, load

source = load("verify-source")


class SourceVerification(unittest.TestCase):
    def test_source_rejects_malformed_mismatched_or_moved_identity(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.chdir(tmp):
            Path("Cargo.toml").write_text(f'[package]\nname="scenedeck"\nversion="{VERSION}"\n')
            Path("data").mkdir()
            Path("data/io.scenedeck.app.metainfo.xml").write_text(f'<component><releases><release version="{VERSION}"/></releases></component>')
            with patch.object(source, "git", return_value=COMMIT):
                self.assertEqual(source.verify(COMMIT, "v" + VERSION), (VERSION, COMMIT))
                with self.assertRaises(ValueError): source.verify("short")
                with self.assertRaises(ValueError): source.verify("b" * 40)
                with self.assertRaises(ValueError): source.verify(COMMIT, "v1.2.3;echo injection")
            with patch.object(source, "git", side_effect=[COMMIT, f'{"b" * 40}\trefs/tags/v{VERSION}']):
                with self.assertRaises(ValueError): source.verify(COMMIT, "v" + VERSION, True)
            with patch.object(source, "git", side_effect=[COMMIT, f'{"b" * 40}\trefs/tags/v{VERSION}\n{COMMIT}\trefs/tags/v{VERSION}^{{}}']):
                self.assertEqual(source.verify(COMMIT, "v" + VERSION, True), (VERSION, COMMIT))


if __name__ == "__main__":
    unittest.main()
