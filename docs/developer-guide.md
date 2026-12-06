# Developer Guide

SceneDeck is a Rust 2021 GTK4/libadwaita application. GTK owns the UI thread;
Tokio owns asynchronous OBS work; controller events bridge the two.

## Local Setup

Install:

- The Rust toolchain pinned in `rust-toolchain.toml`.
- GTK4 4.10+ development libraries.
- libadwaita 1.4+ and D-Bus development libraries.
- GLib tools, including `glib-compile-resources`, and `xmllint` (Debian and
  Ubuntu: `libglib2.0-bin`, `libxml2-utils`). The build fails when the
  resource manifest asks for `xml-stripblanks` and `xmllint` is missing.
- OBS Studio for manual integration testing.

Build and run:

```sh
cargo run
```

Run with more detailed logs:

```sh
RUST_LOG=scenedeck=trace,obws=debug cargo run
```

The default logger is `scenedeck=debug,warn` when `RUST_LOG` is not set.

Debug switches:

- `SCENEDECK_MIXER_INSPECT=1` prints one `scenedeck_mixer_inspect` line with
  a JSON payload to stderr each time the Mixer renders: mode, selected and
  pinned scene, refresh target, the rendered status, the visible cards and
  the Retry state. The Focused Mixer Inspection Run Template in the
  [manual test runs](manual-test-runs.md) records its output.
- `SCENEDECK_UI_CAPTURE_DIR` makes the mapped-window tests save their rendered
  frames there (see [UI state updates](ui-state-updates.md)).

## Validation

Run these before committing:

```sh
cargo fmt --all -- --check
cargo check --workspace --all-features --locked
cargo test --workspace --all-features --locked
cargo test --workspace --locked   # default (shipped) features
cargo test --workspace --all-features --locked --lib infra::i18n::tests::every_shipped_locale_parses_and_loads -- --exact --ignored --test-threads=1
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo clippy --workspace --all-targets --locked -- -D warnings   # default (shipped) features
cargo build --locked
python3 tools/check-docs.py
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked --document-private-items
cargo audit &&
  cargo deny --locked --all-features check --deny unmatched-skip advisories bans licenses sources
```

Every message goes into all eight catalogs, translated, and is removed from
all eight when the last `fl!` call that names it goes: the default suite fails
on an English message that no call names and no named message references
(`architecture_tests::fluent`). That check also fails when a translation
repeats an English phrase byte for byte (`no_translation_repeats_english_prose`
in `src/infra/i18n/tests.rs`). Only key names and units go on its
`KEPT_IN_ENGLISH` list. Storage and `infra` do not call `fl!` or name
`LANGUAGE_LOADER`. `storage_and_infra_return_values_not_text` checks that.
`infra::i18n` is the loader, so it is the exception.

A count goes to `fl!` as a number, never as a string: Fluent picks a plural
category only for a number, so `count = n.to_string()` always renders the
default variant. A message that shows a count selects on it with the
locale's plural categories: `one` and `other` in English, German, Spanish,
Italian and Portuguese; `one`, `few`, `many` and `other` in Polish and
Ukrainian. Polish `one` is only 1, but Ukrainian `one` also covers 21, 31
and so on, so a Ukrainian `one` variant never hard-codes "1". A label form
such as `Saved sessions: { $count }` needs no select.
`src/infra/i18n/plural_tests.rs` renders the count messages in each form.

Run the locale test by exact name because Fluent loader state is global. It
fails when an embedded bundle has a Fluent parse or load error, which the
loader itself only logs, or when selecting a locale does not make that bundle
current. Native GTK checks have separate display, D-Bus, and XDG
requirements; run each in an isolated process with:

```sh
python3 tools/test-native.py
python3 tools/test-native.py --filter mixer   # subset by test-path substring; `a|b` for either
python3 tools/test-native.py --jobs 4         # four tests at once, each on its own display
```

The runner builds the library tests with one `cargo test --no-run` and runs
each native test straight from that binary. A failing test does not stop the
run. At the end it prints the passed, failed and filtered-out counts and names
each failed test, and it exits non-zero if any test failed. Each test's output
is printed in one block when it finishes, so `--jobs` output does not
interleave.

