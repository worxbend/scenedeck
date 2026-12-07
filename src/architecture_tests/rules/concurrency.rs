//! Who may start Tokio tasks and OS threads, and how the controllers reach
//! each other.

use std::collections::BTreeSet;
use std::path::Path;

use crate::architecture_tests::scanner::{
    source_files, source_violations, source_violations_in, violation_ratchet, violations, Forbidden,
};

/// Paths that start a Tokio task.
const TASK_SPAWN_PATHS: &[Forbidden] = &[
    Forbidden::PathSuffix("tokio::spawn"),
    Forbidden::PathSuffix("task::spawn"),
    Forbidden::PathSuffix("Handle::spawn"),
    Forbidden::PathSuffix("Runtime::spawn"),
];

/// `Handle::spawn(future)` called on a runtime handle. The session scope's
/// `spawn` and `spawn_reserved` take the runtime as well as the future, so a
/// `spawn` with one argument is a raw spawn, whatever the receiver.
const HANDLE_SPAWN: Forbidden = Forbidden::MethodCallWithArgs {
    name: "spawn",
    args: 1,
};

/// Every way the controller starts a Tokio task without the session scope.
fn raw_task_spawns() -> Vec<Forbidden<'static>> {
    let mut spawns = TASK_SPAWN_PATHS.to_vec();
    spawns.push(HANDLE_SPAWN);
    spawns
}

/// Controller files that start tasks no session scope can own, with their
/// raw spawn lines. `lifecycle.rs` is the scope itself: `spawn_reserved` is
/// where every scoped task starts. `session_controller.rs` starts the tasks
/// that create, replace and retire scopes: the terminal publisher, connect,
/// disconnect and shutdown. `event_sender.rs` publishes refusals unscoped,
/// because the refusing scope may already be retired.
const TASK_OWNERS: &[(&str, usize)] = &[
    ("controller/event_sender.rs", 1),
    ("controller/lifecycle.rs", 1),
    ("controller/session_controller.rs", 4),
];

/// Controller files that still start a task outside the session scope, so
/// retirement neither cancels nor joins it. Each moves its spawn onto
/// `SessionScope::spawn`, `spawn_reserved` or `EventSender::publish_refusal`;
/// then its row goes.
const UNSCOPED_TASK_SPAWNS: &[(&str, usize)] = &[
    ("controller/app_controller.rs", 1),
    ("controller/thumbnails.rs", 1),
];

fn task_spawn_ceilings() -> Vec<(&'static str, usize)> {
    [TASK_OWNERS, UNSCOPED_TASK_SPAWNS].concat()
}

/// Controller tasks start through the session scope.
///
/// A task started on the runtime directly outlives the session that asked
/// for it: retirement neither cancels nor joins it, so a late result can
/// reach the next session's state. Raw spawns are held to
/// [`TASK_OWNERS`] and [`UNSCOPED_TASK_SPAWNS`]; a file without a row may
/// hold none.
#[test]
fn controller_tasks_start_through_the_session_scope() {
    let offenders = violation_ratchet("controller", &raw_task_spawns(), &task_spawn_ceilings());

    assert!(
        offenders.is_empty(),
        "Start controller work with `SessionScope::spawn` or \
         `spawn_reserved`, and publish a refusal with \
         `EventSender::publish_refusal`, instead of spawning on the runtime; \
         lower a ceiling to the count it reports:\n{}",
        offenders.join("\n")
    );
}

