//! Run one test in a fresh process: the test binary re-executed with a
//! filter that names only that test.
//!
//! A test needs its own process when it touches process-wide state: GTK binds
//! to one thread, and the locale loader, the background I/O lanes and the
//! umask are shared by every test thread. Libtest exits 0 with `0 passed`
//! when a filter matches nothing, so a child that only had to succeed passed
//! vacuously after a rename. The parent here demands exactly one pass.

use std::ffi::OsString;
use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Set in the child to the filter it runs, so the same test fn knows which
/// side it is on.
const CHILD_MARKER: &str = "SCENEDECK_ISOLATED_TEST";

/// Bounds a hung child, not the test's own work: parallel suites can spend
/// several seconds in durable fsync before the assertions run.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// An [`IsolatedTest`] for the test fn that calls it.
///
/// Call it directly in the test fn body, never inside a closure. Rust has no
/// fn-name macro, so the path comes from a local anchor fn: moving or renaming
/// the test cannot leave a stale libtest filter.
macro_rules! isolated_test {
    () => {{
        fn isolated_test_anchor() {}
        $crate::infra::test_support::isolated::IsolatedTest::new(
            $crate::infra::test_support::isolated::enclosing_fn_path(::std::any::type_name_of_val(
                &isolated_test_anchor,
            )),
        )
    }};
}

pub(crate) use isolated_test;

/// One test, run by itself in a child copy of the test binary.
#[derive(Clone)]
pub(crate) struct IsolatedTest {
    filter: String,
    env: Vec<(&'static str, OsString)>,
    timeout: Duration,
    umask: Option<u32>,
}

impl IsolatedTest {
    /// `test_path` is the test fn's full path, crate name first, as
    /// [`isolated_test!`] derives it.
    pub(crate) fn new(test_path: &str) -> Self {
        Self {
            filter: libtest_filter(test_path).to_owned(),
            env: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
            umask: None,
        }
    }

    /// Set `key` in the child's environment, never in this process.
    pub(crate) fn env(mut self, key: &'static str, value: impl Into<OsString>) -> Self {
        self.env.push((key, value.into()));
        self
    }

    /// Fail when the child has not exited within `timeout`.
    pub(crate) fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Start the child under `mask`. A shell sets it before `exec`, because
    /// the standard library has no safe way to change it in-process.
    pub(crate) fn umask(mut self, mask: u32) -> Self {
        self.umask = Some(mask);
        self
    }

    /// Whether this process is the child that runs this test's body.
    pub(crate) fn is_child(&self) -> bool {
        std::env::var(CHILD_MARKER).as_deref() == Ok(self.filter.as_str())
    }

    /// Run the test in a child and fail unless it reports exactly one pass.
    /// A failing child fails the parent with the child's output.
    pub(crate) fn run_child(&self) {
        let child = self
            .command()
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("cannot start isolated test {}: {error}", self.filter));
        let output = wait_bounded(child, self.timeout, &self.filter);
        assert_one_passed(&self.filter, &output);
    }

    fn command(&self) -> Command {
        let binary = std::env::current_exe().expect("the running test binary has a path");
        let mut command = match self.umask {
            Some(mask) => {
                let mut shell = Command::new("sh");
                let script = format!("umask {mask:03o}; exec \"$@\"");
                shell.args(["-c", &script, "scenedeck-isolated-test"]);
                shell.arg(binary);
                shell
            }
            None => Command::new(binary),
        };
        command
            .args(["--exact", &self.filter])
            .args(["--include-ignored", "--nocapture", "--test-threads=1"])
            .env(CHILD_MARKER, &self.filter)
            .envs(self.env.iter().map(|(key, value)| (key, value)));
        command
    }
}

/// What a finished child reported.
struct ChildOutput {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

/// Wait for `child`, killing it after `timeout`. Both pipes drain on their
/// own threads, so a child that fills one cannot block on it.
fn wait_bounded(mut child: Child, timeout: Duration, filter: &str) -> ChildOutput {
    let stdout = drain(child.stdout.take().expect("stdout is piped"));
    let stderr = drain(child.stderr.take().expect("stderr is piped"));
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll the isolated child") {
            break Some(status);
        }
        if Instant::now() >= deadline {
            child.kill().expect("kill the timed-out isolated child");
            child.wait().expect("reap the killed isolated child");
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let stdout = stdout.join().expect("stdout reader finishes");
    let stderr = stderr.join().expect("stderr reader finishes");
    let Some(status) = status else {
        panic!("isolated test {filter} timed out after {timeout:?}\n{stdout}\n{stderr}");
    };
    ChildOutput {
        status,
        stdout,
        stderr,
    }
}

fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = pipe.read_to_end(&mut bytes);
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        if let Err(error) = read {
            text.push_str(&format!("\n[reading the child's output failed: {error}]"));
        }
        text
    })
}

fn assert_one_passed(filter: &str, output: &ChildOutput) {
    let passed = passed_count(&output.stdout).or_else(|| passed_count(&output.stderr));
    assert!(
        output.status.success() && passed == Some(1),
        "isolated test {filter} exited with {} and reported {passed:?} passed, expected 1\n{}\n{}",
        output.status,
        output.stdout,
        output.stderr
    );
}

/// `scenedeck::ui::tests::native_example::anchor` names an item declared in
/// `native_example`; drop the item to get the test fn's path.
pub(crate) fn enclosing_fn_path(item_path: &str) -> &str {
    let Some((fn_path, _)) = item_path.rsplit_once("::") else {
        panic!("isolated test anchor must be declared inside a test fn, got {item_path}");
    };
    fn_path
}

/// Drop the crate segment from `scenedeck::ui::tests::native_example`:
/// libtest's `--exact` filter omits it.
fn libtest_filter(test_path: &str) -> &str {
    let Some((_, rest)) = test_path.split_once("::") else {
        panic!("isolated test path must be crate::module::function, got {test_path}");
    };
    if rest.is_empty() || !rest.contains("::") {
        panic!("isolated test path must include a module and function, got {test_path}");
    }
    rest
}

/// The pass count in the last libtest summary line of `output`.
fn passed_count(output: &str) -> Option<u32> {
    output.lines().rev().find_map(|line| {
        let (_, summary) = line.split_once("test result:")?;
        let (before, _) = summary.split_once("passed")?;
        before.split_whitespace().last()?.parse().ok()
    })
}

#[cfg(test)]
mod tests;
