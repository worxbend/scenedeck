"""Dangling tree paths in the Markdown docs, as check-docs.py reports them."""
import tempfile
import unittest
from pathlib import Path

from fixtures import load

check_docs = load("check-docs")


class DanglingPaths(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.touch("src/controller/runtime.rs")
        self.touch("tools/test-native.py")

    def touch(self, relative):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("")

    def doc(self, text, relative="docs/guide.md"):
        self.touch(relative)
        (self.root / relative).write_text(text)
        return Path(relative)

    def dangling(self, *docs, planned=frozenset()):
        return [str(problem) for problem in check_docs.dangling_paths(self.root, docs, planned)]

    def test_existing_file_and_directory_paths_pass(self):
        doc = self.doc("See `src/controller/runtime.rs` and `src/controller/` and `docs/`.\n")
        self.assertEqual(self.dangling(doc), [])

    def test_renamed_file_fails_until_the_doc_follows(self):
        doc = self.doc("Intro.\n\nThe runtime lives in `src/controller/runtime.rs`.\n")
        (self.root / "src/controller/runtime.rs").rename(self.root / "src/controller/tokio_runtime.rs")
        self.assertEqual(self.dangling(doc), ["docs/guide.md:3: src/controller/runtime.rs does not exist"])

    def test_missing_docs_and_tools_paths_fail(self):
        doc = self.doc("Read `docs/missing.md`, then run `tools/gone.py`.\n")
        self.assertEqual(self.dangling(doc), [
            "docs/guide.md:1: docs/missing.md does not exist",
            "docs/guide.md:1: tools/gone.py does not exist",
        ])

    def test_path_inside_a_longer_inline_command_is_checked(self):
        doc = self.doc("Run `python3 tools/test-native.py --filter mixer` or `python3 tools/old-runner.py`.\n")
        self.assertEqual(self.dangling(doc), ["docs/guide.md:1: tools/old-runner.py does not exist"])

    def test_path_nested_under_another_directory_is_not_read_as_a_tree_path(self):
        doc = self.doc("The site copy is `site/tools/missing.json`.\n")
        self.assertEqual(self.dangling(doc), [])

    def test_unquoted_prose_and_fenced_blocks_are_not_checked(self):
        doc = self.doc("Prose names src/gone.rs.\n\n```text\n`src/also-gone.rs`\n```\n")
        self.assertEqual(self.dangling(doc), [])

    def test_line_after_a_fenced_block_is_checked_again(self):
        doc = self.doc("```sh\ncargo test\n```\n`src/gone.rs`\n")
        self.assertEqual(self.dangling(doc), ["docs/guide.md:4: src/gone.rs does not exist"])

    def test_placeholder_path_is_skipped(self):
        doc = self.doc("Run them as `python3 tools/<script>.py`.\n")
        self.assertEqual(self.dangling(doc), [])

    def test_glob_passes_only_when_it_matches_a_path(self):
        doc = self.doc("Changes to `docs/**` skip CI; `src/**/*.ftl` holds nothing.\n")
        self.assertEqual(self.dangling(doc), ["docs/guide.md:1: src/**/*.ftl does not exist"])

    def test_path_relative_to_the_doc_directory_resolves(self):
        self.touch("site/tools/stamp-release.sh")
        doc = self.doc("Stamp with `tools/stamp-release.sh`.\n", relative="site/README.md")
        self.assertEqual(self.dangling(doc), [])

    def test_planned_path_may_be_missing(self):
        doc = self.doc("`AppState` moves to `src/state/`.\n")
        self.assertEqual(self.dangling(doc, planned={"src/state/"}), [])

    def test_planned_path_that_exists_fails_so_the_list_shrinks(self):
        self.touch("src/state/mod.rs")
        doc = self.doc("`AppState` lives in `src/state/`.\n")
        self.assertEqual(self.dangling(doc, planned={"src/state/"}),
                         ["docs/guide.md:1: src/state/ exists now; remove it from PLANNED"])


if __name__ == "__main__":
    unittest.main()