A native test is an `#[ignore]` test whose fn name starts with `native_`. The
runner also accepts `measure_` timing harnesses (see Performance Measurement)
without running them, and rejects any other ignored test. Its body goes in
`crate::ui::native_test!(|| { ... })`, called directly in the test fn. The macro
derives the test's own path, so moving or renaming the test needs no other edit,
and the parent fails unless its child process reports exactly one pass.

Any other test that needs a process of its own, because it changes the
environment, the umask, the locale loader or the background I/O lanes, starts
with `let isolated = crate::infra::isolated_test!();` and, unless
`isolated.is_child()`, calls `isolated.run_child()` and returns. Add child-only
settings with `.env(..)`, `.umask(..)` or `.timeout(..)` before `run_child()`.
The same rules hold: the path is derived and the parent demands one pass.

The dependency gate ignores no advisory: `deny.toml` has no `ignore` list and
`cargo audit` gets no ignore flags. `tools/tests/test_workflows.py` fails if
`deny.toml` gains an ignore, because cargo-deny cannot enforce an expiry date.

The two scanners cover different crate sets. `cargo audit` reads the whole
`Cargo.lock`, which also lists optional crates no feature enables (today
chrono, through serde_with). It fails on a vulnerability
there and only warns on unmaintained or unsound crates. cargo-deny evaluates
the graph SceneDeck builds: all features, on `x86_64-unknown-linux-gnu` and
`aarch64-unknown-linux-gnu`. There it fails on any vulnerable, unmaintained,
unsound or yanked crate, on a second version of a crate not in the `skip` list,
on a `skip` entry that no longer matches a duplicate (`--deny unmatched-skip`,
because deny.toml cannot set that level), on the TLS crates (`rustls`,
`native-tls`, `openssl` and their Tokio wrappers), and on a license that is
not allowed or an allowed license no crate uses. Run the CI-pinned cargo-deny
0.20.2 locally so local and CI results match
(`cargo install cargo-deny --version 0.20.2 --locked`, or `--root` a private
directory). Newer releases report a false `advisory-not-detected` for this
configuration.

The native runner requires `xvfb`, `xauth`, `dbus-run-session`, and GNU `timeout`
(or private equivalents on `PATH`). Run the publication/CI contract fixtures with
`/usr/bin/python3 -m unittest discover -s tools/tests -p 'test_*.py' -v` (PyYAML is
required for workflow/Snap parsing, and `squashfs-tools` for the AppImage
fixtures, which `mksquashfs` builds and `unsquashfs` reads back). `tools/tests/`
holds one test module per tool and the shared offline fixtures in
`fixtures.py`. The static workflow contracts are split by topic:
`test_workflows.py` (CI), `test_release_workflow.py` (release jobs and
scripts) and `test_packaging_builds.py` (toolchain pins, resources, Flatpak
and Snap recipes), with their YAML loaders in `actions_support.py`. The
tests that build and inspect real Flatpak bundles need `flatpak` and
`ostree`; without them they skip, unless `SCENEDECK_REQUIRE_NATIVE_FLATPAK=1`
is set, as the CI `tools` job does, which makes them fail instead. For the
static site, run `npm ci --ignore-scripts` in `site/tools/`, then `npm test`,
`npm run check`, and `npm audit`.

`python3 tools/check-docs.py` reads every tracked Markdown file and fails when
inline code names a `src/`, `docs/` or `tools/` path that does not exist, so a
rename or delete must update the docs that name the old path. A path resolves
from the repository root or from the doc's own directory; fenced blocks,
unquoted prose and placeholders such as `tools/<script>.py` are not checked,
and a glob passes when it matches something. Its `PLANNED` set holds paths an
accepted decision names before the code exists; an entry fails once its path
appears. The CI `tools` job runs it after the fixtures, and `docs.yml` runs it
for the docs-only changes that `ci.yml` skips.

