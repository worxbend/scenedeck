# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

SceneDeck is a Linux desktop controller for OBS Studio: Rust 2021, GTK4 +
libadwaita, Tokio, and the OBS WebSocket protocol (`obws`). Single binary crate
(`src/lib.rs` exposes only `run()`; every module is `pub(crate)`).

Toolchain is pinned in `rust-toolchain.toml`. Building requires GTK4
and libadwaita dev libraries, `libdbus-1-dev` (the keyring's sync Secret
Service backend links the system libdbus), plus `glib-compile-resources`
(`build.rs` compiles `resources/scenedeck.gresource.xml`).

## Commands

```sh
cargo run                                    # run the app
RUST_LOG=scenedeck=trace,obws=debug cargo run  # default is scenedeck=debug,warn
cargo run --release --features perf-trace    # hot-path counters every 10 s; trace adds span timings
```

Validation (same set CI runs; run all four before committing):

```sh
cargo fmt --all -- --check
cargo check --workspace --all-features
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

CI also lints the default feature set that releases ship:
`cargo clippy --workspace --all-targets -- -D warnings`.

Single test / module:

```sh
cargo test --all-features name_of_test
cargo test --all-features domain::diagnostics::doctor
```

Two suites are `#[ignore]`d and run separately (CI runs both):

```sh
# Locale parity; mutates the global Fluent loader, so run it alone.
cargo test --workspace --all-features infra::i18n::tests::every_shipped_locale_parses_and_loads -- --exact --ignored --test-threads=1
# Native GTK tests; needs xvfb-run and dbus-run-session. Each test gets its
# own process, display and session bus. Never run them with plain cargo.
python3 tools/test-native.py
python3 tools/test-native.py --filter mixer   # subset by test-path substring
```

A native test's fn name starts with `native_` and its body goes in
`crate::ui::native_test!(|| { ... })`; the macro derives the test path, so
moves and renames need no other edit.

Ignored tests named `measure_*` are manual timing harnesses that no gate runs:
`cargo test --release --all-features --lib measure_ -- --ignored --nocapture`.

Tests are `#[cfg(test)]` child modules: inline `mod tests` blocks, or, for
longer suites, `<module>/tests.rs`, `<module>/tests/<topic>.rs` or a second
suite at `<module>/<topic>_tests.rs`. Do not add `#[path]` mounts; the
layout rules are in `docs/developer-guide.md`. There is no
top-level `tests/` directory. CI also runs `cargo audit` and `cargo deny check
advisories bans licenses sources` (`deny.toml`).

## Architecture

Three threads of control, and the boundaries between them are the main thing to
preserve:

- **GTK main thread** owns all widget mutation and `AppState`
  (`Rc<RefCell<AppState>>`, `src/controller/state.rs`).
- **Tokio runtime** (created in `src/app.rs`, outlives the GTK loop) runs all
  OBS WebSocket work.
- **`std::sync::mpsc`** carries `AppEvent` back; `src/ui/event_pump.rs` drains
  it on a 50 ms `glib::timeout_add_local` (bounded batch per tick) and
  `src/ui/window.rs` applies each event.

Command flow:

```
GTK signal → NavigationContext::dispatch(AppCommand) → AppController::handle
          → Tokio task → ObsClient → AppEvent over mpsc → GTK poll applies it
```

Pages never call OBS or the controller directly. They hold a
`NavigationContext` (`src/ui/navigation.rs`): `switch_to_page()` and
`dispatch()`, `read()`/`update()` to borrow `AppState`, and scope checks
(`scoped()`, `is_current()`). Its `state` field is still `pub(crate)` and pages
still borrow it directly; `app_state_borrows_ratchet` only lets that count
fall. Inside a `read`/`update` closure never call `dispatch`, a persist
function or another page's refresher: they borrow the same `RefCell` again.

Bounded contexts, target dependency edges and the rename rule are in
`docs/adr/0001-bounded-contexts.md`. Name new things with the terms in
`docs/ubiquitous-language.md`; bare "workspace" and "registry" are ambiguous.

### Module boundaries (enforce these)

