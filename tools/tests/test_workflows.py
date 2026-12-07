"""Static CI workflow contracts; these checks never build, upload or publish anything."""
import re
import subprocess
import tomllib
import unittest

import yaml

from actions_support import DOCS_ONLY, PINNED_USES, ROOT, SETUP_RUST, STRICT_BASH, actions_files, workflow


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

    def test_docs_check_runs_for_docs_only_changes_too(self):
        # ci.yml skips docs-only changes, so docs.yml covers exactly the paths ci.yml ignores.
        command = "/usr/bin/python3 tools/check-docs.py"
        ci_runs = [step.get("run") for step in workflow("ci.yml")["jobs"]["tools"]["steps"]]
        self.assertIn(command, ci_runs)
        docs = workflow("docs.yml")
        for event in ["pull_request", "push"]:
            self.assertEqual(docs["on"][event]["paths"], DOCS_ONLY, event)
        self.assertEqual(docs["on"]["push"]["branches"], ["main"])
        self.assertEqual([step.get("run") for step in docs["jobs"]["paths"]["steps"]][-1], command)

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
        tls = {"native-tls", "tokio-native-tls", "openssl", "openssl-sys"}
        self.assertLessEqual(tls, banned)
        self.assertTrue({"rustls", "tokio-rustls"}.isdisjoint(banned))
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

    def test_pages_artifact_strips_existing_build_sources_and_metafiles(self):
        runs = [step.get("run", "") for step in workflow("pages.yml")["jobs"]["build"]["steps"]]
        strip = next(run for run in runs if run.startswith("rm -rf site/tools"))
        paths = strip.split()[2:]
        # site/tools holds node_modules; the metafiles are 770 KB of esbuild inputs.
        for required in ["site/tools", "site/vendor/*.meta.json"]:
            self.assertIn(required, paths)
        # rm -rf ignores a missing path, so a stale entry would strip nothing silently.
        stripped = []
        for path in paths:
            matches = list(ROOT.glob(path))
            self.assertTrue(matches, f"strip names a missing path: {path}")
            stripped += matches
        # The deployed renderers must keep their licence notices.
        for notice in [ROOT / "site/vendor/licenses", ROOT / "site/vendor/three.min.js.LEGAL.txt"]:
            self.assertTrue(notice.exists(), notice)
            self.assertFalse(any(gone == notice or gone in notice.parents for gone in stripped), notice)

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


if __name__ == "__main__":
    unittest.main()
