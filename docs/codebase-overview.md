# Codebase Overview

## Repository Layout

```text
assets/                 GTK CSS and the app icon
data/                   desktop entry and AppStream metainfo
docs/                   project documentation
examples/themes/        sample custom theme CSS files
i18n/                   Fluent catalogs, one directory per locale
packaging/appimage/     AppImage launcher and the release AppImage build
packaging/flatpak/      Flatpak manifest, release bundle build and notes
packaging/linux/        the installed file tree and the release tarball
packaging/release/      release identity, SBOM, asset collection, transfer checks, publication
resources/              GResource manifest and built-in theme CSS
site/                   the static product site and its tests
snap/                   the Snap recipe
src/                    application source
tools/                  native test runner, docs check, release verifiers and their tests
```

## Source Map

`src/main.rs`

Entry point. Initializes logging and starts the app.

`src/app.rs`

Creates the Tokio runtime, GTK application, event channel, controller, initial
state, and main window. `app/tests.rs` (tests only) holds its tests, including
the native close and quit save-barrier tests.

`src/app_info.rs`

Shared application ID, name, and version constants.

`src/architecture_tests/`

Test-only fitness functions that run with `cargo test`.

- `scanner.rs` (+ `scanner/`): `syn`-based scanner over the crate sources
  (test-only items excluded outside the test-layout checks). `files.rs`
  follows every `mod` declaration once and splits the files into production
  and test-only sources, `cfg.rs` decides which items are test-only,
  `forbidden.rs` and `visitor.rs` find forbidden paths (`self::` and
  `super::` resolved to `crate::` first), method calls by name or by name
  and argument count (inside macro arguments too) and string literals,
  optionally only inside named macros,
  `test_layout.rs` reads every file, test-only items included, for tests
  modules that are not private, `#[path]` mounts, paths into another
  module's tests and lines naming `current_exe`, `functions.rs` names every production function and
  counts its lines, and `budget.rs` checks text and forbidden-line ratchets,
  production, test-file and inline test-module line counts, and lines per
  production function against exact ceilings.
- `scanner_tests.rs`: self-tests for the scanner; `function_budget_tests.rs`:
  self-tests for the function-size budget.
- `rules.rs` (+ `rules/`): module dependency rules, one topic per file.
  `layers.rs` holds `LAYER_RULES`, one row per top-level module listing the
  layers (or modules inside one, such as `infra::i18n`) it may import and
  whether it may use GTK, and one test that reports every refused import; a
  top-level module without a row fails. `domain.rs` holds the domain
  context map (`DOMAIN_CONTEXT_EDGES`, one acyclic row per module under
  `src/domain/` listing the domain modules it may import), bans
  `Now::capture` in the domain and keeps it free of presentation
  (`domain_has_no_presentation` bans `fl!(`, `LANGUAGE_LOADER`, `css_class`
  and `-symbolic` under `src/domain/`, held at zero) and of bare `pub`
  (`the_domain_declares_no_bare_pub`, held at zero: domain items are
  `pub(crate)` or private), and measures ages only through `fresh_within`
  (`domain_measures_freshness_only_through_the_kernel_rule`);
  `text.rs` holds `storage_and_infra_return_values_not_text`, which bans
  `fl!(` and `LANGUAGE_LOADER` under `src/storage/` and `src/infra/` except
  `src/infra/i18n` (the loader file and the directory beside it);
  `obs_boundary.rs` keeps `obws` and OBS request-name string literals inside
  `src/obs/`, keeps `obs::mapper` private to that adapter, and refuses an
  `obws` type or a `Result` error other than `AppError` or `ObsRequestError`
  on a signature visible outside it; `ui.rs` keeps
  pages off `AppController`, toasts, status pages, preferences rows and
  preferences groups on their literal helpers,
  and the inventory page off `ColumnView`;
  `state.rs` bans clock reads under `src/controller/state`;
  `test_layout.rs` keeps tests modules private, bans `#[path]` mounts,
  holds the suites that borrow another module's test fixtures to a ratchet
  and lets only `infra/test_support/isolated.rs` start the test binary again;
  `security.rs` keeps the keyring behind the credential store, limits `ObsPassword::expose`
  to the keyring adapter, the OBS handshake and the Settings password field,
  keeps it out of every formatting and logging macro, lets only `src/storage/`
  write files and reads file contents only through `storage::small_file`;
  `concurrency.rs` holds the controller's raw Tokio spawns (outside
  `SessionScope`) to exact counts, keeps Tokio spawns out of every other
  layer, lets only `app.rs`, `ui/background_io.rs` and `infra/perf.rs` start
  OS threads, and keeps every module outside a controller from naming the
  modules under `controller/<name>/`.
- `fluent.rs`: every `fl!` call names a message in the English catalog and
  passes exactly the variables that message reads, in every locale that
  defines it; every English message is named by a `fl!` call or reached
  through the references of a message a call names; every shipped `.ftl`
  file parses.
- `ratchets.rs`: counts that may fall but never rise, with ceilings equal to
  today's counts and stale rows rejected: production lines per file (800 for
  unlisted files), lines per production function (80), lines per test file
  (600) and lines of inline test modules per production file (200), raw
  `AppState` borrows and `thread_local!` under `src/ui/`, and `PANIC_SITES`:
  production lines per file that call `unwrap`/`expect` or a raw `lock()`.
  The domain's presentation ban is a rule in `rules/domain.rs`, not a
  ratchet.

`src/controller/`

Application orchestration.

- `command.rs`: user and UI commands.
- `event.rs`: events sent back to GTK.
- `state.rs`: UI-facing app state and its pure transitions (output events,
  command intent, connection updates).
  `state/tests/` (tests only) holds its tests, one file per state slice
  (`outputs`, `health`, `connection`, `topology`, `workspace`, `telemetry`,
  `audio`). `fixtures.rs` holds the helpers the other `state` child modules'
  tests also use. `event_sequence.rs` replays one OBS session through the
  reducers `ui/window.rs` calls and compares each step to a golden snapshot.
- `state/page.rs`: `Page`, the content pages the main window can show, their
  titles, and `Page::ALL`, the one ordered page list the sidebar and the
  command palette derive from.
- `state/action_context.rs`: `AppState::resolution_context`, the domain view
  of live state at the caller's `now` that operator actions resolve against.