In GitHub Actions, `ci.yml` runs once for each pull request and main push.
Changes that touch only `docs/**` or `README.md` skip it; `docs.yml` runs the
docs check for those. The Snap workflow builds untagged commits without
repeating that gate; the release and Snap runs for a version tag call `ci.yml`
before they publish. Every `run:` step uses
`bash --noprofile --norc -euo pipefail`, so an unset variable or a failed
command inside a pipeline fails the step.

The workflow-lint job downloads actionlint and zizmor release binaries, checks
each against a pinned sha256, and fails on any finding. actionlint runs
shellcheck over every `run:` script. zizmor audits the workflows, the
composite actions and `.github/dependabot.yml`, online with the job token so
it can check each pinned commit. `.github/zizmor.yml` disables only the
`self-repository` audit, because actionlint rejects the `$/...` form it asks
for. After a workflow change, run `actionlint` and `zizmor .` at the versions
`ci.yml` pins.

Every job that runs Cargo installs Rust through `.github/actions/setup-rust`,
which reads the release from `rust-toolchain.toml`. To bump Rust, edit that
file, the rustup bootstrap in `snap/snapcraft.yaml`, the two Rust archives
(URL and sha256) in `packaging/flatpak/io.scenedeck.app.yml` and
`rust-version` in `Cargo.toml` (the release without its patch number); a
contract test fails if they differ or a workflow names a version itself. The dependency job
builds cargo-audit and cargo-deny once per runner, toolchain and scanner
version, then restores them from the Actions cache.

Dependabot proposes a new action, crate or npm release only once it is seven
days old (`cooldown` in `.github/dependabot.yml`), so a compromised release
pulled within the week never reaches a pull request. Security updates do not
wait. The gtk-rs crates (`gtk4`, `libadwaita`, `glib`, `gio` and their
`gdk4`, `cairo-rs` and `pango` siblings) share glib types, so Dependabot bumps
them in one grouped pull request.

Native visual verification is a separate gate: inspect actual screenshots and
record gaps, rather than treating a passing build as layout evidence. See the
[manual test plan](manual-test-plan.md).

## Test Layout

Tests are `#[cfg(test)]` child modules of the code they test, so they reach
private items and their path names the owner. There is no top-level `tests/`
directory.

- A few short tests stay inline: `#[cfg(test)] mod tests { ... }` at the end
  of the file, at most 200 lines of inline test modules per file.
- A longer suite moves to `<module>/tests.rs`, declared with
  `#[cfg(test)] mod tests;`. For `x.rs` that is `x/tests.rs`, beside the other
  children of `x`.
- A suite grouped by topic uses `<module>/tests/mod.rs` with one file per
  topic, as in `ui/window/tests/` and `controller/state/tests/`. A test file
  holds at most 600 lines; split a longer one by topic.
- A second suite with its own fixtures may sit beside it as
  `<module>/<topic>_tests.rs`, as in `obs/client/control_tests.rs`.

Do not mount a test file with `#[path]` or keep it next to its module instead
of inside the module's directory.

A `tests` module stays private. A fixture that another module's tests also
need goes in its layer's tests-only `test_support` module:
`controller/test_support/`, `domain/test_support.rs`,
`storage/test_support.rs` or `ui/test_support.rs`.

`architecture_tests/rules/test_layout.rs` enforces these rules: a tests
module (`tests` or `<topic>_tests`) is declared without a visibility, no
module carries `#[path]`, and only a tests module and the module that
declares it name it. Only `infra/test_support/isolated.rs` names
`current_exe`, so no test starts the test binary by hand. The suites that
still share fixtures through a tests module are listed with exact counts;
the counts only fall as the fixtures move to `test_support`. `ratchets.rs` holds both size caps; the files
already over them are listed with exact counts that only fall.

Isolated and native tests derive their own paths, so moving or renaming one
needs no other edit. A relative `include_str!` gains one `../` per directory
the file moves down.

## Development Workflow

1. Identify the boundary you are changing: UI, controller, OBS adapter, domain,
   or storage.
2. Keep OBS protocol calls in `src/obs/`.
3. Keep command routing and async session lifecycle in `src/controller/`.
4. Keep pure rules and derived behavior in `src/domain/`.
5. Keep GTK widget construction in `src/ui/`.
6. Add tests for pure domain, config, and storage behavior when possible.
7. Validate with the commands above.

