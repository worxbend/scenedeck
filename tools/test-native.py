#!/usr/bin/env python3
"""Build the library tests once, then run every ignored native test from that
binary in its own process, X display, D-Bus session and XDG directories."""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from itertools import count, repeat
from pathlib import Path

LOCALE = "infra::i18n::tests::every_shipped_locale_parses_and_loads"
BUILD = ["cargo", "test", "--workspace", "--all-features", "--locked", "--lib", "--no-run",
         "--message-format=json-render-diagnostics"]
TIMEOUT = ["timeout", "--signal=TERM", "--kill-after=15s", "180s"]
FIRST_DISPLAY = 99
OUTPUT_LOCK = threading.Lock()


@dataclass(frozen=True)
class BuiltTests:
    executable: str
    # Cargo runs library tests from the package directory; direct runs keep it.
    package_dir: str


def fn_name(test_path):
    return test_path.rsplit("::", 1)[-1]


def native_tests(listing):
    names = re.findall(r"^([\w:]+): test$", listing, re.MULTILINE)
    if names.count(LOCALE) != 1 or len(names) != len(set(names)):
        raise ValueError("ignored inventory must contain exactly one locale test and no duplicates")
    native = sorted(name for name in names if fn_name(name).startswith("native_"))
    # `measure_` tests are manual timing harnesses; no gate runs them.
    manual = [name for name in names if fn_name(name).startswith("measure_")]
    if not native or any(name != LOCALE and name not in native + manual for name in names):
        raise ValueError("unclassified ignored tests: explicitly assign them a validation gate")
    return native


def select(tests, pattern):
    """Keep tests whose path contains a `|`-separated substring. Empty pattern keeps all."""
    if not pattern:
        return tests
    parts = [part for part in pattern.split("|") if part]
    if not parts:
        raise SystemExit("empty native test filter")
    chosen = [name for name in tests if any(part in name for part in parts)]
    if not chosen:
        raise SystemExit(f"no native test matches filter {pattern!r}")
    return chosen


def remove_isolated(path):
    """Mesa can rewrite its shader cache while the directory is being removed."""
    for attempt in range(5):
        try:
            shutil.rmtree(path)
            return
        except FileNotFoundError:
            return
        except OSError:
            if attempt == 4:
                raise
            time.sleep(0.05)


def worker_count(text):
    workers = int(text)
    if workers < 1:
        raise argparse.ArgumentTypeError("must be at least 1")
    return workers


def parse_args(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--filter",
        default="",
        help="substring of the test path; separate alternatives with |",
    )
    parser.add_argument(
        "--jobs",
        type=worker_count,
        default=1,
        help="tests to run at once, each on its own display (default 1)",
    )
    return parser.parse_args(argv)


def require_tools():
    missing = [tool for tool in ("cargo", "timeout", "xvfb-run", "dbus-run-session") if not shutil.which(tool)]
    if missing:
        raise SystemExit("Missing native test prerequisites: " + ", ".join(missing)
                         + ". Install xvfb, xauth and dbus-x11 (or provide private tools on PATH).")


def library_tests(messages):
    """Pick the library test executable out of Cargo's JSON build messages."""
    found = []
    for line in messages.splitlines():
        message = json.loads(line)
        if (message.get("reason") == "compiler-artifact" and message.get("executable")
                and message["profile"]["test"] and "lib" in message["target"]["kind"]):
            found.append(BuiltTests(message["executable"], str(Path(message["manifest_path"]).parent)))
    if len(found) != 1:
        raise ValueError(f"expected exactly one library test executable from cargo, found {len(found)}")
    return found[0]


def build_tests():
    print("Building the library tests: the run's only cargo build", flush=True)
    try:
        messages = subprocess.check_output(BUILD, text=True)
    except subprocess.CalledProcessError as error:
        raise SystemExit(f"cargo could not build the library tests (exit {error.returncode})") from error
    return library_tests(messages)


def discover(built):
    listing = subprocess.check_output([built.executable, "--ignored", "--list", "--format", "terse"],
                                      text=True, cwd=built.package_dir)
    return native_tests(listing)


