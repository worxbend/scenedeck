"""Static workflow contracts; these checks never build, upload or publish anything."""
import os
import re
import subprocess
import tempfile
import tomllib
import unittest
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


class WorkflowContracts(unittest.TestCase):
    def test_pins_timeouts_credentials_permissions_and_shell_syntax(self):
        for path in (ROOT / ".github/workflows").glob("*.yml"):
            parsed = workflow(path.name)
            self.assertEqual(parsed["permissions"], {"contents": "read"}, path.name)
            for name, job in parsed["jobs"].items():
                if "uses" in job:
                    self.assertNotIn("secrets", job, f"{path.name}:{name}")
                    continue
                self.assertIn("timeout-minutes", job, f"{path.name}:{name}")
                for step in job["steps"]:
                    if step.get("uses", "").startswith("./"):
                        self.assertTrue((ROOT / step["uses"] / "action.yml").is_file(), step["uses"])
                    elif "uses" in step:
                        self.assertRegex(step["uses"], PINNED_USES)
                        if step["uses"].startswith("actions/checkout@"):
                            self.assertEqual(step["with"]["persist-credentials"], "false")
                    if "run" in step:
                        self.assertNotIn("${{", step["run"], f"shell interpolation in {path.name}:{name}")
                        subprocess.run(["bash", "-n"], input=step["run"], text=True, check=True)

    def test_every_commit_pin_names_the_release_it_reviewed(self):
        # Dependabot reads the trailing `# vX` comment to propose the next release.
        for path in actions_files():
            for number, line in enumerate(path.read_text().splitlines(), 1):
                pinned = re.search(r"uses: \S+@[0-9a-f]{40}(.*)$", line)
                if pinned:
                    self.assertRegex(pinned.group(1), r"^ # v\d+(\.\d+)*$", f"{path.name}:{number}")

    def test_every_run_step_uses_strict_bash(self):
        # The implicit `bash -e {0}` has no pipefail or nounset, so pipelines fail open.
        for path in (ROOT / ".github/workflows").glob("*.yml"):
            parsed = workflow(path.name)
            self.assertEqual(parsed["defaults"], {"run": {"shell": STRICT_BASH}}, path.name)
            for name, job in parsed["jobs"].items():
                self.assertNotIn("defaults", job, f"{path.name}:{name}")
                for step in job.get("steps", []):
                    self.assertNotIn("shell", step, f"{path.name}:{name}")

    def test_pull_requests_and_main_pushes_run_the_rust_matrix_once(self):
        ci = workflow("ci.yml")
        for event in ["pull_request", "push"]:
            self.assertEqual(ci["on"][event]["paths-ignore"], DOCS_ONLY, event)
        self.assertEqual(ci["on"]["push"]["branches"], ["main"])
        release = workflow("release.yml")
        self.assertNotIn("pull_request", release["on"])
        self.assertNotIn("branches", release["on"]["push"])
        self.assertNotIn("if", release["jobs"]["validate"])
        snap = workflow("snap.yml")
        self.assertEqual(snap["on"]["pull_request"]["paths-ignore"], DOCS_ONLY)
        self.assertEqual(snap["on"]["push"]["branches"], ["main"])
        # ci.yml already validates branch events; Snap reruns it only for a tag it may publish.
        self.assertEqual(snap["jobs"]["validate"]["if"], "needs.prepare.outputs.tag != ''")
        build = snap["jobs"]["build"]["if"]
        for clause in ["!cancelled()", "needs.prepare.result == 'success'", "needs.validate.result == 'success'",
                       "needs.validate.result == 'skipped' && needs.prepare.outputs.tag == ''"]:
            self.assertIn(clause, build)
        self.assertIn("needs.prepare.outputs.tag != ''", snap["jobs"]["publish"]["if"])

    def test_release_and_snap_require_all_reusable_quality_gates(self):
        ci = workflow("ci.yml")
        self.assertEqual(ci["on"]["workflow_call"]["inputs"]["commit"]["required"], "true")
        commands = "\n".join(step.get("run", "") for job in ci["jobs"].values() for step in job["steps"])
        for command in ["cargo fmt --all -- --check", "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
                        "cargo clippy --workspace --all-targets --locked -- -D warnings",
                        "cargo test --workspace --all-features --locked\n", "cargo audit",
                        "cargo deny --locked --all-features check --deny unmatched-skip advisories bans licenses sources", "python3 tools/test-native.py"]:
            self.assertIn(command, commands)
        self.assertIn("infra::i18n::tests::every_shipped_locale_parses_and_loads -- --exact --ignored --test-threads=1", commands)
        self.assertNotIn("RUSTSEC-2026-0173", commands)
        self.assertIn("schedule", ci["on"])
        for filename, build, publish in [("release.yml", "build-linux", "publish-release"), ("snap.yml", "build", "publish")]:
            jobs = workflow(filename)["jobs"]
            self.assertEqual(jobs["validate"]["uses"], "./.github/workflows/ci.yml")
            self.assertEqual(jobs["validate"]["with"]["commit"], "${{ needs.prepare.outputs.commit }}")
            for job in [build, publish]:
                self.assertIn("validate", jobs[job]["needs"])
                self.assertIn("prepare", jobs[job]["needs"])
            self.assertIn(build, jobs[publish]["needs"])
            self.assertEqual({row["runner"] for row in jobs[build]["strategy"]["matrix"]["include"]}, {"ubuntu-24.04", "ubuntu-24.04-arm"})
            self.assertNotIn("permissions", jobs[build])
            self.assertNotIn("secrets.", str(jobs[build]))
        self.assertIn("github.event_name == 'push'", workflow("release.yml")["jobs"]["publish-release"]["if"])
        self.assertIn("github.event_name != 'pull_request'", workflow("snap.yml")["jobs"]["publish"]["if"])

    def test_rust_job_denies_rustdoc_warnings_and_tests_both_feature_sets(self):
        steps = workflow("ci.yml")["jobs"]["rust"]["steps"]
        runs = [step.get("run", "") for step in steps]
        doc = steps[runs.index("cargo doc --workspace --no-deps --all-features --locked --document-private-items")]
        self.assertEqual(doc["env"], {"RUSTDOCFLAGS": "-D warnings"})
        # Releases build the default features; perf-trace code exists only with --all-features.
        for command in ["cargo test --workspace --all-features --locked", "cargo test --workspace --locked"]:
            self.assertEqual(runs.count(command), 1, command)
        for step in steps:
            self.assertNotIn("continue-on-error", step)

    def test_release_tooling_fixtures_run_once_and_require_native_flatpak(self):
        # Tests that build and inspect real Flatpak bundles must fail, not skip, when the tools are missing.
        ci = workflow("ci.yml")
        unittest_command = "/usr/bin/python3 -m unittest discover -s tools/tests -p 'test_*.py' -v"
        runs = [(name, step) for name, job in ci["jobs"].items() for step in job["steps"] if step.get("run") == unittest_command]
        self.assertEqual([name for name, _ in runs], ["tools"])
        tools = ci["jobs"]["tools"]
        self.assertNotIn("strategy", tools)
        self.assertNotIn("if", tools)
        commands = "\n".join(step.get("run", "") for step in tools["steps"])
        for package in ["python3-yaml", "flatpak", "ostree", "squashfs-tools"]:
            self.assertRegex(commands, r"apt-get install -y .*\b%s\b" % re.escape(package))
        step = runs[0][1]
        self.assertEqual(step["env"], {"SCENEDECK_REQUIRE_NATIVE_FLATPAK": "1"})
        self.assertNotIn("continue-on-error", step)

    def test_dependency_scanners_cannot_be_skipped(self):
        ci = workflow("ci.yml")
        dependencies = ci["jobs"]["dependencies"]
        self.assertNotIn("if", dependencies)
        self.assertNotIn("continue-on-error", dependencies)
        runs = [step.get("run", "") for step in dependencies["steps"]]
        for scanner in ["cargo audit", "cargo deny --locked --all-features check --deny unmatched-skip advisories bans licenses sources"]:
            self.assertEqual(runs.count(scanner), 1, scanner)
            scanned = dependencies["steps"][runs.index(scanner)]
            self.assertNotIn("continue-on-error", scanned)
            self.assertNotIn("if", scanned)
        for filename in ["release.yml", "snap.yml"]:
            self.assertEqual(workflow(filename)["jobs"]["validate"]["uses"], "./.github/workflows/ci.yml")

    def test_dependency_scanners_are_built_once_per_version_and_toolchain(self):
        dependencies = workflow("ci.yml")["jobs"]["dependencies"]
        versions = dependencies["env"]
        # docs/developer-guide.md tells contributors to run this exact cargo-deny.
        self.assertEqual(versions["CARGO_DENY_VERSION"], "0.20.2")
        self.assertRegex(versions["CARGO_AUDIT_VERSION"], r"^\d+\.\d+\.\d+$")
        steps = dependencies["steps"]
        index_of = {name: i for i, step in enumerate(steps) for name in [step.get("id"), step.get("uses"), step.get("run")] if name}
        rust = steps[index_of[SETUP_RUST]]
        cache = next(step for step in steps if step.get("uses", "").startswith("actions/cache@"))
        self.assertEqual(cache["with"]["path"], "~/.cargo-tools")
        for part in ["${{ runner.os }}", "${{ runner.arch }}", "${{ steps.%s.outputs.channel }}" % rust["id"],
                     "${{ env.CARGO_AUDIT_VERSION }}", "${{ env.CARGO_DENY_VERSION }}"]:
            self.assertIn(part, cache["with"]["key"])
        self.assertNotIn("restore-keys", cache["with"])
        install = next(step for step in steps if "cargo install" in step.get("run", ""))
        self.assertEqual(install["if"], "steps.%s.outputs.cache-hit != 'true'" % cache["id"])
        for tool, version in [("cargo-audit", "CARGO_AUDIT_VERSION"), ("cargo-deny", "CARGO_DENY_VERSION")]:
            self.assertIn('cargo install %s --version "$%s" --locked --root "$HOME/.cargo-tools"' % (tool, version), install["run"])
        on_path = index_of['echo "$HOME/.cargo-tools/bin" >> "$GITHUB_PATH"']
        self.assertNotIn("if", steps[on_path])
        self.assertLess(index_of[SETUP_RUST], index_of[cache["id"]])
        self.assertLess(index_of[cache["id"]], steps.index(install))
        self.assertLess(steps.index(install), on_path)
        self.assertLess(on_path, index_of["cargo audit"])

    def test_workflow_linters_are_checksum_pinned_and_cannot_be_skipped(self):
        job = workflow("ci.yml")["jobs"]["workflow-lint"]
        for key in ["if", "continue-on-error", "permissions"]:
            self.assertNotIn(key, job)
        # The pinned release binaries are built for x86_64.
        self.assertEqual(job["runs-on"], "ubuntu-24.04")
        for tool in ["ACTIONLINT", "ZIZMOR"]:
            self.assertRegex(job["env"][tool + "_VERSION"], r"^\d+\.\d+\.\d+$")
            self.assertRegex(job["env"][tool + "_SHA256"], r"^[0-9a-f]{64}$")
        steps = job["steps"]
        runs = [step.get("run", "") for step in steps]
        install = runs.index(next(run for run in runs if "curl" in run))
        script = runs[install]
        for tool in ["ACTIONLINT", "ZIZMOR"]:
            self.assertIn('"$%s_SHA256"' % tool, script)
        self.assertIn("sudo apt-get install -y shellcheck", script)
        self.assertLess(script.index("sha256sum --check --strict"), script.index("tar -xzf"))
        lint = runs.index(next(run for run in runs if "actionlint -shellcheck" in run))
        audit = runs.index("zizmor .")
        self.assertLess(install, lint)
        self.assertLess(install, audit)
        self.assertIn('shellcheck_path="$(command -v shellcheck)"', runs[lint])
        self.assertEqual(steps[audit]["env"], {"GH_TOKEN": "${{ github.token }}"})
        for step in steps:
            self.assertNotIn("continue-on-error", step)
            self.assertNotIn("if", step)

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

    def test_zizmor_disables_only_the_audit_actionlint_contradicts(self):
        config = yaml.safe_load((ROOT / ".github/zizmor.yml").read_text())
        self.assertEqual(config, {"rules": {"self-repository": {"disable": True}}})

    def test_dependency_policy_ignores_no_advisory(self):
        # An accepted advisory needs a reviewed record with an owner and a
        # deadline; cargo-deny cannot enforce a deadline, so none is allowed here.
        advisories = tomllib.loads((ROOT / "deny.toml").read_text())["advisories"]
        self.assertNotIn("ignore", advisories)
        self.assertEqual(advisories["unused-ignored-advisory"], "deny")
        self.assertEqual(advisories["yanked"], "deny")

    def test_dependency_policy_gates_the_shipped_graph(self):
        policy = tomllib.loads((ROOT / "deny.toml").read_text())
        self.assertTrue(policy["graph"]["all-features"])
        # cargo audit reads the whole lockfile, so the crate-level advisory
        # kinds are gated here, on the crates the graph builds.
        for kind in ["unmaintained", "unsound"]:
            self.assertEqual(policy["advisories"][kind], "all", kind)
        self.assertEqual(policy["licenses"]["unused-allowed-license"], "deny")
        self.assertNotIn("LGPL-2.1-or-later", policy["licenses"]["allow"])
        bans = policy["bans"]
        self.assertEqual(bans["multiple-versions"], "deny")
        banned = {entry["crate"] for entry in bans["deny"]}
        tls = {"rustls", "tokio-rustls", "native-tls", "tokio-native-tls", "openssl", "openssl-sys"}
        self.assertLessEqual(tls, banned)
        for entry in bans["deny"] + bans["skip"]:
            self.assertTrue(entry.get("reason", "").strip(), entry["crate"])

    def test_site_validation_gates_ci_and_pages_before_upload(self):
        ci = workflow("ci.yml")
        self.assertIn("pull_request", ci["on"])
        self.assertIn("workflow_call", ci["on"])
        site = ci["jobs"]["site"]
        checkout = next(step for step in site["steps"] if step.get("uses", "").startswith("actions/checkout@"))
        self.assertEqual(checkout["with"]["ref"], "${{ inputs.commit || github.sha }}")
        pages = workflow("pages.yml")
        self.assertEqual(pages["jobs"]["deploy"]["needs"], "build")
        for name, job in [("ci:site", site), ("pages:build", pages["jobs"]["build"])]:
            self.assertNotIn("permissions", job, name)  # inherit read-only workflow token
            self.assertNotIn("secrets.", str(job), name)
            setup = next(step for step in job["steps"] if step.get("uses", "").startswith("actions/setup-node@"))
            self.assertEqual(setup["with"]["node-version"], "22")
            for command in ["npm ci --ignore-scripts", "npm test", "npm run check", "npm audit"]:
                step = next(step for step in job["steps"] if step.get("run") == command)
                self.assertEqual(step["working-directory"], "site/tools", name)
                self.assertNotIn("continue-on-error", step, name)
        steps = pages["jobs"]["build"]["steps"]
        runs = [step.get("run", "") for step in steps]
        stamp = runs.index("site/tools/stamp-release.sh")
        checked = runs.index('node site/tools/check.mjs --build "$(git rev-parse HEAD)"')
        strip = next(i for i, run in enumerate(runs) if run.startswith("rm -rf site/tools"))
        upload = next(i for i, step in enumerate(steps) if step.get("uses", "").startswith("actions/upload-pages-artifact@"))
        for command in ["npm ci --ignore-scripts", "npm test", "npm run check", "npm audit"]:
            self.assertLess(runs.index(command), stamp)
        self.assertLess(stamp, checked)
        self.assertLess(checked, strip)
        self.assertLess(strip, upload)
        self.assertNotIn("continue-on-error", steps[checked])
        # The stamp script authenticates its release lookup with this token; keep producer and consumer together.
        self.assertEqual(steps[stamp]["env"], {"GH_TOKEN": "${{ github.token }}"})
        self.assertIn("process.env.GH_TOKEN", (ROOT / "site/tools/stamp-release.mjs").read_text())

    def test_every_resource_build_installs_xmllint(self):
        # glib-compile-resources needs xmllint for xml-stripblanks; build.rs refuses to build without it.
        self.assertIn('preprocess="xml-stripblanks"', (ROOT / "resources/scenedeck.gresource.xml").read_text())
        for name, job in [("ci.yml", "rust"), ("release.yml", "build-linux")]:
            commands = "\n".join(step.get("run", "") for step in workflow(name)["jobs"][job]["steps"])
            self.assertIn("libxml2-utils", commands, f"{name}:{job}")
        recipe = yaml.safe_load((ROOT / "snap/snapcraft.yaml").read_text())
        self.assertIn("libxml2-utils", recipe["parts"]["scenedeck"]["build-packages"])

    def test_app_icon_has_one_source(self):
        # assets/ holds the icon that packaging installs and the GResource embeds; only the
        # site keeps a copy, because the Pages artifact ships nothing outside site/.
        icon = ROOT / "assets/io.scenedeck.app.svg"
        self.assertEqual((ROOT / "site/assets/icon.svg").read_bytes(), icon.read_bytes())
        self.assertIn(">io.scenedeck.app.svg</file>", (ROOT / "resources/scenedeck.gresource.xml").read_text())
        tracked = subprocess.run(["git", "ls-files", "*.svg"], cwd=ROOT, capture_output=True, text=True,
                                 check=True).stdout.split()
        copies = [path for path in tracked if (ROOT / path).read_bytes() == icon.read_bytes()]
        self.assertEqual(copies, ["assets/io.scenedeck.app.svg", "site/assets/icon.svg"])

    def test_dependabot_monitors_site_tools_and_composite_actions(self):
        config = yaml.safe_load((ROOT / ".github/dependabot.yml").read_text())
        actions = next(entry for entry in config["updates"] if entry["package-ecosystem"] == "github-actions")
        self.assertEqual(actions["directories"], ["/", "/.github/actions/*"])
        npm = [entry for entry in config["updates"] if entry["package-ecosystem"] == "npm"]
        self.assertEqual(len(npm), 1)
        self.assertEqual(npm[0]["directory"], "/site/tools")
        self.assertEqual(npm[0]["schedule"]["interval"], "weekly")

    def test_dependabot_bumps_the_gtk_rs_crates_together(self):
        # gtk4, libadwaita, glib and gio share glib types; a lone bump does not compile.
        config = yaml.safe_load((ROOT / ".github/dependabot.yml").read_text())
        cargo = next(entry for entry in config["updates"] if entry["package-ecosystem"] == "cargo")
        patterns = cargo["groups"]["gtk-rs"]["patterns"]
        manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())["dependencies"]
        # Dependabot matches crates.io names, so a renamed dependency counts by its `package`.
        packages = {spec.get("package", name) if isinstance(spec, dict) else name for name, spec in manifest.items()}
        for crate in ["gtk4", "libadwaita", "glib", "gio"]:
            self.assertIn(crate, packages)
            self.assertIn(crate, patterns)

    def test_dependabot_waits_a_week_before_proposing_a_release(self):
        # A compromised release is usually pulled within days; zizmor asks for seven.
        for entry in yaml.safe_load((ROOT / ".github/dependabot.yml").read_text())["updates"]:
            self.assertGreaterEqual(entry["cooldown"]["default-days"], 7, entry["package-ecosystem"])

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

    def test_setup_rust_installs_the_channel_rust_toolchain_toml_pins(self):
        action = local_action(SETUP_RUST)
        self.assertEqual(action["runs"]["using"], "composite")
        reader, installer = action["runs"]["steps"]
        self.assertEqual(reader["shell"], STRICT_BASH)
        self.assertNotIn("${{", reader["run"])
        self.assertRegex(installer["uses"], PINNED_USES)
        self.assertTrue(installer["uses"].startswith("dtolnay/rust-toolchain@"))
        channel_output = "${{ steps.%s.outputs.channel }}" % reader["id"]
        self.assertEqual(installer["with"], {"toolchain": channel_output, "components": "${{ inputs.components }}"})
        self.assertEqual(action["outputs"]["channel"]["value"], channel_output)

    def test_setup_rust_reads_the_checked_in_channel(self):
        toolchain_file = (ROOT / "rust-toolchain.toml").read_text()
        channel = tomllib.loads(toolchain_file)["toolchain"]["channel"]
        process, outputs = run_toolchain_reader(toolchain_file)
        self.assertEqual(process.returncode, 0, process.stderr)
        self.assertEqual(outputs, f"channel={channel}\n")

    def test_setup_rust_refuses_a_channel_that_is_not_a_release_number(self):
        for channel in ["stable", "1.99", "1.99.1\nchannel=nightly", "1.99.1-beta"]:
            toolchain_file = '[toolchain]\nchannel = "%s"\n' % channel.replace("\n", "\\n")
            process, outputs = run_toolchain_reader(toolchain_file)
            self.assertNotEqual(process.returncode, 0, channel)
            self.assertEqual(outputs, "", channel)

    def test_rust_jobs_take_the_toolchain_only_from_rust_toolchain_toml(self):
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        for path in (ROOT / ".github/workflows").glob("*.yml"):
            self.assertFalse(channel in path.read_text(), f"{path.name} repeats the toolchain pin")
            for name, job in workflow(path.name)["jobs"].items():
                steps = job.get("steps", [])
                uses = [step.get("uses", "") for step in steps]
                self.assertFalse(any(use.startswith("dtolnay/") for use in uses), f"{path.name}:{name}")
                cargo = [i for i, step in enumerate(steps) if re.search(r"\bcargo\s", step.get("run", ""))]
                if cargo:
                    self.assertIn(SETUP_RUST, uses, f"{path.name}:{name}")
                    self.assertLess(uses.index(SETUP_RUST), cargo[0], f"{path.name}:{name}")

    def test_rust_version_is_the_pinned_toolchain_release(self):
        # CI builds only with the pinned toolchain, so that is the oldest Rust proven to work.
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
        self.assertEqual(package["rust-version"], channel.rsplit(".", 1)[0])

    def test_flatpak_builds_with_the_pinned_rust_release(self):
        # The SDK's rust-stable extension moves with Flathub, so the manifest fetches the pinned release itself.
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        manifest = yaml.safe_load((ROOT / "packaging/flatpak/io.scenedeck.app.yml").read_text())
        self.assertNotIn("sdk-extensions", manifest)
        module = next(module for module in manifest["modules"] if module["name"] == "scenedeck")
        toolchains = {source["only-arches"][0]: source for source in module["sources"] if source["type"] == "archive"}
        self.assertEqual(set(toolchains), {"x86_64", "aarch64"})
        for arch, source in toolchains.items():
            self.assertEqual(source["only-arches"], [arch])
            self.assertEqual(source["url"], f"https://static.rust-lang.org/dist/rust-{channel}-{arch}-unknown-linux-gnu.tar.xz")
            self.assertRegex(source["sha256"], r"^[0-9a-f]{64}$")
            self.assertEqual(source["dest"], "rust-dist")
        install, build = module["build-commands"][:2]
        self.assertTrue(install.startswith("rust-dist/install.sh --prefix=/run/build/scenedeck/rust "), install)
        self.assertEqual(build, "cargo build --release --locked")
        self.assertEqual(manifest["build-options"]["append-path"], "/run/build/scenedeck/rust/bin")

    def test_flatpak_copies_the_source_tree_without_build_output(self):
        # A local target/ is gigabytes; vendor/ must stay, because the offline build reads it.
        manifest = yaml.safe_load((ROOT / "packaging/flatpak/io.scenedeck.app.yml").read_text())
        module = next(module for module in manifest["modules"] if module["name"] == "scenedeck")
        tree = next(source for source in module["sources"] if source["type"] == "dir")
        self.assertEqual(tree["path"], "../..")
        self.assertEqual(set(tree["skip"]), {"target", ".git", "site/tools/node_modules"})
        release = "\n".join(step.get("run", "") for step in workflow("release.yml")["jobs"]["build-linux"]["steps"])
        self.assertNotIn("rm -rf target", release)
        ignored = (ROOT / ".gitignore").read_text().splitlines()
        for path in ["/vendor/", "/.cargo/config.toml"]:
            self.assertIn(path, ignored)

    def test_snap_bootstrap_pin_consistency(self):
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        recipe = yaml.safe_load((ROOT / "snap/snapcraft.yaml").read_text())
        bootstrap = recipe["parts"]["rust-deps"]["override-pull"]
        self.assertIn("--default-toolchain " + channel, bootstrap)
        self.assertNotIn("sh.rustup.rs", bootstrap)
        self.assertNotIn("build-snaps", recipe["parts"]["rust-deps"])
        self.assertEqual(len(re.findall(r"checksum=[0-9a-f]{64}", bootstrap)), 2)
        self.assertLess(bootstrap.index("sha256sum --check --strict"), bootstrap.index("./rustup-init -y"))
        # snapcraft's rust plugin adds --locked itself; a second copy is an error.
        self.assertNotIn("--locked", recipe["parts"]["scenedeck"]["rust-cargo-parameters"])
        for part in recipe["parts"].values():
            for key, script in part.items():
                if key.startswith("override-"):
                    subprocess.run(["bash", "-n"], input=script, text=True, check=True)

    def test_snap_version_comes_from_the_cargo_package_table(self):
        part = yaml.safe_load((ROOT / "snap/snapcraft.yaml").read_text())["parts"]["scenedeck"]
        # The core24 build instance gets only declared packages; the version reader needs python3.
        self.assertIn("python3", part["build-packages"])
        # sed would take the first `version =` line; tomllib reads [package].version.
        manifests = {"workspace-first": ('[workspace.package]\nversion = "9.9.9"\n\n'
                                         '[package]\nname = "scenedeck"\nversion = "1.2.3"\n', "1.2.3"),
                     "no-version": ('[package]\nname = "scenedeck"\n', None)}
        for case, (manifest, expected) in manifests.items():
            with self.subTest(case=case), tempfile.TemporaryDirectory() as checkout:
                root = Path(checkout)
                (root / "Cargo.toml").write_text(manifest)
                calls = root / "craftctl-calls"
                craftctl = root / "bin/craftctl"
                craftctl.parent.mkdir()
                craftctl.write_text(f'#!/bin/sh\necho "$*" >> "{calls}"\n')
                craftctl.chmod(0o755)
                process = subprocess.run(["bash", "--noprofile", "--norc", "-euo", "pipefail", "-c", part["override-pull"]],
                                         cwd=root, env={**os.environ, "PATH": f"{craftctl.parent}:{os.environ['PATH']}"},
                                         capture_output=True, text=True)
                recorded = calls.read_text().splitlines()
                if expected:
                    self.assertEqual(process.returncode, 0, process.stderr)
                    self.assertEqual(recorded, ["default", f"set version={expected}"])
                else:
                    self.assertNotEqual(process.returncode, 0)
                    self.assertEqual(recorded, ["default"])


if __name__ == "__main__":
    unittest.main()