A production function spans at most 80 lines, from its signature to its
closing brace; a file at most 800 production lines. `ratchets.rs` fails past
either cap. The functions and files already over them are listed with exact
counts: extract a function or split the file, then lower its row in the same
change.

Never hold a `std::sync::Mutex` guard across `.await`: `Cargo.toml` denies
Clippy's `await_holding_lock`. The shared OBS client slot is intentionally
locked briefly, cloned, and released before async work is spawned.

Start controller work with `SessionScope::spawn` or `spawn_reserved`, so
session retirement cancels and joins it, and publish a refusal with
`EventSender::publish_refusal`. `architecture_tests/rules/concurrency.rs`
counts every other Tokio spawn in `src/controller/` against exact ceilings,
refuses Tokio spawns in every other layer, and lets only `app.rs`,
`ui/background_io.rs` and `infra/perf.rs` start OS threads.

## Performance Measurement

Measure before and after a performance change. The `perf-trace` Cargo feature
adds instrumentation; it is off in every release build.

```sh
RUST_LOG=scenedeck=debug cargo run --release --features perf-trace   # counters
RUST_LOG=scenedeck=trace cargo run --release --features perf-trace   # plus span timings
```

- Every 10 s, `infra::perf` logs per-second rates at debug: events drained by
  the GTK pump, pump ticks that applied an event, meter frames the controller
  could not queue, `AppState::collect_report` calls, volume-meter tick frames,
  scene and audio cards the live page built, full workspace readbacks, and OBS
  requests the admission gate let through.
- At trace level each span logs a `close` line with `time.busy` and `time.idle`:
  `apply_event` (field `kind`, the variant inside any `SessionEvent` or
  `Observation` envelope), `collect_report` and `stage_report_history`.
- Spans for `rebuild_scene_cards`, `rebuild_audio_cards` and
  `MixerPageHandle::refresh` arrive with the splits of `ui/pages/live.rs` and
  `ui/pages/mixer.rs`; both files sit at their production-line ceiling.

Benchmarks cannot reach `pub(crate)` items, because `lib.rs` exposes only
`run()`. Gate regressions with `ScriptedObs` request counts instead, and time
pure paths with `#[ignore]`d harnesses whose fn name starts with `measure_`. No
gate runs them; run them by hand:

```sh
cargo test --release --all-features --lib measure_ -- --ignored --nocapture
```

System-level recipes, run against the release build:

| Question | Recipe |
|---|---|
| Idle CPU and context switches | `pidstat -u -w -p "$(pidof scenedeck)" 1` with OBS disconnected |
| Idle wakeups from timers | `strace -f -c -e trace=ppoll -p "$(pidof scenedeck)"` for 30 s, then Ctrl-C |
| Frame clock activity | `GTK_DEBUG=interactive`, then the inspector's FPS overlay |
| Where GTK spends time | `sysprof-cli --gtk -- target/release/scenedeck` |
| Allocations on a hot path | `heaptrack target/release/scenedeck`, then `heaptrack_gui` |
| OBS request cost | `ScriptedObs` request counts and injected latency in a test |

## Common Changes

Add a Live page control:

1. Add a command to `src/controller/command.rs`.
2. Handle it in `src/controller/app_controller.rs`.
3. Add OBS calls in the `src/obs/` module for that area if needed (see
   [OBS WebSocket integration](obs-websocket.md)).
4. Add state or events in `src/controller/event.rs` and
   `src/controller/state.rs` if the UI needs updates.
5. Wire GTK widgets in `src/ui/pages/live.rs` or a widget under
   `src/ui/widgets/`.

Add a new OBS capability:

1. Wrap the `obws` call in the `src/obs/` module for its area: `audio.rs`,
   `sources.rs`, `operator_inputs.rs`, `scene_activation.rs`,
   `audio_presets.rs`, or the `client/` module for session reads, snapshots,
   screenshots, source detail, stats, output status and `ControlAction`
   writes.
2. Convert external OBS types into domain types under `src/obs/mapper/`
   before returning. A control that checks the request first needs an
   `ObsCapability` and its row in `src/obs/mapper/capabilities.rs`.
