"""Static toolchain, resource and packaging build contracts; nothing is built."""
import os
import re
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

import yaml

from actions_support import PINNED_USES, ROOT, SETUP_RUST, STRICT_BASH, local_action, run_toolchain_reader, workflow


class PackagingBuildContracts(unittest.TestCase):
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

    def test_snap_store_listing_comes_from_appstream(self):
        # The metainfo is the one product description; a hand-written snap copy drifts from it.
        recipe = yaml.safe_load((ROOT / "snap/snapcraft.yaml").read_text())
        self.assertNotIn("summary", recipe)
        self.assertNotIn("description", recipe)
        self.assertEqual(recipe["adopt-info"], "scenedeck")
        part = recipe["parts"]["scenedeck"]
        metainfo = "usr/share/metainfo/io.scenedeck.app.metainfo.xml"
        self.assertEqual(part["parse-info"], [metainfo])
        self.assertIn('"${CRAFT_PART_INSTALL}/%s"' % metainfo, part["override-build"])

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
