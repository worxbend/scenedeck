#!/usr/bin/env python3
"""Fail when a tracked Markdown doc names a src/, docs/ or tools/ path in inline code that the tree lacks."""
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INLINE_CODE = re.compile(r"`([^`\n]+)`")
# A path nested under another directory, such as site/tools/, is not a tree path.
TREE_PATH = re.compile(r"(?<![\w./-])(?:src|docs|tools)/[^\s`]*")
GLOB_CHARACTERS = frozenset("*?[")
# Paths an accepted decision names before the code exists. A listed path that
# appears fails the check, so the list only shrinks.
PLANNED = frozenset({
    "src/state/",  # where AppState moves (docs/adr/0001-bounded-contexts.md)
})


@dataclass(frozen=True)
class Problem:
    doc: Path
    line: int
    path: str
    reason: str

    def __str__(self):
        return f"{self.doc}:{self.line}: {self.path} {self.reason}"


def inline_tree_paths(text):
    """Yield (line number, path) for each tree path in inline code; fenced blocks are examples, not claims."""
    fenced = False
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
        elif not fenced:
            for code in INLINE_CODE.findall(line):
                for path in TREE_PATH.findall(code):
                    yield number, path


def resolves(path, bases):
    if GLOB_CHARACTERS & set(path):
        return any(next(base.glob(path), None) is not None for base in bases)
    return any((base / path).exists() for base in bases)


def reason_against(path, bases, planned):
    """Why the doc's path is wrong, or None when it is right or a placeholder such as tools/<script>.py."""
    if "<" in path:
        return None
    present = resolves(path, bases)
    if path in planned:
        return "exists now; remove it from PLANNED" if present else None
    return None if present else "does not exist"


def dangling_paths(root, docs, planned=PLANNED):
    """Paths resolve from the repository root or, as site/README.md writes them, from the doc's own directory."""
    for doc in docs:
        bases = (root, (root / doc).parent)
        for line, path in inline_tree_paths((root / doc).read_text(encoding="utf-8")):
            reason = reason_against(path, bases, planned)
            if reason is not None:
                yield Problem(doc, line, path, reason)


def tracked_docs(root):
    listed = subprocess.check_output(["git", "ls-files", "-z", "*.md"], cwd=root, text=True)
    return [Path(name) for name in listed.split("\0") if name]


def main():
    problems = list(dangling_paths(ROOT, tracked_docs(ROOT)))
    for problem in problems:
        print(problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