`src/architecture_tests/` checks these on every `cargo test`: dependency
directions and bans in `rules.rs` (`domain_has_no_presentation` keeps `fl!(`,
`LANGUAGE_LOADER`, `css_class` and `-symbolic` out of `src/domain/`), and
ratchets in `ratchets.rs` (production lines per file, 800 for unlisted files;
raw `AppState` borrows and `thread_local!` under `src/ui/`). A ratchet ceiling
only goes down: lower it in the change that lowers the count, never raise it.

| Path | Owns |
| --- | --- |
| `src/obs/` | The **only** module allowed to import `obws`. `client.rs` wraps the client; `mapper.rs` converts OBS types into domain types before they cross out. |
| `src/controller/` | Orchestration. `app_controller.rs` routes commands and delegates to `session_controller.rs` (connect/reconnect/disconnect task ownership), `refresh_controller.rs` (refresh helpers, stats polling, OBS event stream), `output_controller.rs` (stream/record guards). Runtime deps (config, keyring) are injected via `dependencies.rs`. |
| `src/domain/` | Pure app concepts — scenes, roles, audio (gain and decibels in `audio/gain.rs`), graph, diagnostics, appearance, mixer selection, output/stats. No GTK, no `obws`, no localized text. |
| `src/presentation/` | Localized labels for domain values (`LocalizedLabel`), GTK-free so the controller can log them. Imports only `src/domain/` and `infra::i18n`; domain, services, storage and obs must not import it. |
| `src/services/` | Pure, stateful decision helpers over domain values — meter ballistics, fader debouncing, scene-hotkey resolution. A rule of one bounded context lives in that context under `src/domain/` (Doctor rules in `domain/diagnostics/doctor.rs`, edge classification on `GraphDependencyPolicy`). |
| `src/storage/` | Local persistence: `config.json`, `show-workspaces.json`, legacy `registry.json`, XDG paths, Secret Service keyring. Storage structs are the serde representation. Services take domain snapshots (`SceneRegistry::snapshot()` gives `SceneRegistrySnapshot`), but `AppState` and `src/ui/` still hold and mutate the storage `SceneRegistry` directly until the curation aggregate lands. |
| `src/ui/` | GTK widget construction, pages, theme/CSS, actions, `background_io.rs`. |
| `src/infra/` | `error.rs` (`AppError`), `logging.rs`, `i18n.rs`, `sync.rs` (`lock_or_recover`), `clock.rs` (`unix_ms`, `Now`). A leaf: imports no other application module, so it takes plain values (e.g. `i18n::init` takes a locale tag). |

### Async and threading rules

- Never hold a `std::sync::Mutex` guard across `.await`. The shared client slot
  is `Arc<Mutex<Option<ObsClient>>>`; lock briefly, clone the cheap handle,
  release, then await.
- Lock ordinary std mutexes with `infra::sync::lock_or_recover`; do not add
  `.lock().ok()` or `.lock().expect(..)`. `controller/lifecycle.rs` documents
  its own per-mutex policy.
- Config reads and Secret Service access from the controller run on Tokio's
  blocking pool, never on the GTK thread.
- Local persistence is **not** routed through the `AppCommand`/`AppEvent`
  stream. Config/registry snapshots are cached in `AppState`; GTK page
  callbacks mutate them and use `ui::background_io::run` for the blocking write,
  with the completion callback returning to GTK. The OBS password is never
  cached in `AppState`: the Settings connection editor reads it on the Secret
  lane, and the controller reads the keyring itself at connect time.
- `AppState` reducers never read a clock. A GTK entry point (event pump,
  `NavigationContext::dispatch`, a page callback) captures `infra::clock::Now`
  once and passes it in; tests pass `Now::fixture(ms)`. `rules.rs` bans
  `Instant::now`, `SystemTime::now`, `unix_ms()` and `Now::capture` under
  `src/controller/state`.
- Prefer domain types over raw strings in config where the value has a closed
  set of states (e.g. `theme_mode` serializes as a lowercase string but is
  `ThemeMode` in Rust).
- Command-scoped failures must not reuse connection-level error events — a
  failed stream/record command should not look like a disconnect.

### i18n

All user-facing strings go through `fl!(LANGUAGE_LOADER, "message-id")` with
Fluent `.ftl` files under `i18n/<locale>/scenedeck.ftl`, embedded at compile
time via `rust-embed`. Adding a string means adding it to **every** locale:
`every_translation_has_the_same_messages_as_english` fails on a missing key.
`i18n.toml` sets the fallback language.

