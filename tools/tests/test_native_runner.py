"""The native test runner, driven against a faked cargo build and test binary."""
import contextlib
import io
import json
import subprocess
import tempfile
import threading
import unittest
from pathlib import Path
from unittest.mock import patch

from fixtures import load

native = load("test-native")

NATIVE_BINARY = "/fixture/target/debug/deps/scenedeck-0123"


def cargo_artifacts(*executables):
    """Cargo's JSON build messages naming each library test executable."""
    messages = [{"reason": "build-script-executed"}]
    messages += [{"reason": "compiler-artifact", "manifest_path": "/fixture/Cargo.toml", "executable": executable,
                  "profile": {"test": True}, "target": {"kind": ["lib"]}} for executable in executables]
    messages.append({"reason": "build-finished", "success": True})
    return "".join(json.dumps(message) + "\n" for message in messages)


@contextlib.contextmanager
def native_fixture(listing, failing=None, inspect=None):
    """Fake the native runner's one cargo build, the binary's listing and every wrapped test."""
    outputs, runs = [], []

    def check_output(command, **_kwargs):
        outputs.append(command)
        return cargo_artifacts(NATIVE_BINARY) if command[0] == "cargo" else listing

    def run(command, **kwargs):
        test = command[command.index(NATIVE_BINARY) + 1]
        if inspect:
            inspect(command, kwargs)
        runs.append((test, command, kwargs))
        kwargs["stdout"].write(f"output of {test}\n".encode())
        return subprocess.CompletedProcess(command, (failing or {}).get(test, 0))

    with patch.object(native.shutil, "which", return_value="/fixture"), patch.object(
        native.subprocess, "check_output", side_effect=check_output
    ), patch.object(native.subprocess, "run", side_effect=run), contextlib.redirect_stdout(io.StringIO()) as out:
        yield outputs, runs, out