def isolated_env(tmp):
    """Keep the real HOME for rustup; isolate all application and GTK persistence."""
    env = dict(os.environ, GDK_BACKEND="x11", GSK_RENDERER="gl",
               LIBGL_ALWAYS_SOFTWARE="1", GTK_A11Y="none", GIO_USE_VFS="local",
               MESA_SHADER_CACHE_DISABLE="1", SCENEDECK_NATIVE_RUNNER="1")
    env.pop("WAYLAND_DISPLAY", None)
    for key, directory in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                           ("XDG_CACHE_HOME", "cache"), ("XDG_STATE_HOME", "state"),
                           ("XDG_RUNTIME_DIR", "run")]:
        path = Path(tmp, directory)
        path.mkdir(mode=0o700)
        env[key] = str(path)
    return env


def session_bus_config(tmp, index):
    """No service directories: GTK fixtures must not autoactivate the user's
    portals, keyring or other desktop services."""
    path = Path(tmp, "session-bus.conf")
    path.write_text(
        '<busconfig><type>session</type>'
        f'<listen>unix:abstract=scenedeck-native-{os.getpid()}-{index}</listen>'
        '<auth>EXTERNAL</auth><policy context="default">'
        '<allow own="*"/><allow send_destination="*"/><allow receive_sender="*"/>'
        '</policy></busconfig>'
    )
    return path


def wrapped_command(built, test, bus_config, display):
    return [*TIMEOUT, "xvfb-run", f"--server-num={display}",
            "--server-args=-screen 0 1920x1080x24 -nolisten tcp",
            "dbus-run-session", "--config-file", str(bus_config), "--",
            built.executable, test, "--exact", "--ignored", "--test-threads=1", "--nocapture"]


class FreshDisplays:
    """Hand each test an X display number with no server lock, socket or
    leftover temporary lock, and never the same number twice: the previous
    test's server may still be shutting down on its number, and parallel tests
    need distinct ones. An Xvfb killed while it took its lock leaves
    `.tX<n>-lock` behind; a new server on that number waits on it and never
    listens, so GTK fails to start."""

    def __init__(self, root=Path("/tmp")):
        self._root = root
        self._candidates = count(FIRST_DISPLAY)
        self._lock = threading.Lock()

    def _taken(self, number):
        return any(path.exists() for path in (self._root / f".X{number}-lock",
                                              self._root / f".tX{number}-lock",
                                              self._root / ".X11-unix" / f"X{number}"))

    def take(self):
        with self._lock:
            for candidate in self._candidates:
                if not self._taken(candidate):
                    return candidate


def report(test, code, output):
    status = "ok" if code == 0 else f"FAILED (exit {code})"
    with OUTPUT_LOCK:
        print(f"Native test: {test}")
        sys.stdout.write(output)
        print(f"Native test: {test} ... {status}", flush=True)


def run_isolated(built, test, index, displays):
    """Run one test with fresh GTK state, display and session bus; return its exit code."""
    tmp = tempfile.mkdtemp(prefix="scenedeck-native-")
    try:
        command = wrapped_command(built, test, session_bus_config(tmp, index), displays.take())
        log = Path(tmp, "output.log")
        # A file, not a pipe: an X or bus server that outlives a timeout must
        # not keep the runner waiting for end of output.
        with log.open("wb") as output:
            code = subprocess.run(command, env=isolated_env(tmp), cwd=built.package_dir,
                                  stdout=output, stderr=subprocess.STDOUT).returncode
        report(test, code, log.read_text(errors="replace"))
        return code
    finally:
        remove_isolated(tmp)


def run_all(built, tests, jobs):
    """Run every test, even after a failure; return the failed test paths."""
    displays = FreshDisplays()
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        codes = list(pool.map(run_isolated, repeat(built), tests, range(len(tests)), repeat(displays)))
    return [test for test, code in zip(tests, codes) if code != 0]


def summarize(ran, failed, skipped):
    print(f"Native tests: {ran - len(failed)} passed, {len(failed)} failed, "
          f"{skipped} skipped by filter; 1 cargo build", flush=True)
    for test in failed:
        print(f"  FAILED {test}", flush=True)


def main(argv=None):
    # Imported callers (the unit tests) pass an explicit list. Reading sys.argv
    # there would parse the unittest runner's own flags.
    if argv is None:
        argv = sys.argv[1:] if __name__ == "__main__" else []
    args = parse_args(argv)
    require_tools()
    built = build_tests()
    discovered = discover(built)
    tests = select(discovered, args.filter)
    label = f" matching {args.filter!r}" if args.filter else ""
    print(f"Discovered {len(tests)} ignored native tests{label}", flush=True)
    failed = run_all(built, tests, args.jobs)
    summarize(len(tests), failed, len(discovered) - len(tests))
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