- `state/production_scope.rs`: `ProductionScopeState` (`AppState::scope`),
  the connected endpoint, the saved endpoint and the scene collections, with
  the production scope they name. Every write recomputes the scope, so
  `AppState::workflow_scope()` lends it without allocating. Config edits go
  through `AppState::edit_config`, which keeps the saved endpoint current.
- `state/scene_inventory.rs`: `AppState::apply_scene_inventory`, the scene
  list OBS reported for the bound collection and the Previous scene it keeps.
  `scene_inventory_observed` tells an empty list OBS reported apart from one
  not read yet; a session or collection reset forgets both.
- `state/topology.rs`: `TopologyStatus` and the reducers that mark the
  bound collection's scene graph loading, ready or failed.
- `state/mixer.rs`: Mixer audio view model — request fencing, visibility and
  inspection snapshots. `state/mixer/tests.rs` (tests only) holds its tests.
- `state/show_registry.rs`: the workspace selection, which follows the
  observed connection and collection. `state/audio_presets.rs`: the preset
  run AppState owns after the editor closes. `state/bookmarks.rs`: bookmark
  admission and the sampled recording time. `state/session_reports.rs` and
  `state/report_history.rs`: report collection after each publication, and
  the desired and observed disk history.
- `dependencies.rs`: the injected config and credential ports the controller
  reads through, so it never names how they are stored.
- `event_sender.rs`: `EventSender`, the bounded, scope-aware publication into
  the GTK event queue, including `publish_refusal`.
- `lifecycle.rs`: connection identity, `SessionScope` (the spawn scope that
  session retirement cancels and joins), command cancellation and the client
  slot, with its per-mutex poison policy.
- `observations.rs`: merges transport echoes over reads that started before
  them, including the bootstrap reads.
- `app_controller.rs`: top-level command routing and small per-command task
  dispatch. It delegates session, refresh, and output lifecycles to focused
  controller components. `app_controller/tests/` (tests only) holds the
  tests that drive `AppController::handle`, one file per command family
  (`outputs`, `config`, `refresh`, `scenes`, `selection`, `session`).
- `output_controller.rs`: stream/record command guards, status refreshes,
  graceful disconnect shutdown, and the injectable output-client boundary.
- `session_controller.rs`: connection task ownership, reconnect replacement,
  graceful disconnect, and the injectable session-runner boundary.
- `workspace.rs`: session-scoped workspace reads and explicit native
  operations. `workspace/audio_commands.rs` runs audio commands: one
  single-worker queue per input audio setting, so writes for one setting
  reach OBS one at a time in send order and a newer command replaces one
  still waiting; at most `AUDIO_TASK_CAPACITY` workers run, and a cancel
  drops waiting commands without freeing a running worker's place. Its
  loopback suites sit beside it (tests only): `workspace/lifecycle_tests.rs`,
  `workspace/cancellation_tests.rs` (a cancelled or collection-invalidated
  preflight never begins its write), `workspace/audio_ordering_tests.rs`
  (audio write order, the cap across a cancel, a read keeps queued audio, a
  queued command follows a collection change)
  and `workspace/scene_activation_tests.rs` (Studio mode changes fence an
  obsolete scene click).
- `thumbnails.rs`: the single scene-still capture worker, bounded by the
  thumbnail budget and fenced by endpoint and collection.
  `thumbnails/tests.rs` (tests only) drives it against a loopback OBS.
- `runtime/budgets.rs`: the request and thumbnail deadlines and the session,
  journal, retirement and audio capacities. Components that share a limit
  import it from here.
- `runtime/single_flight.rs`: the single-worker queue behind graph refresh,
  Mixer audio reads and workspace reads. The queue runs only while its worker
  lives, and a refused spawn hands the job back so its failure is still
  published.
- `refresh_controller.rs`: OBS list/data refresh helpers and OBS
  event-stream routing. `refresh_controller/stats_poll.rs` holds the
  session-owned one-second stats/bitrate poll loop and logs a failing poll
  once, not every second.
  `refresh_controller/event_loop_tests.rs` (tests only) pins one
  characterization test per `ObsEvent` arm of `run_event_loop`. Beside it
  (tests only), over a `StatefulObs`: `ingress_tests.rs` (what each event
  refreshes, and failing closed while GTK is blocked), `graph_scan_tests.rs`
  (an invalidated scan never publishes a stale graph) and `snapshot_tests.rs`
  (audio and output snapshots never undo a newer echo).
- `test_support/` (tests only): fixtures shared by controller tests and the
  UI tests that drive the controller. `events.rs` holds `TEST_DEADLINE`,
  the bounded waits `recv_event`, `recv_matching` (async, they yield instead
  of blocking the runtime), `graph_ready` and `wait_until` (synchronous tests
  only), and `peel`, which unwraps `SessionEvent` layers.
  `deps.rs` holds the provider fakes `StaticConfigProvider`, `NoServices`
  (panics on any config or keyring access) and `NoPassword` (a keyring with
  no saved password that panics on a write), and `dependencies()` built from
  them. `state.rs` holds the default `app_state()` and the unity-gain
  `input(id)`. `output.rs` reaches AppState's stream and record slots by
  `OutputKind` (`status`, `command_error`, `set_status`, `set_pending`,
  `succeed`, `fail_with_recovery`, `fail_command`, `other`), so one test table covers
  both outputs. `loopback.rs` runs the real event loop over a `StatefulObs`
  (`pump`) and pushes Program and mute/volume echoes through it.
  `workspace.rs` builds a `WorkspaceRequest` bound to a loopback client.

`src/domain/`

Application data types that do not depend on GTK or OBS crate types.

- `appearance.rs`: the Appearance context. `appearance/theme.rs` holds
  `ThemeMode` and `ThemeId`, `appearance/language.rs` the UI `Language`,
  `appearance/motion.rs` the `MotionLevel`, `appearance/density.rs` the
  `UiDensity`, `appearance/custom_css.rs` the `CustomCssPreference`, and
  `appearance/preference.rs` the persisted `ThemePreference`. `preference`
  re-exports density and custom CSS, so those paths still resolve.