class NativeRunner(unittest.TestCase):
    def test_missing_native_prerequisite_fails_before_any_cargo_process(self):
        with patch.object(native.shutil, "which", return_value=None), patch.object(native.subprocess, "check_output") as cargo:
            with self.assertRaisesRegex(SystemExit, "Missing native test prerequisites"):
                native.main()
            cargo.assert_not_called()

    def test_inventory_is_dynamic_and_rejects_unclassified_or_missing_locale(self):
        listing = native.LOCALE + ": test\n" + "\n".join(f"ui::tests::native_display_{i}: test" for i in range(9))
        self.assertEqual(len(native.native_tests(listing)), 9)
        for invalid in ("", listing + "\nother::ignored: test", listing + "\n" + native.LOCALE + ": test"):
            with self.assertRaises(ValueError): native.native_tests(invalid)

    def test_native_app_lifecycle_tests_are_classified_without_accepting_other_app_tests(self):
        listing = native.LOCALE + ": test\napp::tests::native_close_waits_for_saves: test\n"
        self.assertEqual(native.native_tests(listing), ["app::tests::native_close_waits_for_saves"])
        with self.assertRaises(ValueError):
            native.native_tests(listing + "app::tests::ignored_non_native: test\n")

    def test_native_prefix_classifies_any_module(self):
        pure = native.LOCALE + ": test\ndomain::tests::native_pure: test\n"
        self.assertEqual(native.native_tests(pure), ["domain::tests::native_pure"])
        with self.assertRaises(ValueError):
            native.native_tests(pure + "ui::tests::ignored_without_prefix: test\n")

    def test_measure_prefix_classifies_manual_timing_harnesses_outside_the_native_run(self):
        listing = native.LOCALE + ": test\nui::tests::native_only: test\nstate::tests::measure_collect: test\n"
        self.assertEqual(native.native_tests(listing), ["ui::tests::native_only"])
        with self.assertRaises(ValueError):
            native.native_tests(listing + "state::tests::timing_without_prefix: test\n")

    def test_imported_main_ignores_process_argv(self):
        listing = native.LOCALE + ": test\nui::tests::native_only: test\n"
        with native_fixture(listing) as (_, runs, _out), patch.object(
            native.sys, "argv", ["python", "--filter", "missing-from-argv"]
        ):
            native.main()
        self.assertEqual([test for test, _, _ in runs], ["ui::tests::native_only"])

    def test_filter_runs_matching_tests_and_rejects_an_empty_match(self):
        listing = (
            native.LOCALE + ": test\n"
            "ui::pages::mixer::layout_tests::native_one: test\n"
            "ui::pages::live::tests::native_two: test\n"
        )
        with native_fixture(listing) as (_, runs, out):
            native.main(["--filter", "mixer"])
            self.assertEqual([test for test, _, _ in runs], ["ui::pages::mixer::layout_tests::native_one"])
            self.assertIn("1 passed, 0 failed, 1 skipped by filter", out.getvalue())
            runs.clear()
            native.main(["--filter", "mixer|live"])
            self.assertEqual(
                [test for test, _, _ in runs],
                [
                    "ui::pages::live::tests::native_two",
                    "ui::pages::mixer::layout_tests::native_one",
                ],
            )
            recorded = len(runs)
            with self.assertRaisesRegex(SystemExit, "no native test matches"):
                native.main(["--filter", "missing"])
            with self.assertRaisesRegex(SystemExit, "empty native test filter"):
                native.main(["--filter", "|"])
            self.assertEqual(len(runs), recorded)

    def test_builds_the_library_tests_once_and_runs_the_binary_directly(self):
        listing = native.LOCALE + ": test\nui::tests::native_first: test\nui::tests::native_second: test\n"
        with native_fixture(listing) as (outputs, runs, out):
            native.main()
        every_command = outputs + [command for _, command, _ in runs]
        builds = [command for command in every_command if "cargo" in command]
        self.assertEqual(len(builds), 1)
        self.assertIn("--no-run", builds[0])
        self.assertEqual(outputs[1][0], NATIVE_BINARY)
        self.assertEqual([test for test, _, _ in runs], ["ui::tests::native_first", "ui::tests::native_second"])
        for test, command, kwargs in runs:
            self.assertEqual(command[command.index(NATIVE_BINARY):],
                             [NATIVE_BINARY, test, "--exact", "--ignored", "--test-threads=1", "--nocapture"])
            self.assertEqual(kwargs["cwd"], "/fixture")
        self.assertIn("2 passed, 0 failed, 0 skipped by filter; 1 cargo build", out.getvalue())

    def test_a_failing_test_does_not_stop_the_run_and_the_summary_names_it(self):
        listing = (native.LOCALE + ": test\nui::tests::native_a: test\n"
                   "ui::tests::native_b: test\nui::tests::native_c: test\n")
        with native_fixture(listing, failing={"ui::tests::native_b": 101}) as (_, runs, out):
            with self.assertRaises(SystemExit) as stop:
                native.main()
        self.assertEqual(stop.exception.code, 1)
        self.assertEqual([test for test, _, _ in runs], ["ui::tests::native_a", "ui::tests::native_b", "ui::tests::native_c"])
        log = out.getvalue()
        self.assertIn("output of ui::tests::native_b", log)
        self.assertIn("ui::tests::native_b ... FAILED (exit 101)", log)
        self.assertIn("2 passed, 1 failed, 0 skipped by filter", log)
        self.assertIn("FAILED ui::tests::native_b", log.split("1 cargo build", 1)[1])

    def test_jobs_run_tests_in_parallel_each_on_its_own_display(self):
        listing = native.LOCALE + ": test\nui::tests::native_first: test\nui::tests::native_second: test\n"
        both_running = threading.Barrier(2, timeout=10)
        displays = []

        def inspect(command, _kwargs):
            both_running.wait()
            displays.append(next(arg for arg in command if arg.startswith("--server-num=")))

        with native_fixture(listing, inspect=inspect) as (_, runs, _out):
            native.main(["--jobs", "2"])
        self.assertEqual(len(runs), 2)
        self.assertEqual(len(set(displays)), 2)
        for invalid in ("0", "-1", "two"):
            with native_fixture(listing) as (outputs, _, _out), contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit):
                    native.main(["--jobs", invalid])
            self.assertEqual(outputs, [])

    def test_build_takes_exactly_one_library_test_executable(self):
        bin_test = json.dumps({"reason": "compiler-artifact", "manifest_path": "/fixture/Cargo.toml",
                               "executable": "/fixture/bin-tests", "profile": {"test": True},
                               "target": {"kind": ["bin"]}})
        self.assertEqual(native.library_tests(bin_test + "\n" + cargo_artifacts(NATIVE_BINARY)),
                         native.BuiltTests(NATIVE_BINARY, "/fixture"))
        for messages in (cargo_artifacts(), cargo_artifacts(NATIVE_BINARY, NATIVE_BINARY + "-other"), bin_test):
            with self.assertRaisesRegex(ValueError, "exactly one library test executable"):
                native.library_tests(messages)

    def test_failed_build_stops_before_any_test_runs(self):
        failure = subprocess.CalledProcessError(101, ["cargo"])
        with patch.object(native.shutil, "which", return_value="/fixture"), patch.object(
            native.subprocess, "check_output", side_effect=failure
        ), patch.object(native.subprocess, "run") as run, contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaisesRegex(SystemExit, "cargo could not build the library tests"):
                native.main()
        run.assert_not_called()

    def test_fresh_display_session_and_xdg_for_each_test(self):
        listing = native.LOCALE + ": test\nui::tests::native_first: test\nui::tests::native_second: test\n"
        runtime_dirs = []

        def inspect(command, kwargs):
            self.assertNotIn("cargo", command)
            self.assertIn("xvfb-run", command)
            self.assertIn("dbus-run-session", command)
            bus_config = Path(command[command.index("--config-file") + 1]).read_text()
            self.assertNotIn("servicedir", bus_config)
            self.assertIn("unix:abstract=scenedeck-native-", bus_config)
            self.assertEqual(kwargs["env"]["GIO_USE_VFS"], "local")
            self.assertEqual(kwargs["env"]["MESA_SHADER_CACHE_DISABLE"], "1")
            self.assertTrue(Path(kwargs["env"]["XDG_RUNTIME_DIR"]).is_dir())
            runtime_dirs.append(kwargs["env"]["XDG_RUNTIME_DIR"])
            # The previous test's X server may still hold its display number.
            displays.append(next(arg for arg in command if arg.startswith("--server-num=")))

        displays = []
        with native_fixture(listing, inspect=inspect):
            native.main()
        self.assertEqual(len(set(runtime_dirs)), 2)
        self.assertEqual(len(set(displays)), 2)
        self.assertTrue(all(not Path(path).exists() for path in runtime_dirs))

    def test_fresh_displays_skip_numbers_with_a_lock_socket_or_leftover_temporary_lock(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # An Xvfb killed while it took its lock leaves `.tX<n>-lock`; a
            # new server on that number waits on it and never listens.
            (root / f".tX{native.FIRST_DISPLAY}-lock").touch()
            (root / f".X{native.FIRST_DISPLAY + 1}-lock").touch()
            (root / ".X11-unix").mkdir()
            (root / ".X11-unix" / f"X{native.FIRST_DISPLAY + 2}").touch()
            displays = native.FreshDisplays(root)
            self.assertEqual(displays.take(), native.FIRST_DISPLAY + 3)
            self.assertEqual(displays.take(), native.FIRST_DISPLAY + 4)


if __name__ == "__main__":
    unittest.main()