### Common changes

- **New OBS capability**: wrap the `obws` call in `src/obs/client.rs`, map to
  domain types, route via `AppCommand`/`AppEvent`, update `docs/obs-websocket.md`.
  If a control must be gated on the request, add an `ObsCapability` variant in
  `domain/capabilities.rs` and its request name in `obs/mapper/capabilities.rs`;
  request names never appear outside `src/obs/`.
- **New page**: add a `Page` variant and its place in `Page::ALL` in
  `controller/state/page.rs` (the palette lists every page; `NAV_PAGES` in
  `ui/sidebar.rs` derives the sidebar from it), create the module under
  `ui/pages/`.
- **New icon**: SVG under `resources/icons/`, register in
  `resources/scenedeck.gresource.xml`, add a `cargo:rerun-if-changed` to
  `build.rs` if needed; reference the name without `.svg`.
- **New built-in theme**: light *and* dark CSS under `resources/themes/`,
  registered as one `BuiltInTheme` in `ui/theme.rs`; keep theme CSS a narrow
  overlay on the stable classes documented in `docs/theme-css-reference.md`.

### Testing seams

Controller components accept injectable boundaries so lifecycle behavior is
testable without a running OBS: `SessionRunner` (`session_controller.rs`),
`FakeOutputCommandClient` (`output_controller.rs`), and
`ControllerDependencies` for config and the `CredentialStore` password port.
Reuse the shared fixtures in `src/controller/test_support/` (`app_state()`,
`StaticConfigProvider`, `NoServices`, `NoPassword`, `dependencies()`,
`recv_event`/`recv_matching`/`wait_until` with `TEST_DEADLINE`, `peel`,
`graph_ready`, the `StatefulObs` event-loop driver `loopback::pump`, and
`output::*`, which addresses the stream and record slots by `OutputKind` so
a stream/record case is one table, not two tests), the domain fixtures in
`src/domain/test_support/`, and the widget lookups in
`src/ui/test_support.rs` (`find_named`, `expect_named`, `find_where`)
instead of local copies. Protocol tests use
the loopback OBS in `src/obs/testing/`: `wire.rs` speaks the handshake and
frames, `scripted.rs` (`ScriptedObs`) answers requests in strict order or by
`requestType`, with typed `Reply::Ok`/`Reply::Err`, counts each request
type, and pushes OBS events through `connect_with_events`. Controller tests
that need OBS state to follow events use `stateful.rs` (`StatefulObs`): typed
`Request`/`Event` values hold, refuse and count requests without any wire
JSON in the test. Prefer extracting
a pure decision helper — usually an `AppState` method — over testing through
GTK callbacks.

## Repository docs

`docs/architecture.md`, `docs/codebase-overview.md`, `docs/developer-guide.md`,
`docs/obs-websocket.md`, `docs/configuration.md`, `docs/user-guide.md`,
`docs/custom-themes.md`, `docs/theme-css-reference.md`,
`docs/manual-test-plan.md`, `docs/ubiquitous-language.md`, and ADRs under
`docs/adr/`.

## Product site

`site/` is the source of <https://worxbend.github.io/scenedeck/>, deployed
verbatim by `.github/workflows/pages.yml` on every push to `main` that touches
it. Plain HTML, CSS and ES modules — no bundler, no framework, no build step at
deploy time. See `site/README.md` before changing it; the two things that are
easy to get wrong are that `site/vendor/` and `site/fonts/` are *generated*
(regenerate with `node site/tools/vendor.mjs` and `node site/tools/fonts.mjs`,
and extend the export list in `vendor.mjs` before importing anything new from
three.js or pixi.js), and that release version literals are rewritten at deploy
time by `site/tools/stamp-release.sh`.

Site copy makes product claims, so treat it like documentation: when a feature
changes, check `site/index.html` still tells the truth.

## Commits and releases

Use Conventional Commit subjects (`feat:`, `fix:`, `perf:`, `refactor:`,
`docs:`, `test:`, `build:`, `ci:`, `chore:`) — `git-cliff` (`cliff.toml`)
generates GitHub release bodies from them. Pushing a `vX.Y.Z` tag triggers the
release workflow; version-only subjects like `Release v0.2.0` are excluded from
notes automatically.