- `audio.rs`: the Audio context. `audio/input.rs` holds OBS audio input
  identity and volume state. `audio/gain.rs`: `LinearGain` and `Decibels`, the
  two scales OBS reports a level in, with the one gain-to-decibel formula;
  `VolumeDb`, the finite fader level a volume command carries; `FADER_RANGE`
  (-100 to 0 dB, never a boost) and `PRESET_RANGE` (0 to 20 linear, which a
  preset may store above 0 dB). `audio/meter.rs`: audio level readings in
  decibels, the volume meter's zone thresholds, the per-input level
  snapshot, and the meter-evidence rules: `SIGNAL_FLOOR_DB`,
  `InputLevels::has_signal`, and `InputLevelSnapshot::trusted`, whose
  `MeterEvidence` names which peaks preflight (post-fader only) and health
  (post- and pre-fader) require to be readable; `METER_SAMPLE_MAX_AGE` is how
  old a reading both may trust. `audio/meter/ballistics.rs`:
  volume meter ballistics — peak fall-off, peak hold, and the
  decibel-to-position mapping the meter is drawn against. `audio/fader.rs`:
  fader debouncing — which drag values are worth a volume command, and which
  OBS gain echoes are our own sends. `audio/mixer.rs`: Mixer
  modes, the persisted `MixerPreference` (mode, scene selection, grouping,
  and `refresh_target`, which scene a selected or pinned refresh reads),
  and `MixerAudioRequest`, the fenced per-scene audio read that
  `AppState` issues and the controller echoes back. Search text and fader
  locks are `MixerSession` in `controller/state/mixer.rs`: one app session,
  never saved, and not part of the audio model. `audio/preset.rs`: bounded
  named input snapshots; `AudioPreset::try_new` is the only way to build one.
  `audio/preset/library.rs`: `PresetLibrary` admits a preset name (exact, at
  most 80 characters) and the 64-preset cap on save, rename, delete and load.
  `audio/preset/run.rs`: `PresetPlan::review` parses a plan against the
  observed inputs; `PresetPlan::is_fresh(now)` takes the clock from its caller;
  `PresetRun` changes a step only through its transitions.
  `audio/settings.rs`: an input's advanced audio settings, its
  `AudioMonitoring` mode, and the range-checked values a control carries for
  them: `AudioSyncOffset`, `AudioBalance` and `AudioTracks`.
  `audio/command.rs`: `AudioCommand`, the audio controls an operator sends
  for one input, and `InputAudioSetting` (input plus `AudioSetting`), the
  setting a command overwrites.
- `connection/capabilities.rs`: `ObsCapability`, one OBS request a control
  needs before it is enabled, and `ObsCapabilities`, the set a connected OBS
  advertised (a `u64` bitset, empty while disconnected).
- `connection/credential.rs`: `ObsPassword`, the OBS password. Its `Debug`
  prints a placeholder and it has no `Display`; `expose()` is called only at
  the keyring, the OBS handshake and the Settings password field.
  `CredentialStore` is the one port for reading, writing and deleting a
  connection's password; the controller and the Settings editor share it.
  The port returns `CredentialError`.
- `connection/endpoint.rs`: `ObsHost` (an IP, or a DNS name kept as written,
  since its spelling is part of stored keys), `ObsEndpoint` (host and nonzero port; `Display` brackets
  IPv6), its `EndpointKey`, and `EndpointError`. `ObsHost::is_loopback`
  decides whether an OBS host keeps the plain `ws://` traffic on this machine.
  The Settings connection editor warns for any host it cannot prove local.
- `connection/id.rs`: `ConnectionId`, a saved connection's immutable
  identity, which keys its credential, its show workspaces and the live
  session. `ConnectionId::parse` mints new ones and refuses blank text;
  `legacy_default()` and `is_legacy_default()` name the migrated setup. The
  connection profile rule lives here too: `check_profile`, `check_profiles`
  and `check_profile_name` refuse an empty id, a blank name or a shared id
  (`ProfileError`), for both a saved list read from `config.json` and a
  profile about to be saved.
- `connection/obs_lists.rs`: `ProfileName` and `CollectionName`, and
  `ObsNamedList<N>`, a list of OBS names with the current one:
  `ProfileList` for OBS profiles, `CollectionList` for scene collections.
- `connection/server_info.rs`: `ConnectionInfo`, what a connected OBS
  reported about itself, bound to the session that asked.
- `connection/status.rs`: `ObsStatus`, the OBS connection status of the
  current session, which `AppState` tracks.
- `control.rs`: `ControlAction`, the native OBS control an operator sends.
  It has one variant per context, each wrapping that context's command with
  a `From` impl: `Program(ProgramCommand)`, `Output(OutputCommand)`,
  `Audio(AudioCommand)` and `Source(SourceCommand)`. `global_toggle` names
  the Studio Mode and virtual camera toggles. `control/resolution.rs` holds
  action resolution: a `ResolutionContext` of current observations and its
  `Readiness` (`Loading`, `CollectionReady` once a connected session names
  its collection, `Ready` once the show curation for it has loaded),
  `OperatorAction::resolve` (may the action run, and what does it send) and
  `OperatorAction::observe` (`ObservedActionState`, what its target is doing
  now).
- `curation.rs`: the Show curation context. `curation/show_curation.rs` holds
  `ShowCuration`, the domain aggregate for scene entries, order, rules,
  retained scenes, views and input icons, plus `SceneRegistrySnapshot` and
  `SceneMetadata`, the read-only slice Doctor and the graph page consume.
  `curation/snapshot.rs` re-exports the snapshot types. `curation/icon.rs` is the curated
  catalogue of scene and audio-source icons, as the stable keys persisted in
  the registry; `ui/presenters/icons.rs` maps each key to its Nerd Fonts icon
  name.
