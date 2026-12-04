"""Shared loaders for the workflow, action and packaging contract tests."""
import os
import re
import subprocess
import tempfile
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
STRICT_BASH = "bash --noprofile --norc -euo pipefail {0}"
DOCS_ONLY = ["docs/**", "README.md"]
SETUP_RUST = "./.github/actions/setup-rust"
PINNED_USES = re.compile(r"^[\w.-]+/[\w.-]+@[0-9a-f]{40}$")


def load_actions_yaml(path):
    # YAML 1.1's SafeLoader treats `on` as a bool; BaseLoader keeps Actions keys.
    return yaml.load(path.read_text(), Loader=yaml.BaseLoader)


def workflow(name):
    return load_actions_yaml(ROOT / ".github/workflows" / name)


def local_action(uses):
    return load_actions_yaml(ROOT / uses / "action.yml")


def job_commands(filename, job):
    """A job's run: blocks plus the text of every repository script they call."""
    runs = [step.get("run", "") for step in workflow(filename)["jobs"][job]["steps"]]
    scripts = [(ROOT / word).read_text() for run in runs for word in run.split()
               if word.endswith(".sh") and (ROOT / word).is_file()]
    return "\n".join(runs + scripts)


def actions_files():
    return sorted((ROOT / ".github/workflows").glob("*.yml")) + sorted((ROOT / ".github/actions").glob("*/action.yml"))


def run_toolchain_reader(toolchain_file):
    """Runs the setup-rust pin reader in a scratch checkout; returns (process, outputs)."""
    reader = local_action(SETUP_RUST)["runs"]["steps"][0]["run"]
    with tempfile.TemporaryDirectory() as checkout:
        Path(checkout, "rust-toolchain.toml").write_text(toolchain_file)
        outputs = Path(checkout, "github-output")
        outputs.touch()
        process = subprocess.run(["bash", "--noprofile", "--norc", "-euo", "pipefail", "-c", reader], cwd=checkout,
                                 env={**os.environ, "GITHUB_OUTPUT": str(outputs)}, capture_output=True, text=True)
        return process, outputs.read_text()