3. Route the action through `AppCommand` or the state through `AppEvent`.
4. Update docs in `docs/obs-websocket.md`.

Add a new page:

1. Add a page variant in `src/controller/state/page.rs` and put it in
   `Page::ALL`, which orders the sidebar and the command palette.
2. `NAV_PAGES` in `src/ui/sidebar.rs` derives the sidebar from `Page::ALL`.
   To keep the page out of the sidebar, as Sources is, exclude it there and
   provide deliberate access elsewhere.
3. Create a page module in `src/ui/pages/`.
4. Add the module to `src/ui/pages/mod.rs`.
5. Wire refresh behavior if the page depends on app state.

Add a symbolic icon:

1. Place the SVG under `assets/`.
2. Add it to `resources/scenedeck.gresource.xml` with an `alias` under
   `icons/scalable/actions/`. `build.rs` asks `glib-compile-resources` for the
   manifest's files, so Cargo rebuilds when any of them changes.
3. Use the icon name without `.svg` in GTK.

Add a built-in theme:

1. Add both light and dark CSS files under `resources/themes/`.
2. Register the theme family in `src/ui/theme.rs` with one `BuiltInTheme`
   entry that points to both files.
3. Keep CSS as a narrow overlay on stable SceneDeck classes.
4. Update `docs/custom-themes.md` and `docs/theme-css-reference.md` if new
   stable classes or semantics are introduced.

## Writing UI Text

Every string a user reads, in every catalog, follows these rules:

1. Sentence case. Titles, headings, button labels, menu items, tooltips and
   messages capitalize only the first word and names: page names (Live,
   Inventory, Mixer), acronyms and brands (OBS, CSS, SceneDeck). Write
   "Scene hotkeys", not "Scene Hotkeys". `src/infra/i18n/sentence_case_tests.rs`
   fails on an English message whose id ends in `-title`, `-heading`, `-label`
   or `-button` and breaks the rule. Other catalogs follow their own grammar,
   so German still capitalizes every noun.
2. Plain words. Use the names users see, never internal ones such as
   registry, admission, mutation or budget. The saved curation of one scene
   collection is the "show workspace", the live source controls are "sources",
   and the YAML export is the "scene setup file". See
   [ubiquitous-language.md](ubiquitous-language.md).
3. An error says what happened and what to do next: "Too many source changes
   are waiting for OBS. Wait a moment, then try again." Detail text from OBS
   or the OS goes last, after a colon or "Details:", so it cannot break the
   sentence around it.
4. Help text that names a button or setting quotes its label exactly, so a
   label change updates the help topics and the user docs in the same commit.

## Manual OBS Test Checklist

Use an isolated OBS instance with disposable configuration and local output
paths. Preserve real OBS profiles/collections. Record test endpoint/version,
request traces and screenshots in the current verification index.

- Connect, disconnect, reconnect and change collection with reads pending.
- Exercise direct/Studio card and shortcut behavior, external Studio changes,
  adjustable/fixed transitions and Take.
- Check preview off/on, pending cancellation, hidden/disconnected capture stops,
  session/collection races and the six-/twenty-scene performance budgets.
- Exercise compact audio and Active/Selected/Pinned Mixer behavior.
- Run output confirmations and supported record/replay/camera actions; distinguish
  configuration rejection from success and acknowledgement from file evidence.
- Verify Sources visibility/media/filter/audio/text actions and conflict handling.
- Check Inventory name and role wrapping and role-control reflow at compact and
  enlarged widths, ordering, persistence and the scene setup file (YAML).
- Inspect all theme variants, custom CSS/motion, compact/enlarged/localized
  layouts, keyboard focus and accessibility. Record Orca speech separately.
- Hash preserved workflow/config files; confirm retired features perform no
  routine workflow I/O. Historical research/reports remain context only.

## Packaging

Flatpak packaging lives in `packaging/flatpak/`. See
[../packaging/flatpak/README.md](../packaging/flatpak/README.md).