- `diagnostics.rs`: the Diagnostics context. `diagnostics/diagnostic.rs` holds
  Doctor finding kinds and severity, and `diagnostics/doctor.rs` the Doctor
  rules, which return unlocalized findings in a stable order;
  `diagnostics/observation.rs` holds `ObsStats` and `StreamHealth`, the OBS
  performance statistics and stream health the session poll reads, the poll's
  cadence `STATS_POLL_INTERVAL`, `STATS_SAMPLE_MAX_AGE` (five polls, the
  oldest sample health and preflight trust) and `LOW_DISK_FLOOR_MIB`.
  Free recording space on `ObsStats` is `free_disk_mib`. A `Counter` is the
  skipped-frame count (`current`) beside the frames handled (`total`).
  `diagnostics/stats_severity.rs` judges one reading as a `HealthSeverity`
  against the Stats page thresholds;
  `diagnostics/health.rs` turns recent OBS observations into sustained alerts.
  Output activity is `Activity`: unknown, idle, or active. `health/alert.rs` is the
  alert and the `StatsAlert`, `OutputAlert` and `AudioAlert` families under `AlertKind`,
  `health/sustained.rs` is one
  condition's raise and recovery hysteresis, `health/stats_alerts.rs` the
  rendering, encoding, network and disk conditions (`stats_alerts/tests.rs`,
  tests only, holds their tests), `health/output_alerts.rs`
  connection loss and unexpected output stops (`output_alerts/tests.rs`,
  tests only), `health/audio_alerts.rs`
  the selected-input rule set, scope fence and evaluation throttle
  (`audio_alerts/watch.rs` is one rule's evidence and hysteresis;
  `audio_alerts/tests.rs`, tests only, holds the checks), and `health/audio_rule.rs`
  the `AudioRule` an operator sets on an input; `diagnostics/preflight.rs` is the preflight root, with
  `preflight/plan.rs` (the saved `PreflightPlan`; `PreflightPlanDraft::validate`
  holds the editor's text caps), `preflight/report.rs`
  (`CheckStatus`, `MicrophoneChecks`, `SceneCheck` and `PreflightReport`),
  `preflight/checks.rs` (one pure function per check) and
  `preflight/review.rs` (the volatile `PreflightReview` stores the plan and
  operating read it was opened for; `evaluate` runs the checks against that
  plan, and `record_signal` keeps the recent-signal latch).
- `kernel.rs`: the shared kernel every context may use. It imports no other
  domain module, and `DOMAIN_CONTEXT_EDGES` in `architecture_tests` enforces
  that.
- `kernel/identity.rs`: OBS object identity. `ObsUuid` is an OBS uuid that is
  never empty and never nil; a stored one that is either fails to parse.
  `ObsUuid::parse` is the only place that rule lives: the OBS adapter passes
  every uuid OBS reports through it, so scenes, scene items, renamed-scene
  events and explicit action requests carry an `ObsUuid`, never text.
  `ObsRef<N>` is a name plus an optional `ObsUuid`, and `matches` never falls
  back from a known uuid to a reused name. `resolve` returns a `Resolution`
  (`Unique`, `Missing` or `Ambiguous`) over any `ObsIdentified` items, and
  `targets_distinct` checks that no two references in one configured set share
  a name or an identity. `ActionTarget` (what an operator action points at),
  `SceneRef` and `InputRef` are all still `ObsRef<String>`;
  `from_observed` builds one from any `ObsIdentified` object OBS reports now,
  such as a scene or an audio input.
  `SceneName` and `InputName` are the names OBS addresses a scene or an input
  by: distinct types that read, compare, hash and serialize as the plain
  string, so a map keyed by one is queried with a `&str`.
- `kernel/keystroke.rs`: `KeyStroke`, `KeySymbol` and `Modifiers`, the keys
  and exact modifier sets scene hotkeys, operator action bindings and
  application shortcuts are matched against.
- `kernel/label.rs`: `LabelPolicy`, how a context admits a name the operator
  types. `Trimmed` stores the text without surrounding whitespace (bookmark
  names, at most 120 characters); `Exact` refuses surrounding whitespace so a
  name round-trips (audio preset names, at most 80). Each context keeps its
  own `NAME_POLICY`.
- `kernel/observation.rs`: `fresh_within`, the one freshness rule: whether
  an observation is at most a given age, compared below the second; a
  receipt time later than now is never fresh. Each caller passes its own
  limit: the stats and meter limits above for preflight and health,
  `CONTROL_FRESHNESS` for operating controls, `PRESET_REVIEW_WINDOW` for a
  reviewed preset, and the output stop-intent window.
- `kernel/scope.rs`: `ProductionScope`, the production scope (endpoint and scene
  collection) a command or read is bound to, with its readiness rules:
  `has_collection`, `is_bound` (both parts known), `matches` and
  `matches_collection`.
- `kernel/string_enum.rs`: `string_enum!`, which declares a closed set of
  states persisted as one word from a single variant and spelling table and
  generates `ALL`, `as_str`, `Display`, `FromStr` and serde from it. The
  `default` form reads an unknown word as the default variant.
- `outputs.rs`: the Outputs context. `outputs/output.rs` holds stream and
  record status and the status a failed start or stop settles to; `outputs/output_result.rs` keeps command acknowledgements
  apart from observed output evidence; `outputs/per_output.rs` holds
  `PerOutput<T>`, one value for each `OutputKind`; `outputs/policy.rs` decides
  when an output toggle or a disconnect waits for confirmation, from the
  `OutputSafety` preferences `OutputConfig::safety` converts; `outputs/command.rs` holds
  `OutputCommand` (recording pause, split and chapters named by a
  `ChapterName`, the replay buffer and the virtual camera) and `GlobalToggle`, the controls whose state no
  inspected source scopes.
- `reporting.rs`: the Reporting context. `reporting/activity.rs` holds the
  bounded `ActivityLog`; `reporting/bookmark.rs` operator notes and their
  recording time; `reporting/observation_session.rs` the live interval a
  report and its bookmarks share; `reporting/session_report.rs` bounded
  session reports and their ids; `reporting/session_report/document.rs` the
  redacted export copy; `reporting/redaction.rs` the `Scrubber` that
  writes `[redacted]` over identifiers quoted in free text, anywhere or as
  whole tokens only; and `reporting/stats.rs` the bounded `StatsHistory`
  ring buffer of recent statistics polls backing the Stats page charts.
- `revision.rs`: the two fence counters.
  [ADR 0002](adr/0002-observation-fences-and-counters.md) gives the policy.
  `Generation` is the equality fence behind AppState's workspace epoch and
  sequence, request tokens and render keys. It wraps at `u64::MAX`.
  Requests and events carry the `Generation` itself; `get()` issues a plain
  token for a UI binding or a report, and `is_current()` checks that token
  later. `Revision` is the
  ordering fence behind the topology, active-audio and `Observations`
  revisions. It saturates at `u64::MAX`, so it never moves backwards, and
  `new()` admits the revision a controller event carries.
- `program.rs`: the Program context. `program/scene.rs` holds the scene
  inventory, `program/role.rs` local scene roles, `program/graph.rs` the scene
  dependency graph (built with `SceneGraph::from_edges` and read through
  `edges()` and `children()`), `program/policy.rs` the `GraphDependencyPolicy` that says
  which roles may nest which and classifies each graph edge against it,
  `program/deck.rs` the deck slots (`DeckSlot` is the position and its digit
  key, `SceneDeckView::visible_cards` gives the Live `DeckCard`s,
  `scene_for_slot` the scene a shortcut switches to), and
  `program/hotkey.rs` Live scene-shortcut preferences and the `LeaderTimeout`
  that keeps the leader window in the Settings range,
  with `program/hotkey/resolver.rs` the scene-shortcut resolution, including
  the leader-key state machine. `program/studio.rs` holds `StudioState`
  (Studio Mode, Program, transitions), `StudioMode` (unknown, off, or on
  with its Preview, so a Preview cannot outlive Studio Mode),
  `TransitionName`, `CurrentTransition` (the running transition and its
  editable duration, if any) and the range-checked `TransitionDuration`;
  `program/command.rs` holds `ProgramCommand`, the scene activation,
  Studio Mode and transition controls.
- `test_support.rs` (tests only): fixtures shared by domain tests and the
  layers above. `test_support/health.rs` holds healthy `stats()` and
  `stream()` samples, `feed` and `raise`, which drives a `HealthMonitor`
  into a sampled alert. `test_support/meter.rs` holds `SILENT_CHANNEL`
  and `input_levels_from_mul`, a reading stated in OBS multipliers.
  `test_support/revision.rs` holds `generation(n)`, a `Generation` advanced
  `n` times. `test_support/session_report.rs` holds
  `identifying_document()`, a report that quotes `ENDPOINT`, `HOST`,
  `CONNECTION_NAME` and `HOST_PATH` in every field that can carry them.
- `workspace.rs`: the Operating workspace context.
  `workspace/request.rs` holds the operating-view read messages:
  `WorkspaceRequest` asks the controller for a scoped OBS read,
  `WorkspaceObservation` carries what it saw, and `ThumbnailRequest` asks for
  one scene still. `workspace/operator_action.rs` holds operator actions,
  `workspace/operator_input.rs` observed operator inputs, and
  `workspace/action_shortcut.rs` action key bindings, the `ActionBindings`
  aggregate (one enabled binding per stroke; a stored shortcut still loads
  when a new one would be refused), and `RESERVED_APP_SHORTCUTS`, the
  `AppShortcut`s no binding may take.
  `workspace/source.rs` holds the source inventory (`ControlSnapshot`,
  `SourceItem` and its `SceneItemId`, `SourceDetail`, `SourceFilter` and
  its `FilterName`, media status, `InventoryReadWarning`) and
  `CONTROL_FRESHNESS`; `workspace/command.rs` holds `SourceCommand`, the
  scene item, filter, media and text controls, its `MediaAction`, and
  `MediaCursor`, the seek position checked against the media duration OBS
  reports when the seek is sent.

`src/infra/`

Infrastructure helpers. A leaf: nothing here imports another application
module, and `architecture_tests` enforces that.

- `clock.rs`: `unix_ms()`, the wall-clock timestamp, and `Now`, one reading
  of the monotonic and wall clocks. GTK entry points capture `Now` once and
  pass it to the `AppState` reducers, which never read a clock themselves.
  `Now::fixture(ms)` gives tests fixed times.
- `error.rs`: `AppError`. File and keyring failures
  stay distinct, and an OBS handshake closed with code 4009 is
  `AppError::Auth`. A failed OBS request is `AppError::Obs`, whose cause
  chain lives in `error/obs.rs` as `ObsRequestError`. The adapter is the
  only place that names `obws`. `error/storage.rs` holds `StorageError`
  (`file` plus `kind`, with the `io::ErrorKind` kept) and
  `ShowCurationLoadError`. `error/credential.rs` holds `CredentialError`.
- `i18n.rs`: the shared `LANGUAGE_LOADER` and `init`, which takes a locale
  tag (`None` for the desktop locale); callers pass `Language::locale_tag()`.
  `i18n/loader.rs` compiles every `.ftl` catalog into the binary, parses
  each on first use and formats messages, falling back to `en`.
  `i18n/negotiate.rs` reads the desktop locale (`LANGUAGE`, `LC_ALL`,
  `LC_MESSAGES`, `LANG`; C and POSIX mean English) and matches requested
  locales to catalogs with fluent-langneg. `i18n/macros.rs` defines
  `crate::fl!`. `i18n/tests.rs` checks catalog parity and negotiation;
  `i18n/plural_tests.rs` checks that count messages pick each locale's
  plural form; `i18n/sentence_case_tests.rs` checks that English titles and
  button labels use sentence case.
- `logging.rs`: tracing subscriber setup.
- `perf.rs`: opt-in `perf-trace` counters (events drained, pump batches,
  dropped meter frames, `collect_report` calls, meter tick frames, live-page
  card builds, workspace readbacks, OBS requests) and their 10 s rate log.
- `sync.rs`: `lock_or_recover`, the poison policy for ordinary `std` mutexes.
- `test_support/isolated.rs` (tests only): `isolated_test!` and
  `IsolatedTest`, the one runner that re-executes the test binary to run a
  test in its own process. The macro derives the test fn's path, and the
  parent fails unless the child reports exactly one pass, fails, or outlives
  its deadline (60 s by default). Child-only environment variables and a
  child umask are builder options.

`src/obs/`

OBS WebSocket integration.

- `connect.rs`: opens one OBS WebSocket. The socket and the handshake share
  one 15 second budget. A close code 4009 is `AppError::Auth`; every other
  failure is `AppError::Connection`.
- `error.rs`: turns a gate or OBS failure into `AppError::Obs` and keeps
  the cause, including the comment OBS attached to an API error. A non-audio
  input is recognized by status code, and that comment is read only when
  the code is ambiguous.
- `event.rs`: `ObsEventStream`, the owned event stream, and `ObsEvent`, the
  controller-facing event model that `mapper::map_event` builds from each
  OBS event.
- `audio_presets.rs`: one preset input's current mute and gain, and one
  preset step: the exact linear gain or the mute, addressed by UUID when
  OBS reported one.
- `bounded.rs`: `collect_bounded_ordered`, which runs independent reads
  together and keeps input order. Callers pass eight for item reads and
  four for a graph scan.
- `client.rs`: `ObsClient`, the cheaply cloned session handle around
  `obws::Client`: connect, disconnect and request admission. Context
  methods live beside it: `client/session_reads.rs`, `client/snapshot.rs`,
  `client/screenshots.rs` (aspect-fit size and the bounded PNG decode),
  `client/source_detail.rs`, `client/stats.rs`,
  `client/outputs.rs` and `client/control.rs`. `client/identity.rs` parses
  one target uuid and turns it into the input, scene or source id a control
  sends. `client/control.rs` matches the action and calls one family under
  `commands/` (`program`, `output`, `source`, `audio`). `client/tests.rs`
  (tests only) covers connection, bounded collection and stats;
  `client/control_tests.rs` (tests only) covers control execution, scene
  snapshots and thumbnails; `client/command_wire_tests.rs` (tests only)
  pins the request type and `requestData` every `ControlAction` arm sends,
  and fails when a command variant has no wire case.
- `mapper.rs`: the translation boundary inside the adapter. It re-exports
  the mappers the rest of `src/obs/` calls, and the module is private to
  `src/obs/`. `mapper/session.rs` turns version metadata and the profile
  and collection lists into domain values. `mapper/program.rs` turns the
  scene list, the transition list and the current transition into domain
  values. `mapper/outputs.rs` turns stream and record status into output
  status. `mapper/stats.rs` turns process counters, the configured frame
  rate and stream health into domain snapshots. `mapper/audio.rs` turns
  volume-meter multipliers into decibel readings and maps monitor type both
  ways. `mapper/sources.rs` turns filters, media state and media status into
  domain values, maps a media action onto the protocol, places a seek on a
  reported duration, and names the text and media source kinds the adapter
  may edit or read. `mapper/event.rs` turns one OBS event
  into an `ObsEvent`. `mapper/capabilities.rs` maps each `ObsCapability` to
  its `requestType` and keeps the advertised ones; requests no control
  checks are dropped. `mapper/event_tests.rs` (tests only) decodes one wire
  frame for every event `map_event` names and asserts the `ObsEvent` it
  becomes. `mapper/tests.rs` covers the response mappers.
- `audio.rs`, `sources.rs`, `operator_inputs.rs`, `requests.rs`: audio
  reads, source and graph traversal, operator property reads, and request
  admission. Scene audio takes a `SceneAudioFilter`; an empty list keeps
  every enabled input. A scene-audio walk and a source-path walk each keep
  the container still to list in a named visit, not a tuple. Each keeps
  its mock-wire tests in `<module>/tests.rs` (tests only).
- `scene_activation.rs`: scene clicks resolved against the authoritative
  Studio mode, failing closed when it is unknown. `scene_activation/tests.rs`
  (tests only) holds its tests.
- `testing/client_ext.rs` (tests only): `ObsClientTestExt`, the client calls
  that exist only for tests.
- `testing/wire.rs` (tests only): loopback OBS WebSocket handshake, request,
  response and event frames, the `GetVersion` payload, and input, scene and
  scene-item rows.
- `testing/scripted.rs` (tests only): `ScriptedObs`, a loopback OBS that
  answers from a script (strict order or by `requestType`) and counts requests
  per type. A request off the script gets an error reply, and the returned
  `MockServer` fails the test with that mismatch: `finish()` also fails on
  script steps never requested, and a drop reports a mismatch already seen.
  `MockServer::push` sends OBS event frames; `connect_with_events` also
  returns the client's event stream.
- `testing/stateful.rs` (tests only): `StatefulObs`, a two-scene loopback OBS
  whose replies follow the events a test emits. Tests drive it with typed
  `Request`, `Event`, `Scene` and `When` values: hold replies until released,
  refuse requests, and read back what arrived, with its request data, in a
  `RequestLog` (`stateful/request_log.rs`). Controller tests use it so the
  wire JSON stays in `src/obs/`.

No module outside `src/obs/` imports `obws`; `only_the_obs_adapter_imports_obws`
fails the tests if one does.

`src/presentation/`

Localized labels for domain values. Depends on `src/domain/`,
`infra::i18n` and `infra::error`. The domain, storage and the OBS adapter
must not import it. Callers import the `LocalizedLabel` trait (in `mod.rs`)
to call `value.label()`. `error.rs` turns `AppError::Obs` into the sentence
an operator reads.

- `appearance.rs`: the Settings language picker names (autonyms, plus the
  localized system-default entry).
- `audio.rs`: Audio context labels: `AudioSourceScope`, `MixerGrouping`,
  `MixerMode` and its Mixer page description, meter channel names,
  `PresetPhase`, the audio preset outcome line, and the preset activity line
  the controller logs.
- `curation.rs`: Show curation labels: the icon picker names, and the
  inventory favorite-and-tags line.
- `diagnostics.rs`: the Doctor row (`Diagnostic`: scene, message, suggestion
  and row title), `DiagnosticSeverity` group titles, the plural-aware
  Doctor count labels, and the health alert titles and phases.
- `hotkey.rs`: `SceneHotkeyStyle` and `LeaderKey` labels, the scene card's
  shortcut badge and shortcut label, and the Live scene-grid hint.
- `operating.rs`: Operating workspace labels: inventory read warnings
  (`InventoryReadWarning`), `MediaState` and `ObservedActionState`.
- `outputs.rs`: `OutputKind`, `OutputRunState`, `OutputResultKind` and
  `OutputResultStatus` labels.
- `program.rs`: `SceneRole` labels, the unassigned-role label, the
  Inventory role descriptions, and the graph `EdgeStatus` labels and
  tooltips.
- `reporting.rs`: `ActivityOrigin`, `ReportEndReason` and `HealthPhase`
  labels, and the session-report event lines.
- `session.rs`: `ObsStatus` labels, which the controller also writes into the
  activity log and session reports.
- `tests.rs`: label completeness: every variant of each labelled enum gets a
  resolved, non-empty English label distinct from its siblings.
- `time.rs`: media, elapsed and bookmark clocks, and UTC timestamps, with
  no GTK dependency.

`src/storage/`

Persistence and local machine integration.

- `error.rs`: names the `StoreFile` on a filesystem or JSON failure, which
  `infra` cannot, and `is_busy` for a lock held by another SceneDeck process.
  Show-curation load failures are `ShowCurationLoadError`.
- `config.rs`: JSON config load, save, defaults, and migrations.
  `config/model.rs` holds the stored values, `config/load.rs` the read and
  the startup repair, `config/migrate.rs` the version steps, and
  `config/save.rs` the locked replace. `config/appearance_dto.rs` holds the
  on-disk appearance value, including the legacy custom CSS path.
  `config/connections.rs` holds saved endpoints and `config/preflight.rs`
  the readiness plans.
  `config/tests/` (tests only) holds its tests: `startup.rs` (the startup
  read and the repairs only startup performs) and `mod.rs` (everything else).
- `atomic.rs`: crash-safe whole-file replacement through a unique sibling
  temporary, flushed and renamed over the target.
- `small_file.rs`: bounded reads of regular files only, checked on the
  opened inode, with the per-store size limits.
- `show_workspaces.rs`: `show-workspaces.json`, the show curation for each
  saved connection, endpoint and scene collection, and the one-time adoption
  of the legacy registry. `show_workspaces/target.rs` names the destination,
  `show_workspaces/store.rs` the saved entries and the cap,
  `show_workspaces/recency.rs` the reads one store has not written yet, and
  `show_workspaces/file.rs` the bytes on disk. `show_workspaces/tests.rs`
  (tests only) holds the store tests.
- `bookmarks.rs`, `report_history.rs`, `report_export.rs`: the bookmark file,
  the optional session history (with conflict detection before each write),
  and explicit report exports.
- `store.rs`: the shared lock, read, verify, encode, cap and replace used by
  config, the legacy registry, bookmarks, session history and a show-workspace
  save. A show-workspace create that may write nothing still locks in
  `show_workspaces` and replaces through the same cap check.
- `lock.rs`: the inter-process store lock. Every store write holds it on a
  sibling `<stem>.lock` and fails at once as Busy when another process holds
  it.
- `registry.rs`: in-memory edits of show curation, re-exporting the pieces
  below. `registry/dto.rs` is `SceneRegistry` (`SceneRegistryDto`), the serde
  form. `registry/convert.rs` maps that form to `ShowCuration` and back,
  without bindings, pins, audio alerts or presets. `registry/file.rs` reads
  and writes the legacy `registry.json` and a YAML export. `registry/rules.rs`
  turns stored role keys into the graph policy by delegating to `ShowCuration`.
  `registry/decks.rs` holds the named scene views, `registry/identity.rs`
  the scene-name reconciliation within one connection and collection.
  `registry/tests/` (tests only) holds its tests: `curation.rs` (in-memory
  edits), `persistence.rs` (JSON and YAML files) and `snapshot.rs` (the
  domain snapshot and the golden fixtures).
- `registry/import.rs`: limits on a YAML registry import: a tighter parser
  budget (aliases, anchors, nodes, merge keys) and per-collection count and
  length caps, checked before anything is written.
- `schema_version.rs`: reads a JSON file's `version` and refuses to write
  over a file from a newer build.
- `secret/`: `KeyringCredentialStore` for Secret Service, a private
  `credentials.json` fallback, and `ResilientCredentialStore`, the production
  `CredentialStore`.
- `xdg.rs`: XDG config path resolution.
- `test_support.rs` (tests only): `TempDir`, a scratch directory removed
  with its contents on drop.
- `golden.rs` and `fixtures/` (tests only): checked-in wire fixtures for
  every persisted file, the `json_round_trip` and `yaml_round_trip` helpers
  the per-format tests call, and `enum-spellings.json`, which pins the
  persisted spelling of every enum variant. `report-export.csv` pins every
  row of the CSV report export; `report_export/csv_golden_tests.rs`
  builds the report that fills every column.

`src/ui/`

GTK and libadwaita UI.

- `window.rs`: main shell, page orchestration, and event application.
  `window/refresh_plan.rs` names the page refreshers each event runs, a
  pure function of the event; `window/refresh_plan/tests.rs` (tests only)
  lists every `AppEvent` variant in a headless table.
  `window/tests/` (tests only) holds its tests, one file per scenario
  family (`outputs`, `scene_catalog`, `workspace`, `feedback`,
  `page_redraw`, `refresh_plan` for which page refreshers `apply_event`
  runs on a display, `assembled_window`, and `render` for mapped-window layout
  checks).
- `sidebar.rs`: sidebar controls and header selectors. `sidebar/tests.rs`
  (tests only) holds its tests.
- `hotkeys.rs`: window-level Live scene shortcut handling.
- `navigation.rs`: `NavigationContext`, the handle every page builder gets:
  `switch_to_page`, `dispatch` (dropped once the callback's session or
  collection is gone), the scope bindings (`scoped`/`is_current` for the OBS
  session and collection, `registry_scoped`/`registry_is_current` for the
  show workspace), the `read`/`update` borrow boundary for `AppState`, and
  the desktop portal shortcut manager.
- `event_pump.rs`: the application-lifetime 50 ms timer that drains up to
  128 controller events per tick into `window::apply_event`, then runs the
  health tick. It outlives a closed shell while a detached Stats window is
  open.
- `event_reconciliation.rs`: operating-view reconciliation for workspace
  events, without widget ownership; shell effects follow the state
  publication.
- `workspace.rs`: the GTK-side commands that start operating reads and
  operator actions (`refresh`, `inspect_scene`, `inspect_input`, `act`,
  `act_identified`, `save_text`).
- `markup.rs`: the Pango markup boundary: `escape` and the only
  constructors for toasts (`plain_toast`), preferences rows (`plain_*_row`)
  and preferences groups (`literal_group` and its siblings), so OBS and
  network text shows as typed.
- `actions.rs`: app-level actions; each accelerator is derived from its
  domain `AppShortcut`.
- `background_io.rs`: runs blocking work off the GTK thread and hands each
  result back to a GTK callback. One-off jobs (keyring reads, CSS files, YAML
  parsing) get their own thread; whole-file writes go through one FIFO
  `SerialLane` per store (`Config`, `Registry`, `Bookmarks`,
  `ReportExports`, `ReportHistory`, `Secret`), so an older snapshot never
  lands after a newer one. Config snapshots coalesce to one running and one
  waiting write. It also keeps the durability evidence: `record_failure`
  tickets for returned save errors and worker panics, and `flush_pending`,
  the Close/Quit barrier that waits for every admitted job and fails while
  an unresolved failure remains. `background_io/tests.rs` (tests only) holds
  its tests.
- `persist.rs`: saves local state from GTK callbacks: take the borrow, edit
  the cached snapshot, clone it, and release the borrow before the write
  starts. It keeps the registry write journal, the import gate and
  `retry_all_durable_writes`, the close dialog's Retry. Children:
  `persist/config.rs` (config snapshot saves) and `persist/registry_scope.rs`
  (show workspace selection and the eviction notice). `persist/tests.rs`
  (tests only) holds its tests.
- Operator tools, most of them windows that redraw from `AppState` on a
  timer (see [UI state updates](ui-state-updates.md#refresh-sources)):
  `command_palette.rs` (Ctrl+K commands, checked again when run),
  `action_catalog.rs` (operator actions and navigation targets with their
  observed state, no widgets of its own), `action_shortcuts.rs` (action key
  bindings and their editor), `operator_picker.rs` (action target selection
  with temporary source inspection), `quick_actions.rs` (Live pins),
  `audio_presets.rs` (preset capture and review), `preflight.rs` (readiness
  review, editor in `preflight/editor.rs`), `health_alerts.rs` (the
  cross-page health summary and incident details, audio rule editor in
  `health_alerts/audio_editor.rs`), `bookmarks.rs` (bookmarks and their
  ordered saves), `session_reports.rs` (report review and exports, refreshed
  only when asked) and `report_history.rs` (optional session history
  checkpoints and retry).
- `previews.rs`: the visible-only scene still cache and the widget adapter.
  `previews/scheduler.rs` decides which card is due and does not name GTK.
  `previews/scheduler_tests.rs` (tests only) is the native scheduler fixture.
- `global_shortcuts.rs`: the window-scoped desktop portal shortcut session;
  `global_shortcuts/portal.rs` is the GIO D-Bus adapter.
- `theme.rs`: built-in theme families and user CSS loading.
- `pages/`: Live, Sources, Stats, Mixer, Graph, Inventory, Doctor, Settings
  and Help pages. Live, Stats, Mixer, Inventory and Settings keep their
  suites in `<page>/tests.rs` (tests only); Doctor, Graph and Help keep
  short inline suites, and Sources has none of its own (the Sources
  inspector's tests are in `widgets/operating_panel/tests.rs`). Beside the
  main suites: `inventory/reconcile_tests.rs` (when a refresh patches the
  page instead of rebuilding it) and `mixer/layout_tests.rs`.
  `mixer/scene_row.rs` builds the Mixer scene dropdown. Settings children:
  `settings/connections.rs` (saved connections and credential editing, with
  an inline suite) and its `connections/password_writes.rs` (ordered Secret
  Service writes, with an inline suite), and `settings/startup_notices.rs`
  (load problems shown once at startup).
- `presenters/`: text formatters, icon names and style classes for domain
  values; `output_status` renders the stream and record labels and elapsed
  time; `save_error` renders the detail of a failed local save, including a
  save refused by another SceneDeck process; `audio` renders a fader level's
  dB readout, an audio source scope's class and the notice shown until the
  active scene's audio is ready; `diagnostics` words each Doctor finding;
  `diagnostics` and `graph`
  give a Doctor severity and a graph edge status their icon and class, and
  `graph` words the notice shown while the scene topology is not ready;
  `connection` maps a connection status to its CSS class and
  lists every such class; `icons` names the Nerd Fonts glyph for each
  curated icon key and the placeholder; `page` gives each page its stack child name and
  sidebar icon; `stats_chart` places an activity marker on the Stats page
  charts' sample axis, refusing a gap longer than five polls at the cadence it
  is given.
- `widgets/`: reusable scene and audio cards, the volume meter, the icon
  chooser, the bottom status bar, `status_page` (the only status page
  constructor; it escapes the description), and the
  cairo chart/gauge renderers used by Stats. The Sources inspector
  (`operating_panel.rs`) builds its media timing in
  `operating_panel/media_progress.rs` and its monitoring, sync, balance and
  track editors in `operating_panel/advanced_audio.rs`. The audio card builds
  its `+1 dB`, reset and `-1 dB` buttons in `audio_card/fine_controls.rs`.
  `operating_panel/tests.rs` and
  `audio_card/tests.rs` (tests only) hold those widgets' tests.
- `test_support.rs` (tests only): the `native_test!` runner that runs each
  native GTK test in its own process through `infra::isolated_test!`, the shared
  `navigation()` fixture, main-loop `pump` helpers, and the widget lookups
  `find_where`, `find_named` and `expect_named`.

## Assets and Resources

`assets/scenedeck.css` is loaded by the UI at startup. `assets/` also holds
the one app icon source, `io.scenedeck.app.svg`: packaging installs it and the
GResource embeds it. The site keeps a byte-identical copy in
`site/assets/icon.svg`, checked by `tools/tests/test_packaging_builds.py`. The
README logo lives in `docs/`.

`resources/scenedeck.gresource.xml` declares embedded GTK resources, resolved
against `assets/`. `build.rs` runs `glib-compile-resources`, and Cargo reruns it
when the manifest or any file it lists changes. The build fails when
`xml-stripblanks` is requested and `xmllint` is missing, so the embedded bytes
never depend on the host.

## Local Data Files

The main config file is:

```text
$XDG_CONFIG_HOME/scenedeck/config.json
```

or:

```text
$HOME/.config/scenedeck/config.json
```

Connected scene curation is stored in
`$XDG_CONFIG_HOME/scenedeck/show-workspaces.json`, keyed by saved connection,
endpoint and scene collection. It keeps the 64 most recently used workspaces
and names any it evicts in a notification. Legacy `registry.json` is retained
and adopted once into the original setup. The scoped registry includes scene metadata, deck
views, action bindings, quick actions, preflight rules, audio-health selections
and audio presets.

Bookmarks live in `$XDG_CONFIG_HOME/scenedeck/bookmarks.json`. Optional bounded
session history lives in `$XDG_STATE_HOME/scenedeck/session-history.json` (normally
`~/.local/state/scenedeck/session-history.json`). These files do not include OBS
passwords. Each connection's password lives in Secret Service when it is
running, otherwise in private `credentials.json`. See
[configuration](configuration.md) for schema, migration and persistence rules.

The newer feature modules follow the same boundaries:
`domain::diagnostics::{health, preflight}`, `domain::audio::preset`,
`domain::reporting::session_report`,
`domain::workspace::{action_shortcut, operator_action}` and
`domain::control::resolution` define rules/evidence;
`controller/state/` owns live state and reports;
`controller/workspace/audio_presets.rs` owns scoped sequential writes; storage
modules own files. Palette, shortcut, preflight, health, preset and report UI
modules use NavigationContext. `ui/global_shortcuts/portal.rs` is an asynchronous
GIO desktop-portal adapter and never talks to OBS directly.
