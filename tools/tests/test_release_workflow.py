"""Static release workflow and release script contracts; nothing is built or published."""
import os
import re
import subprocess
import tempfile
import tomllib
import unittest

import yaml

from actions_support import ROOT, job_commands, workflow


class ReleaseWorkflowContracts(unittest.TestCase):
    def test_release_runs_tracked_executable_scripts_that_shellcheck_lints(self):
        # actionlint lints only inline run: blocks, so the scripts the release calls get their own step.
        jobs = workflow("release.yml")["jobs"]
        steps = {name: [step.get("run", "") for step in jobs[name]["steps"]]
                 for name in ["prepare", "build-linux", "publish-release"]}
        called = {"prepare": ['packaging/release/resolve-identity.sh >> "$GITHUB_OUTPUT"'],
                  "build-linux": ["packaging/release/write-sbom.sh", "packaging/linux/build-tarball.sh",
                                  "packaging/appimage/build-appimage.sh", "packaging/flatpak/build-bundle.sh",
                                  "packaging/release/collect-assets.sh"],
                  "publish-release": ["packaging/release/check-transfers.sh", "packaging/release/publish-draft.sh"]}
        for job, commands in called.items():
            for command in commands:
                self.assertEqual(steps[job].count(command), 1, f"{job}:{command}")
        self.assertIn('packaging/linux/stage-tree.sh "dist/${package}"',
                      (ROOT / "packaging/linux/build-tarball.sh").read_text())
        scripts = sorted(command.split()[0] for command in sum(called.values(), ["packaging/linux/stage-tree.sh"]))
        modes = subprocess.run(["git", "ls-files", "-s", "--", *scripts], cwd=ROOT,
                               capture_output=True, text=True, check=True).stdout.splitlines()
        self.assertEqual([line.split()[0] for line in modes], ["100755"] * len(scripts))
        for script in scripts:
            text = (ROOT / script).read_text()
            self.assertEqual(text.splitlines()[:1], ["#!/usr/bin/env bash"], script)
            self.assertIn("\nset -euo pipefail\n", text, script)
            self.assertNotIn("${{", text, script)
        lint = workflow("ci.yml")["jobs"]["workflow-lint"]["steps"]
        self.assertIn("git ls-files -z -- '*.sh' | xargs -0 shellcheck", [step.get("run", "") for step in lint])

    def test_release_workflow_keeps_its_shell_in_scripts(self):
        # Shell in run: blocks escapes shellcheck's script step and cannot run outside Actions.
        self.assertLess(len((ROOT / ".github/workflows/release.yml").read_text().splitlines()), 200)

    def test_release_scripts_refuse_to_run_without_their_inputs(self):
        scripts = sorted(path.relative_to(ROOT).as_posix() for path in (ROOT / "packaging").glob("*/*.sh"))
        self.assertEqual(len(scripts), 9)
        for script in scripts:
            process = subprocess.run(["bash", str(ROOT / script), *(["root"] if "stage-tree" in script else [])],
                                     cwd=tempfile.gettempdir(), env={"PATH": os.environ["PATH"]},
                                     capture_output=True, text=True)
            self.assertNotEqual(process.returncode, 0, script)
            self.assertRegex(process.stderr, r"\b[A-Z_]+: [A-Z_]+ must ", script)

    def test_latest_promotion_is_serialized_across_tags_and_never_implicit(self):
        jobs = workflow("release.yml")["jobs"]
        commands = job_commands("release.yml", "publish-release")
        self.assertNotIn("--latest=true", commands)
        self.assertIn("--draft --prerelease=false --latest=false", commands)
        self.assertIn("--draft=false --latest=false", commands)
        promote = jobs["promote-latest"]
        self.assertEqual(promote["concurrency"], {"group": "release-latest", "cancel-in-progress": "false"})
        self.assertEqual(set(promote["needs"]), {"prepare", "validate", "publish-release"})
        self.assertIn("github.event_name == 'push'", promote["if"])
        self.assertEqual(promote["permissions"], {"contents": "write"})
        self.assertIn('python3 tools/promote-latest.py --repository "$GITHUB_REPOSITORY" --tag "$GITHUB_REF_NAME"',
                      "\n".join(step.get("run", "") for step in promote["steps"]))

    def test_release_notes_keep_breaking_changes_order_sections_and_skip_noise(self):
        config = tomllib.loads((ROOT / "cliff.toml").read_text())
        git, body = config["git"], config["changelog"]["body"]
        # A preprocessor that cuts the body also cuts the BREAKING CHANGE footer before parsing.
        self.assertNotIn("commit_preprocessors", git)
        self.assertTrue(git["protect_breaking_commits"])
        self.assertIn('filter(attribute="breaking", value=true)', body)
        self.assertIn("{% if commit.breaking %}**BREAKING:** {% endif %}", body)
        self.assertIn("{{ group | striptags | trim }}", body)

        def section(message, breaking=False):
            # protect_breaking_commits keeps a breaking commit that a skip rule matches, in that rule's group.
            parser = next(rule for rule in git["commit_parsers"] if re.search(rule["message"], message))
            return None if parser.get("skip") and not breaking else parser.get("group")

        order = {}
        for message, title in [("feat(ui): add a page", "Features"), ("Add a page", "Features"),
                               ("fix: stop a crash", "Fixes"), ("perf: skip a copy", "Performance"),
                               ("docs: explain", "Documentation"), ("refactor(obs): split", "Refactoring"),
                               ("test: cover", "Testing"), ("build(flatpak): pin", "Maintenance"),
                               ("Rename a thing", "Other Changes")]:
            group = section(message)
            self.assertRegex(group, r"^<!-- \d+ -->" + title + "$", message)
            order[title] = int(re.match(r"<!-- (\d+) -->", group).group(1))
        self.assertLess(order["Features"], order["Fixes"])
        self.assertLess(order["Fixes"], order["Documentation"])
        for message in ["ci(release): sign assets", "chore: tidy", "Merge origin/main into topic", "Release v1.2.3"]:
            self.assertIsNone(section(message), message)
        # Without a group, git-cliff would render a kept breaking ci!/chore! commit under its raw type.
        for message in ["ci(release)!: drop arm64", "chore!: drop a setting"]:
            self.assertEqual(section(message, breaking=True), "<!-- 6 -->Maintenance", message)

    def test_native_inspection_dependencies_are_available_for_release_readback(self):
        # verify-release.py opens Flatpak bundles and AppImage payloads in both jobs that run it.
        jobs = workflow("release.yml")["jobs"]
        for name in ["build-linux", "publish-release"]:
            commands = "\n".join(step.get("run", "") for step in jobs[name]["steps"])
            for package in ["flatpak", "ostree", "squashfs-tools"]:
                self.assertIn(package, commands, name)

    def test_a_failed_flatpak_build_fails_the_release(self):
        # The bundle is built with the pinned toolchain and verified like every other asset; none ships without it.
        steps = workflow("release.yml")["jobs"]["build-linux"]["steps"]
        for step in steps:
            self.assertNotIn("continue-on-error", step, step.get("name"))
            self.assertNotIn("steps.flatpak", str(step), step.get("name"))
        build = next(step for step in steps if step.get("run") == "packaging/flatpak/build-bundle.sh")
        self.assertNotIn("if", build)
        create = (ROOT / "packaging/release/collect-assets.sh").read_text()
        self.assertIn('mv "${base}" "${base}.tar.gz" "${base}.AppImage" "${base}.flatpak" "${base}.cdx.json" release-assets/',
                      create)
        self.assertIn('--arch "${ARTIFACT_ARCH}" --flatpak', create)

    def test_every_release_ships_a_pinned_sbom_and_signed_provenance(self):
        jobs = workflow("release.yml")["jobs"]
        build = [step.get("run", "") for step in jobs["build-linux"]["steps"]]
        sbom = build.index("packaging/release/write-sbom.sh")
        # The Flatpak build writes .cargo/config.toml, which would redirect the cargo-cyclonedx install.
        self.assertLess(build.index("cargo build --release --locked"), sbom)
        self.assertLess(sbom, build.index("packaging/flatpak/build-bundle.sh"))
        script = (ROOT / "packaging/release/write-sbom.sh").read_text()
        self.assertRegex(script, r"\nreadonly CARGO_CYCLONEDX_VERSION=\d+\.\d+\.\d+\n")
        self.assertIn('cargo install cargo-cyclonedx --version "${CARGO_CYCLONEDX_VERSION}" --locked', script)
        self.assertNotIn("--all-features", script)
        publish = jobs["publish-release"]
        self.assertEqual(publish["permissions"], {"contents": "write", "id-token": "write", "attestations": "write"})
        steps = publish["steps"]
        runs = [step.get("run", "") for step in steps]
        attest = next(i for i, step in enumerate(steps) if step.get("uses", "").startswith("actions/attest@"))
        self.assertEqual(steps[attest]["with"], {"subject-path": "release-artifacts/*"})
        for key in ["if", "continue-on-error"]:
            self.assertNotIn(key, steps[attest])
        self.assertLess(runs.index("packaging/release/check-transfers.sh"), attest)
        self.assertLess(attest, runs.index("packaging/release/publish-draft.sh"))
        self.assertIn("gh attestation verify FILE --repo ${GITHUB_REPOSITORY}",
                      (ROOT / "packaging/release/check-transfers.sh").read_text())

    def test_shipped_builds_leave_development_features_off(self):
        # Opt-in features such as perf-trace exist for local measurement only.
        release = "\n".join(step.get("run", "") for step in workflow("release.yml")["jobs"]["build-linux"]["steps"])
        flatpak = (ROOT / "packaging/flatpak/io.scenedeck.app.yml").read_text()
        for text in (release, flatpak):
            self.assertEqual(re.findall(r"cargo build .*", text), ["cargo build --release --locked"])
        recipe = yaml.safe_load((ROOT / "snap/snapcraft.yaml").read_text())
        self.assertNotIn("--all-features", recipe["parts"]["scenedeck"]["rust-cargo-parameters"])


if __name__ == "__main__":
    unittest.main()