The release workflow builds each package with a script, so the steps can be
read, linted and run outside Actions. Each script changes to the repository
root itself and reads its inputs from the environment variables its header
lists; the package builds expect `cargo build --release --locked` first:

- `packaging/release/resolve-identity.sh` runs first: it checks the Cargo and
  AppStream versions against the commit and, for a tag, the tag on origin,
  and prints the version and commit every later job uses.
- `packaging/linux/stage-tree.sh ROOT` installs the executable, desktop entry,
  metainfo and both icon sizes under `ROOT/usr`. The tarball and the AppImage
  ship that tree.
- `packaging/linux/build-tarball.sh` writes the standalone executable and the
  tarball of that tree.
- `packaging/release/write-sbom.sh` installs the pinned `cargo-cyclonedx` and
  writes `scenedeck-VERSION-linux-ARCH.cdx.json`, a CycloneDX 1.5 SBOM of the
  crates the default-feature binary builds on that architecture. It runs
  before the Flatpak build, whose vendored-source Cargo config would redirect
  the install.
- `packaging/appimage/build-appimage.sh` stages an AppDir, downloads the
  sha256-pinned linuxdeploy and appimagetool releases and writes the AppImage.
- `packaging/flatpak/build-bundle.sh` vendors the crates and builds the
  Flatpak bundle with `flatpak-builder`.
- `packaging/release/collect-assets.sh` writes one architecture's manifest and
  checksums with `tools/verify-release.py` and packs the transfer tar. The
  verifier also checks that the SBOM names this package, version and target.
  It reads the AppImage's squashfs payload in place with `unsquashfs`, never
  running it: the bundled binary must be an ELF for this architecture and the
  desktop entry must match the tarball's. The zsync file must carry the
  AppImage's SHA-1 and length, which update clients trust.
- `packaging/release/check-transfers.sh` and
  `packaging/release/publish-draft.sh` run in the publish job: they recheck
  the tag and every checksum, upload a draft, read every asset back and only
  then publish it.

The Python verifiers (`verify-source.py`, `verify-release.py`,
`verify-snap.py`, `promote-latest.py`) share one standard-library package,
`tools/scenedeck_release/`: `common.py` holds the version, commit, ELF and
digest checks every verifier applies, `payloads.py`, `appimage.py` and
`flatpak.py` inspect release bytes, and `transfer.py` unpacks the job-to-job
tar. Run them as `python3 tools/<script>.py` so Python finds the package next
to the script; `python3 -I` or `-P` drops that directory and the import fails.

Between those two scripts, `actions/attest` signs one SLSA build provenance
attestation that covers every verified asset, before any draft exists. Only
the publish job holds `id-token: write` and `attestations: write`; the build
jobs keep no permissions. Anyone can check a downloaded asset against the
workflow and commit that built it:

```sh
gh attestation verify scenedeck-X.Y.Z-linux-amd64.AppImage --repo worxbend/scenedeck
```

The workflow-lint job runs shellcheck over every tracked `*.sh` file, and a
contract test keeps `release.yml` under 200 lines, so new release shell goes
into a script.

## Release Notes

Pushing a semantic version tag such as `v0.2.0` runs the Linux release workflow.
After the packages build, `git-cliff` generates the GitHub release body from
commits since the previous version tag using `cliff.toml`.

Use Conventional Commit subjects so changes land in the intended section.
Sections appear in this order:

- `feat: add a user-visible capability` (Features)
- `fix: correct broken behavior` (Fixes)
- `perf: reduce runtime overhead` (Performance)
- `docs: update documentation` (Documentation)
- `refactor: reorganize internals` (Refactoring)
- `test: expand automated coverage` (Testing)
- `build:` for packaging and dependency changes (Maintenance)

`ci:` and `chore:` commits change nothing a user installs, so the notes leave
them out, along with merge commits and version-only subjects such as
`Bump version to 0.2.0` and `Release v0.2.0`. A breaking change, marked with
`!` after the type or a `BREAKING CHANGE:` footer, is never left out: it is
listed first under Breaking changes and marked **BREAKING:** in its section,
if its type has one. Older
imperative subjects are also categorized; anything else lands in Other
Changes. The release job fails before publication if note generation produces
an empty file.