/// Only the controller starts Tokio tasks.
///
/// Outside the controller only `app.rs`, which builds the runtime, holds a
/// handle, so only the spawn paths are checked here: `thread::Builder::spawn`
/// takes one argument too.
#[test]
fn only_the_controller_starts_tokio_tasks() {
    let offenders = violations("", TASK_SPAWN_PATHS, &["controller"]);

    assert!(
        offenders.is_empty(),
        "Dispatch an `AppCommand` and let the controller start the task:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn raw_task_spawn_ban_matches_paths_and_handle_calls_but_not_scope_spawns() {
    let workspace = Path::new("controller/workspace.rs");
    for source in [
        "fn f() { tokio::spawn(async {}); }",
        "fn f() { tokio::task::spawn(async {}); }",
        "use tokio::spawn;",
        "fn f(runtime: &Handle) { runtime.spawn(async {}); }",
        "fn f(&self) { self.task = Some(self.runtime.spawn(work())); }",
        "fn f() { Handle::current().spawn(work()); }",
        "fn f(runtime: &Handle) { Handle::spawn(runtime, work()); }",
        "fn f(r: &Handle) { tokio::select! { () = done() => { r.spawn(work()); } } }",
    ] {
        assert!(
            !source_violations_in(workspace, source, &raw_task_spawns()).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "fn f(&self) { self.scope.spawn(&self.runtime, work()); }",
        "fn f(&self) { self.scope.spawn_reserved(&self.runtime, work()); }",
        "fn f() { tokio::task::spawn_blocking(load); }",
        "fn f() { Command::new(PATH).spawn(); }",
        "fn f(s: &S, r: &Handle) { tokio::select! { () = done() => { s.spawn(r, work()); } } }",
    ] {
        assert!(
            source_violations_in(workspace, source, &raw_task_spawns()).is_empty(),
            "scanner flagged {source}"
        );
    }
}

/// A raw spawn added to `controller/workspace.rs` fails the ratchet: the
/// scanner sees it, and the file has no row that could hold it.
#[test]
fn a_raw_spawn_in_a_controller_without_a_row_fails() {
    let source = "fn f() { tokio::spawn(async {}); }";
    let file = "controller/workspace.rs";

    assert!(source_files().contains(&Path::new(file).to_path_buf()));
    assert_eq!(
        source_violations_in(Path::new(file), source, &raw_task_spawns()).len(),
        1
    );
    assert!(
        task_spawn_ceilings()
            .iter()
            .all(|(listed, _)| *listed != file),
        "{file} must not hold raw spawns"
    );
}

/// Paths that start an OS thread.
const THREAD_SPAWNS: &[Forbidden] = &[
    Forbidden::PathSuffix("thread::spawn"),
    Forbidden::PathSuffix("thread::scope"),
    Forbidden::PathSuffix("thread::Builder"),
    Forbidden::PathSuffix("thread::Builder::new"),
];

/// The files that start OS threads. `app.rs` reads the startup files on a
/// thread so a reader panic cannot take down the GTK thread.
/// `ui/background_io.rs` runs blocking file work off the GTK thread, one
/// serial lane per file. `infra/perf.rs` runs the opt-in perf-trace
/// reporter.
const THREAD_OWNERS: &[&str] = &["app.rs", "infra/perf.rs", "ui/background_io.rs"];

/// OS threads start only in the files that own them.
///
/// Controller work runs on Tokio, and its blocking reads on Tokio's
/// blocking pool, which bounds and names its threads. A thread started
/// anywhere else is unbounded, unnamed and joined by nobody.
#[test]
fn os_threads_start_only_in_their_owners() {
    let offenders = violations("", THREAD_SPAWNS, THREAD_OWNERS);

    assert!(
        offenders.is_empty(),
        "Run controller work on Tokio (`spawn_blocking` for blocking reads) \
         and UI-side blocking work through `ui::background_io`; only {} \
         start OS threads:\n{}",
        THREAD_OWNERS.join(", "),
        offenders.join("\n")
    );
}

#[test]
fn thread_ban_matches_spawns_and_builders_but_not_other_thread_calls() {
    for source in [
        "fn f() { std::thread::spawn(work); }",
        "fn f() { thread::spawn(move || work()); }",
        "use std::thread::spawn;",
        "fn f() { std::thread::Builder::new().spawn(work); }",
        "use std::thread::Builder;",
        "fn f() { std::thread::scope(|s| { s.spawn(work); }); }",
    ] {
        assert!(
            !source_violations(source, THREAD_SPAWNS).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "use std::thread;",
        "fn f() { std::thread::sleep(D); }",
        "fn f() { tokio::task::spawn_blocking(work); }",
        "fn f() { let _ = std::thread::current().name(); }",
    ] {
        assert!(
            source_violations(source, THREAD_SPAWNS).is_empty(),
            "scanner flagged {source}"
        );
    }
}

/// The controllers `AppController` composes, itself included. Each is
/// `controller/<name>.rs`, plus the modules under `controller/<name>/` once
/// it splits.
const CONTROLLERS: &[&str] = &[
    "app_controller",
    "output_controller",
    "refresh_controller",
    "session_controller",
    "thumbnails",
    "workspace",
];

/// Front files whose inner modules other controllers import on purpose.
const INNER_MODULE_EXCEPTIONS: &[&str] = &["state", "runtime"];

/// The `crate::` paths of the production modules under
/// `controller/<controller>/`.
fn front_module_name(path: &Path) -> Option<&str> {
    if path.parent() != Some(Path::new("controller")) {
        return None;
    }
    path.file_stem().and_then(|stem| stem.to_str())
}

fn inner_modules(controller: &str) -> BTreeSet<String> {
    let directory = Path::new("controller").join(controller);
    source_files()
        .iter()
        .filter_map(|path| path.strip_prefix(&directory).ok())
        .filter_map(|inner| inner.components().next())
        .map(|first| {
            let first = first.as_os_str().to_string_lossy();
            let module = first.strip_suffix(".rs").unwrap_or(&first);
            format!("crate::controller::{controller}::{module}")
        })
        .collect()
}

fn inner_module_ban(modules: &BTreeSet<String>) -> Vec<Forbidden<'_>> {
    modules
        .iter()
        .map(|module| Forbidden::PathPrefix(module))
        .collect()
}

/// Lines outside `controller` that name one of its inner modules.
fn inner_module_offenders(controller: &str) -> Vec<String> {
    let modules = inner_modules(controller);
    let forbidden = inner_module_ban(&modules);
    let own_file = format!("controller/{controller}.rs");
    let own_directory = format!("controller/{controller}");
    violations("", &forbidden, &[&own_file, &own_directory])
}

/// A controller is reached through its front module, never through the
/// modules it splits into.
///
/// A controller's inner modules are how it is built today. A sibling that
/// imports one couples itself to that layout, and the next split breaks
/// it. The compiler stops this only while the inner module stays private.
#[test]
fn controllers_are_reached_only_through_their_front_module() {
    let files = source_files();
    let stale: Vec<&str> = CONTROLLERS
        .iter()
        .copied()
        .filter(|name| !files.contains(&Path::new("controller").join(format!("{name}.rs"))))
        .collect();
    assert!(
        stale.is_empty(),
        "`CONTROLLERS` names controllers with no front module: {stale:?}"
    );
    let unlisted: Vec<&str> = files
        .iter()
        .filter_map(|path| front_module_name(path))
        .filter(|name| !CONTROLLERS.contains(name))
        .filter(|name| !INNER_MODULE_EXCEPTIONS.contains(name))
        .filter(|name| !inner_modules(name).is_empty())
        .collect();
    assert!(
        unlisted.is_empty(),
        "A controller front file with inner modules must be in `CONTROLLERS` \
         so siblings cannot import those modules. `state` and `runtime` are \
         the only exceptions: {unlisted:?}"
    );

    let offenders: Vec<String> = CONTROLLERS
        .iter()
        .copied()
        .flat_map(inner_module_offenders)
        .collect();

    assert!(
        offenders.is_empty(),
        "Name what `controller/<name>.rs` exports instead of a module \
         inside `controller/<name>/`:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn inner_module_ban_refuses_siblings_but_spares_the_front_module() {
    let modules = inner_modules("workspace");
    assert!(modules.contains("crate::controller::workspace::audio_presets"));
    let forbidden = inner_module_ban(&modules);
    let sibling = Path::new("controller/output_controller.rs");
    for source in [
        "use crate::controller::workspace::audio_presets::apply_input;",
        "use super::workspace::audio_presets;",
        "fn f() { crate::controller::workspace::audio_presets::apply_input(); }",
    ] {
        assert!(
            !source_violations_in(sibling, source, &forbidden).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "use crate::controller::workspace::WorkspaceController;",
        "use super::workspace::{self, WorkspaceController};",
    ] {
        assert!(
            source_violations_in(sibling, source, &forbidden).is_empty(),
            "scanner flagged {source}"
        );
    }
}
