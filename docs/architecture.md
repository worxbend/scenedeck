# Architecture Overview

SceneDeck separates GTK UI code, command orchestration, OBS WebSocket access,
domain models, and local storage.

[ADR 0001](adr/0001-bounded-contexts.md) records the bounded contexts these
layers are being reorganized around, and the dependency rules between them.
[The ubiquitous language](ubiquitous-language.md) gives one term per concept;
use it for new names.

## Runtime Model

`src/app.rs` creates a Tokio runtime before the GTK application starts. The
runtime handle is passed into the controller so OBS work can run asynchronously
while GTK remains responsive.

The runtime outlives the GTK main loop:

```text
main()
  -> logging::init()
  -> perf::start_reporter()   (perf-trace builds only)
  -> scenedeck::run()
     -> create Tokio runtime
     -> create adw::Application
     -> build window on activate
     -> app.run()
     -> drop runtime
```

## State Ownership

`AppState` lives on the GTK thread in `Rc<RefCell<AppState>>`. It is the UI
source of truth for:

- Current page.
- Theme mode.
- OBS connection status.
- Scene inventory and graph.
- OBS profiles and scene collections.
- Stream and record status.
- Active audio inputs.
- Scoped operating observations, selected source details and freshness.
- Session activity, bounded output evidence and session-scoped scene thumbnails.
- One-shot startup notices for config and registry load problems.

GTK widgets are updated from events in `src/ui/window.rs`. Doctor diagnostics
are derived from the current inventory, registry snapshot, and graph whenever
the Doctor page is rebuilt. Doctor contains structural diagnostics; retired
setup-expectation checks are not part of the current page. See
[OBS operating workspace](obs-operating-workspace.md).

## Command Flow

User actions dispatch executable `AppCommand` values through
`NavigationContext`. Commands that are purely local UI decisions are not kept
as placeholder controller variants.

```text
GTK signal
  -> NavigationContext::dispatch(AppCommand)
     (dropped when the callback's bound session or collection is gone)
  -> AppController::handle(command)
  -> optional Tokio task
  -> ObsClient request
  -> AppEvent sent through std::sync::mpsc
  -> GTK polling timer applies event
```

`SwitchPrimaryScene` takes a local detour inside `dispatch`. It waits until
the show curation is Ready, then reads the operating view's Studio Mode
observation. While that observation is trusted, the activation goes through
`ui::workspace::act`. Otherwise the click sends nothing and, unless a read or
mutation is already running, starts an operating read through
`ui::workspace::refresh`. `Connect`, `Disconnect` and a scene-collection
switch also stop the desktop portal shortcut session before the controller
sees them.

`NavigationContext` is the one handle every page builder gets. Besides
`switch_to_page` and `dispatch`, it binds callbacks to what was on screen
when they were built (`scoped` and `is_current` for the OBS session and
collection, `registry_scoped` and `registry_is_current` for the show
workspace), owns the desktop portal shortcut manager, and offers `read` and
`update` as the borrow boundary for `AppState`. A closure passed to `read` or
`update` must not call `dispatch`, a persist function or another page's
refresher: each of those borrows `AppState` again. `rules/ui.rs` keeps pages
and widgets from naming `AppController`, so `dispatch` is their only way to
the controller. The window also asks it, through `accepts_session_event`,
whether a session event still belongs to the controller's current scope.

Live scene shortcuts join this same path rather than bypassing it. A
window-level `EventControllerKey` runs in the capture phase, so bare digits and
the leader key are seen before a focused widget consumes them. It translates the
GDK key event into a `domain::kernel::keystroke::KeyStroke`, asks
`domain::program::hotkey::resolver::SceneHotkeyResolver` what the stroke means, and
dispatches the resulting `AppCommand::SwitchPrimaryScene`. The resolver holds
the leader-armed state and takes the current `Instant` as an argument, which
keeps every timing rule testable without GTK or a real clock. Configuration is
read from `AppState` per key press, so a change in Settings applies to the very
next stroke.

Volume meters run the other way round. OBS reports every active input's levels
about twenty times a second, which is far more traffic than the widget tree
should carry, and every frame of it is disposable. The session event loop
therefore *tries* to send `AppEvent::InputLevelsUpdated` and drops it when the
channel is full rather than blocking every other OBS event behind it; the window
stores the reading in `AppState` and rebuilds nothing. Each meter widget then
pulls its own input's row on the frames it draws, advancing the fall-off from
`domain::audio::meter::ballistics` with the frame clock's own timestamp. A snapshot
sequence number tells a widget whether it has already consumed what it is
looking at, which is what lets an input that stopped reporting decay to silence
instead of freezing.

The application-owned GTK event pump polls the receiver every 50 ms, so state
reconciliation and widget mutation stay on the main thread. Closing the shell
removes its widget subscribers but leaves telemetry and disconnect observations
live for a surviving Stats pop-out. Last-window removal or shutdown releases the
pump. The widgets needed by event application are grouped in an `EventUiContext`,
keeping the event adapter's dependency boundary explicit as the window grows.
`ui::window::apply_event` matches every `AppEvent`. Output events go to the
focused `apply_output_event`; connection, scene, audio, graph, diagnostic and
statistics events are applied in `apply_event`'s own arms. Which page
refreshers an event runs comes from `ui/window/refresh_plan.rs`, a pure function of the event; only the page on
screen refreshes, plus an open stats pop-out when the plan reaches it. Transport ingress advances mutation/topology fences
before GTK publication, using a 64-item handoff plus one selected publication;
overflow retires the connection and reports incomplete evidence instead of
stalling safety invalidation or growing the queue. Workspace state reconciliation lives separately in
`ui::event_reconciliation`; shell effects follow accepted state publication.
Operator actions share the workspace's complete input identity catalog. Enabled
bindings and scoped action pickers contribute deduplicated media/filter read
requirements, separate from Sources selection and drafts. The OBS adapter retains
per-property failures; `domain::control::resolution` resolves actions only
against current identity, capability and freshness, over the `ResolutionContext`
that `AppState::resolution_context` builds, and `ui::action_catalog` only words
and dispatches the result. Temporary picker leases retire on close or scope change,
and an inspection selected during an existing read leaves the workspace dirty for
a subsequent read. None of these refreshes queue a later mutation. Live pins use
the same catalog and property-read requirements. Their buttons and menus survive
ordinary observations, while changed pin lists or scope ownership rebuild the
strip. Mute echoes update pin state directly without invalidating unrelated
controls. The bounded audio-echo journal also merges newer mute/volume events over
workspace readbacks; lost journal coverage leaves audio unknown without discarding
unrelated media, scene or output observations.
Doctor similarly separates pure typed findings from localized presentation:
`domain::diagnostics::doctor::evaluate` returns unlocalized findings, and
`ui::presenters::diagnostics::format_finding` words them after their stable
sort.

## OBS Session Lifecycle

`AppController` owns the active OBS session task. Reconnect aborts the previous
session, clears the shared client slot, and starts a new connection task.

The active OBS client is stored as:

```text
Arc<Mutex<Option<ObsClient>>>
```

The mutex is only held long enough to clone the cheap `ObsClient` handle. It
must not be held across `.await`.

The slot is locked through `infra::sync::lock_or_recover`, and new code locks
every ordinary `std` mutex the same way. A poisoned lock logs an error and
returns the guard, so a past panic cannot turn into a silent "no client" or a
skipped write. `controller/lifecycle.rs` documents its own per-mutex policy.

The refresh, Mixer and workspace queues share `controller::runtime::single_flight`:
one worker per queue drains only the newest job. The queue counts as running
only while that worker lives, so a worker that session retirement aborts
mid-job frees the queue for the next request. Spawning the worker through the
session scope is the only activity check. When a retired scope refuses the
spawn, the queue hands the job back and the controller publishes its failure,
so a request never stays loading until the next reconnect.

Deadlines and capacities that bound controller work (the OBS request budget,
the thumbnail budget, and the journal, retirement and task capacities) live in
`controller::runtime::budgets`, so every component that shares a limit reads
the same constant.

Configuration and Secret Service reads needed for connection and OBS refreshes
run on Tokio's blocking pool rather than the GTK thread. After connection:

1. obws checks the OBS Studio (30.2 or newer), obs-websocket (5.5 or newer) and
   RPC versions during connect, and refuses an older server.
2. It publishes the client into the shared slot.
3. It refreshes profiles and scene collections.
4. It refreshes stream and record status.
5. It refreshes scene inventory, graph, and active scene audio.
6. It enters the OBS event loop.

Independent per-item and per-input reads (scene-item enabled state, audio state
and operator input properties) run eight at a time while preserving OBS list
order. This avoids serial request chains on large collections without flooding
OBS or making error ordering nondeterministic. A graph scan lists four scenes
or groups at a time, one nesting level at a time, and keeps each scene's
children in OBS item order.

The session task also owns a one-second statistics poll, raced against the OBS
event loop with `tokio::select!`. obs-websocket has no push event for `GetStats`
or `GetStreamStatus`, so live telemetry must be polled. Those two requests run
together. Configured frame rate is cached for 30 seconds and dropped when the
profile or scene collection changes. Running the poll inside the session —
rather than from a GTK timer tied to a page — means the status bar and the
Stats page history stay current no matter which page is visible, and the poll
is torn down with the session on disconnect or reconnect.

On disconnect or event-stream end, the client slot is cleared and a
`Disconnected` event is sent.

## Boundaries

`src/architecture_tests/` enforces these boundaries on every `cargo test`.
Its scanner resolves `self::` and `super::` paths to the `crate::` path they
name before it matches them, so a relative path meets the same rules.
`rules/layers.rs` holds the dependency directions in one table,
`LAYER_RULES`: one row per top-level module lists the layers it may import
and whether it may use GTK, and every other layer is refused. The domain is
innermost and names only `infra::error` and the `infra::clock::Now` type,
which it takes as a value and never captures; storage and the
OBS adapter see only the domain and `infra` (storage also reads
`app_info`); `infra` is a leaf that imports no application module (so
`i18n::init` takes a locale tag, not a domain `Language`).
`src/presentation/` sees only the domain, `infra::i18n` and `infra::error`, and
no layer under it imports it. The controller may not name the UI, the UI may
not name the OBS adapter or `app`, and only `app` and `ui` use GTK. A new
top-level module fails until it has a row. Inside the domain,
`rules/domain.rs` holds the context map, `DOMAIN_CONTEXT_EDGES`: one row
per module under `src/domain/` lists the domain modules it may import, the
shared kernel (`kernel`, `revision`) imports none, a module without a row
fails, and the table must stay acyclic. Its `domain_has_no_presentation`
rule bans translated text and styling tokens under `src/domain/`
(see `src/presentation/` below). That ban is a rule held at zero, not a
ratchet: no file may hold a match, and there is no ceiling to lower.
`the_domain_declares_no_bare_pub` is held at zero the same way: a domain
item is `pub(crate)` when another module names it and private otherwise,
macro bodies and test modules included, as ADR 0001 decides.
`domain_measures_freshness_only_through_the_kernel_rule` keeps
`kernel::observation::fresh_within` the one freshness rule: under
`src/domain/` only `kernel/observation.rs` may call `checked_duration_since`
and only the audio alerts' re-evaluation throttle may call
`saturating_duration_since`, each held to a ratchet ceiling of one.
`rules/test_layout.rs` reads test files too: tests modules stay private, no module is mounted with `#[path]`, and a
suite takes shared fixtures from its layer's `test_support` module, not from
another module's tests (the suites that still do are held to a ratchet).
Only `infra/test_support/isolated.rs` names `current_exe`: a test that needs
its own process goes through `isolated_test!`, which derives its path and
demands exactly one pass.
`rules/concurrency.rs` keeps controller work on the session scope: a raw
Tokio spawn (`tokio::spawn`, or `spawn` with one argument on a runtime
handle) is allowed only in the task owners, `lifecycle.rs` (the scope
itself), `session_controller.rs` (the tasks that create, replace and retire
scopes) and `event_sender.rs` (refusals, which must outlive a retired scope),
at their exact counts; `app_controller.rs` and `thumbnails.rs` hold one
unscoped spawn each, a ratchet that only falls. No layer outside the
controller spawns a Tokio task, only `app.rs`, `ui/background_io.rs` and
`infra/perf.rs` start OS threads, and no module outside a controller names
the modules under `controller/<name>/`. Clippy's `await_holding_lock` is
denied in `Cargo.toml`, so a `std` mutex guard held across `.await` fails
`cargo clippy`. `rules/state.rs` keeps
`src/controller/state` free of clock reads: GTK entry points capture one
`infra::clock::Now` (the event pump once per event) and pass it to the
reducers, so every record one event writes carries the same time and reducer
tests pass fixed times. An `elapsed()` call reads the clock too, so the
rule bans it the same way: the operating-view queries such as `can_control`
take the caller's `now`. `ratchets.rs` holds counts that may
only fall: production lines per file, lines per production function (80
for an unlisted one, from the signature to the closing brace, keyed
`file::name` such as `ui/window.rs::apply_event`), lines per test file (600
for an unlisted one), lines of inline test modules per production file (200
for an unlisted one), raw `AppState` borrows and `thread_local!` in the UI,
and `PANIC_SITES`, the production lines per
file that call `unwrap`/`expect` or a raw `lock()` (a file without a row may
hold none). Text ratchets ignore whitespace, so a borrow that rustfmt splits
over lines still counts. Every ceiling equals its count: a count below its
ceiling fails until the ceiling is lowered in the same change. A row fails
until it is removed when its file or function is gone or renamed, when an
earlier row holds its key, or when its key names two functions. Never raise
a ceiling. `fluent.rs` checks every `fl!` call against the catalogs under
`i18n/`: the message exists in English, and the call passes exactly the
variables the message reads in each locale that defines it. In reverse, every
English message is named by a `fl!` call or reached through the references of
a message a call names.

`src/obs/` is the only boundary that imports `obws`. OBS response types are
mapped to domain types before crossing into the controller or UI. `ObsClient`
in `obs/client.rs` is the session handle (connect, retirement, request
admission). Context reads are inherent impls under `obs/client/`.
`obs/client/control.rs` dispatches a control to one family under
`obs/commands/`, and `obs/client/identity.rs` chooses the OBS id: a parsed
target uuid, otherwise the name. `obs/bounded.rs` collects independent
requests in input order. `obs/mapper.rs` is private to the adapter and
re-exports one translation module per context under `obs/mapper/`. The requests
OBS advertises cross as `domain::connection::capabilities::ObsCapabilities`,
built once per session by `obs/mapper/capabilities.rs`; controls ask it
whether OBS accepts the request they send. `rules/obs_boundary.rs` keeps OBS
request names out of every string literal outside `src/obs/`. It also keeps
`obs::mapper` private to the adapter, refuses an `obws` type on any
signature visible outside `src/obs/`, and requires a `Result` error on those
signatures to be `AppError` or `ObsRequestError`.

`src/controller/` owns orchestration. It translates commands into async work and
events into GTK-side updates. Runtime dependencies such as config loading and
OBS password retrieval are injected through `controller::dependencies`; the
default production adapters still use local storage and the password store.
Passwords have one port, `domain::connection::credential::CredentialStore`.
`storage::secret::KeyringCredentialStore` talks to Secret Service.
`ResilientCredentialStore` is what production builds: it uses the keyring
when the service answers, and a private unencrypted file when the service
cannot start. The port returns `CredentialError`;
`ControllerDependencies::obs_password` and the Settings editor wrap that as
`AppError`. The window
hands the controller's store to the Settings page builder, so the editor
writes the password that Connect reads.
The password travels as `domain::connection::credential::ObsPassword`, whose
`Debug` is redacted, from the keyring to the OBS handshake. Its text is read
only by `storage::secret`, `obs::connect` and the Settings password field, and
never inside a formatting, logging, panic or `fl!` macro; `rules/security.rs`
checks both. The same file keeps file writes inside `src/storage/` and file
content reads inside `storage::small_file`, which refuses symlinks and special
files and caps the bytes read.
Password retrieval takes the selected immutable `ConnectionId` from the same
configuration snapshot used for its endpoint. `ObsClient::connect` takes that
ID with the endpoint, and `obs::mapper::map_version` builds the session's
`ConnectionInfo` from both in one step, so no placeholder identity exists and
later Settings selections cannot change the identity of an already connected
session.
`domain::connection::endpoint::ObsEndpoint` is the only place that spells an
endpoint as `host:port`: `ObsClient::connect` takes one, and its `key()` is the
endpoint identity in show workspace keys, the legacy registry owner and
production scopes. The controller parses the saved host and port before it
reads the keyring and refuses a connect to text that is not an endpoint.
`domain::connection::endpoint::ObsHost::is_loopback` decides whether a saved
host keeps the plain `ws://` traffic on this machine; the Settings connection
editor warns while the saved host is not loopback.
Stream and recording command guards, status refreshes, fake-client injection,
and graceful shutdown are isolated in `controller::output_controller` rather
than growing the main application controller.
OBS connect/reconnect/disconnect task ownership lives in
`controller::session_controller`, behind an injectable session-runner boundary.
Protocol refresh helpers and the OBS event stream live in
`controller::refresh_controller`. Fake session-runner tests cover connect,
reconnect, and disconnect lifecycle event sequences without a running OBS.

`src/domain/` contains stable app concepts such as scenes, roles, audio inputs,
output status, graph, diagnostics, registry snapshots, graph dependency
policies, appearance preferences, and OBS named lists. Each bounded context
([ADR 0001](adr/0001-bounded-contexts.md)) is a child directory:
`domain/program/` (scenes, roles, the scene graph, its dependency policy,
deck slots, scene hotkeys), `domain/audio/`, `domain/outputs/`, `domain/workspace/` (the
operating workspace), `domain/curation/` (show curation),
`domain/diagnostics/`, `domain/reporting/` and `domain/appearance/`.
`domain/kernel/` (OBS identity, key strokes, production scope, operator label policies,
observation freshness, the string-enum serde macro) and `domain/revision.rs` are the shared kernel.
Session concepts sit in `domain/connection/`, and
`domain/control.rs` holds the cross-context `ControlAction`, one variant
per context wrapping that context's command enum, and `domain/control/resolution.rs`
resolves operator actions into it. `domain/mod.rs` declares
only these modules.

`src/presentation/` holds the localized labels of domain values, behind the
`LocalizedLabel` trait. The controller writes some of them into the activity
log and session reports, and the controller may not import `src/ui/`, so the
labels live in this GTK-free layer instead of a UI presenter. No domain type
formats, styles or picks an icon for itself: CSS classes and icon names live
in `src/ui/presenters/`, and `domain_has_no_presentation` bans `fl!(`,
`LANGUAGE_LOADER`, `css_class` and `-symbolic` under `src/domain/`.
`presentation::error::user_message` words an `AppError`.
`presentation::config_notice` words a config startup notice. Storage and
`infra` do not call `fl!` or name `LANGUAGE_LOADER`;
`storage_and_infra_return_values_not_text` holds that at zero.
`infra::i18n` is the loader and the exception. A symlinked `config.json`
still shows the catalog sentence inside the storage error an operator reads.
Its `Display` stays the English sentence, for logs.
`presentation/tests.rs` lists every variant of each closed enum this layer
labels through an exhaustive `match`, so a new variant does not compile
there until it is listed. Each label must then resolve in `en`, be non-empty
and differ from the enum's other labels, and each domain display order
(`ALL`, `DISPLAY_ORDER`, `SUMMARY_ORDER`) must name every variant.

A stateful decision rule lives in the bounded context that owns it:
scene-hotkey resolution in `domain::program::hotkey::resolver`, volume-meter
ballistics in `domain::audio::meter::ballistics`, fader debouncing in
`domain::audio::fader`, the Doctor rules in `domain::diagnostics::doctor`, and
edge classification on `GraphDependencyPolicy::classify`. These rules take
domain values and the current time as arguments, never storage adapter
structs or a clock; the GTK timer that waits out `VOLUME_SLIDER_DEBOUNCE`
before it asks the fader debouncer for a due value stays in
`ui::widgets::audio_card`.

`src/storage/` owns local persistence: config JSON, collection-specific show
workspaces, legacy registry JSON,
XDG paths, and keyring integration. Store failures are
`infra::error::StorageError` (`file` plus `kind`; a filesystem failure keeps
its `io::ErrorKind`) and `infra::error::CredentialError` in
`error/credential.rs` (keyring). The controller wraps the keyring error as
`AppError` so it can tell a locked keyring from a bad OBS
password. `storage::error` only names the store, which `infra` cannot.
Show-curation load failures are `ShowCurationLoadError`, not a second
registry error. The scene registry storage type
`storage::registry::SceneRegistry` (`SceneRegistryDto`) is the serde
representation for JSON/YAML (`storage/registry/dto.rs`; file IO is
`registry/file.rs`). `AppState`, `ui::persist` and the Live page still hold
and mutate that DTO, and the file writer still serializes it, so a registry
file stays byte-identical. `ShowCuration` in `domain/curation/show_curation.rs`
is the domain aggregate. `storage/registry/convert.rs` turns the DTO into that
aggregate and back for scene entries, order, role-key rules, retained scenes,
views and input icons. Bindings, pins, audio alerts and presets stay on the
DTO. Stored role keys become a graph policy on `ShowCuration`;
`RuleConfig::policy` delegates there. Doctor and the graph page read the
domain `SceneRegistrySnapshot` that `SceneRegistry::snapshot()` builds
([ADR 0001](adr/0001-bounded-contexts.md)).

A YAML import is a file the user picked from anywhere, so
`storage::registry::import` parses it under a tighter budget than the parser
default and refuses any collection over its count cap or any value over 512
bytes before the registry is replaced.

Local persistence is deliberately not routed through the OBS `AppCommand` /
`AppEvent` stream. Config and registry snapshots are preloaded on a startup
worker and cached in `AppState`. The OBS password is not: startup does not
read the keyring, and the Settings connection editor reads the selected
connection's password on the Secret lane when it is built and on every
selection. Its Connect button waits for the config save and then for an
empty Secret-lane job, so the controller never reads a password that is
still being written. GTK page callbacks mutate those snapshots and use
`ui::background_io` for filesystem and Secret Service work;
completion callbacks return to the GTK thread for status updates. This keeps
the OBS controller contract focused while preventing blocking persistence calls
from running in GTK callbacks. `ui::persist` holds that protocol once: the
root keeps the registry write journal, the import gate and the close-dialog
retry, `persist/config.rs` saves config snapshots, and
`persist/registry_scope.rs` picks the show workspace once OBS reports its
collection. Config and registry writes use separate FIFO
worker lanes, so a slow older snapshot cannot finish after and overwrite a
newer snapshot. Each atomic replacement also uses a unique, exclusively
created sibling temporary file, allowing concurrent writers without temp-file
collisions; a write that finds 16 such names taken in a row fails instead of
looping. Replaceable Config snapshots coalesce within each FIFO segment to
one executing write and one pending snapshot; explicit jobs and completion
callbacks remain ordering barriers. Admission is synchronous, so Close/Quit
includes accepted edits even before a worker starts. Registry writes retain
failed intent for explicit retry without rolling back newer edits. Config
completion retires the matching replaceable tail before its pending ticket, so
a worker-held handle cannot revive an unaccounted batch. Returned Config errors,
like worker panics, remain close-barrier failure evidence until an explicit
informed decision; Config snapshots are not automatically retried.

Those lanes order writes within one process only. The snap build runs without
GApplication uniqueness, so each store write also holds `storage::lock` on a
sibling `<stem>.lock` for its whole check-and-replace transaction: config,
legacy registry, the show-workspace store (including the creating branch of
`load_or_create`; opening an existing workspace writes nothing and takes no
lock), bookmarks and session history. The lock never waits: a held lock fails the
write with `io::ErrorKind::ResourceBusy`, recognised by `storage::lock::is_busy`
and rendered by `ui::presenters::save_error`, and the write keeps its normal
failure evidence and retry. The data file cannot carry the lock, because
`storage::atomic::write` renames a new inode over it. Taking the lock also
removes that store's own `<file>.new-<pid>-<n>` temporaries older than an
hour, which a killed writer left behind. Exports take no lock, so their
targets are never swept. Config, the legacy registry, bookmarks, session
history and a show-workspace save share that sequence in
`storage::store::transact`: lock, read, verify, encode, byte cap, then
replace. A bookmark write that would exceed its cap is still reported as
`BookmarkTooLarge`, not the shared byte-limit error. `load_or_create` keeps
its own lock, because a workspace that is already stored writes nothing, and
taking the lock twice in this process is a refusal.

Configuration should prefer domain types over raw strings where the value has a
closed set of valid states. For example, `theme_mode` is stored as the same
lowercase string on disk but is represented as `ThemeMode` in Rust. Declare such
a type with `string_enum!` from `domain/kernel/string_enum.rs`: one table of
variants and spellings generates `ALL`, `as_str`, `FromStr` and serde, so a
spelling cannot be written that does not read back.

`src/ui/` owns GTK widget construction, CSS loading, page layout, navigation,
and action registration.

`AppState` does not notify widgets; GTK timers poll it. The 50 ms event pump
applies controller events, the shell's 200 ms workspace timer follows show
workspace and operating-view revisions and starts operating reads, and each
dialog or tool window redraws itself on its own timer (most every 250 ms)
until it closes. [UI state updates](ui-state-updates.md#refresh-sources)
lists every source and the rules a redraw follows. Three infrastructure
modules carry local persistence: `ui::background_io` runs blocking work and
the per-store FIFO write lanes and keeps the failure evidence,
`ui::persist` holds the borrow-edit-clone-release protocol for config and
registry saves, and `background_io::flush_pending` is the Close/Quit barrier
that waits for every admitted write and blocks while a save failure is
unresolved (`persist::retry_all_durable_writes` is its Retry).

`src/ui/presenters/` holds the text formatters, icon names and style classes
GTK surfaces use to show domain values, so those tokens stay out of the domain.
`presenters::output_status` formats the stream and record labels for the
transport bar and the window status bar; `presenters::audio` formats the fader
level readout for the audio cards and the Mixer inspection line, gives the
audio card scope bar its class, words the Live page notice shown until the
active scene's audio is ready, and words the Mixer page notice shown while it
has no scene (offline, scene list not read yet, or a collection OBS reported
empty); `presenters::diagnostics` words each Doctor
finding; `presenters::diagnostics` and
`presenters::graph` give Doctor severities and graph edge statuses their icon
and class, and `presenters::graph` words the notice the Graph and Doctor pages
show while the scene topology is not ready;
`presenters::connection` gives the sidebar and the status bar the CSS class
for each connection status; `presenters::page` gives each page its content
stack child name and sidebar icon; `presenters::icons` names the glyph for
each curated icon key. Presenters take domain values or the status enums
`AppState` holds, build no widgets and read no `AppState`.

Scene names and error messages come from OBS or the network, so the UI shows
them as typed. Every libadwaita widget that parses Pango markup by default is
built in one place. `ui::markup` builds toasts (`plain_toast`), preferences
rows (the `plain_*_row` builders, with markup already off, so callers keep
chaining) and preferences groups (`literal_group`, `literal_described_group`
and `untitled_group`, which escape their text because a group cannot turn
markup off; `set_literal_description` escapes a later description).
Full-page states come from `ui::widgets::status_page::status_page`,
which escapes the description. `rules/ui.rs` keeps every other module from
calling a toast, status page, row or group constructor. A plain `gtk4::Label`
does not parse markup unless told to; a label that sets markup escapes the
OBS text it embeds, as the transport bar does.

Theme loading is handled by `src/ui/theme.rs`. `ThemeManager` applies the base
SceneDeck CSS, the selected built-in theme family's effective light or dark
variant, and optional user CSS for the same effective side. `ThemeMode::System`
continues to use libadwaita's system preference; custom themes must provide
separate light and dark CSS paths when they need side-specific styling.
Custom CSS file contents are read through `ui::background_io`; only CSS parsing
and provider installation run on GTK. The base CSS bridges libadwaita's named
colors (`accent_bg_color`, `window_bg_color`, `card_bg_color` and the rest) to
the `@scenedeck_*` palette, so stock widgets in every toplevel follow the
family; `ThemeManager` also adds `.scenedeck-root` to each new GTK window.
Custom CSS whose named colors form a loop through that bridge is refused,
because GTK would render it white or black without a parse error.

The Stats page lives in `src/ui/pages/stats.rs` and draws from
`AppState::stats_history`, a bounded ring buffer filled by the session poll. Its
widgets are built once and refreshed in place; the cairo chart and gauge
renderers live in `src/ui/widgets/chart.rs` and read their values through a
closure at draw time, so a new sample only needs a `queue_draw`. The
thresholds that colour a reading live in `domain::diagnostics::stats_severity`
as `HealthSeverity`; the chart widget only maps it to a label and an accent.
`presenters::stats_chart` places an activity marker on the charts' sample
axis from `StatsHistory::samples()` and `STATS_POLL_INTERVAL`, the poll
cadence `domain::diagnostics::observation` shares with the controller's poll
loop.
Its dropped-frame gauge judges the cumulative ratio, while the health alerts
judge the share skipped between two samples, so the two may briefly disagree.
Its gauge, chart, and card sections are `FlowBox` containers with a per-section
column maximum, so the layout reflows continuously with the window width
instead of snapping at a single hand-picked breakpoint; the chart widget's
minimum content width is what tells those containers when to drop a column.

The Mixer page lives in `src/ui/pages/mixer.rs`, with its scene dropdown in
`src/ui/pages/mixer/scene_row.rs`. Its mode, scene selection and
grouping are stored in `AppState::mixer` as a `MixerPreference`, the part saved
to config. Search text and fader locks last one session in
`AppState::mixer_session` (`MixerSession` in `controller/state/mixer.rs`).
Which scene Selected and Pinned modes read, including the fallback when the
chosen scene is unset, is `MixerPreference::refresh_target`.
Active mode uses the active-scene audio snapshot that also feeds Live. Selected
and Pinned modes dispatch `RefreshMixerSceneAudio` through the controller and
receive a separate `MixerAudioInputsUpdated` snapshot. GTK never calls OBS
directly.

## Live Data Refresh

Scene inventory refresh also triggers:

- Active scene audio refresh.
- Scene dependency graph refresh.

Audio refresh for the current scene includes:

- OBS global audio sources first.
- Enabled input scene items from the current scene.
- Enabled inputs inside nested scenes and groups.

Input mute and volume events update the matching audio card without rebuilding
the whole mixer. `AppState::should_rebuild_visible_mixer_for_input_event`
(`controller/state/mixer.rs`) decides whether the Mixer page currently shows
that input. A bounded history of the last 32 actual gain sends recognizes
own-value echoes at OBS f32 precision (`LinearGain::matches_at_obs_precision`).
One input's volume writes reach OBS in send order, so an echo of a send older
than the newest one is stale: it leaves the fader at the newer send and retires
that send and every earlier one. An echo of the newest send does not replace a
newer unsent edit. An unmatched observation clears that history and remains
authoritative.
OBS events carry no command ID, so matching values are an arbitration policy,
not proof of who changed the gain.

## Error Handling

Connection failures can use the connection error/disconnected path. Scoped
workspace and output-command failures retain their own result/error state; a
failed source setting or unsupported request must not falsely mark the OBS
connection as disconnected. Domain-facing errors and warnings reach GTK through
the corresponding controller events.

Warnings that do not need user interruption use `tracing`.

Storage adapters should keep source errors typed until the UI boundary. For
example, registry loading distinguishes read failures from parse failures and
logs the concrete path before falling back to defaults for the desktop UX.

## Scene wall and Sources

Live uses one scrolling scene grid with a separate expandable audio strip and
one compact output toolbar. Topbar Studio controls synchronize with OBS. Scene
activation resolves against fresh Studio state before choosing Program or
Preview; the conditional transition row owns the only Take action. Sources is
a separate topbar destination with adaptive list/detail navigation.

`domain::control` holds the native `ControlAction`, which routes to
`ProgramCommand`, `OutputCommand`, `AudioCommand` and `SourceCommand` in
their contexts. Scene items and source details live in
`domain::workspace::source`, Studio state in `domain::program::studio`.
`TransitionDuration`
(`domain::program::studio`), `AudioSyncOffset`, `AudioBalance`, `AudioTracks`
(`domain::audio::settings`) and `domain::audio::gain::VolumeDb`
hold the ranges OBS accepts, so a `ControlAction` cannot carry an
out-of-range value and the OBS adapter only translates it. Spin buttons take
their bounds from the same constants. An observed transition duration outside
the range reads as the nearest value SceneDeck can set. `domain::kernel::scope` holds the shared production scope and
`domain::reporting::activity` the bounded session activity; retired expectations, baselines and cues are gone. Existing
`workflows.json` files are preserved without routine reads/writes.
`domain::outputs::output_result` keeps command acknowledgements distinct from observed
file evidence. Local config/registry edits remain on ordered background lanes.

`controller::workspace` owns scoped aggregate reads, actions and selected-media
refresh. `WorkspaceState` holds epoch/sequence, dirty/loading/pending state and
observations on GTK. The controller checks endpoint/collection before executing
and collection again after reads; GTK rejects obsolete epoch/sequence results.
Scope loss cancels owned work, clears selections and marks pending output
evidence unconfirmed. Read age starts at the first request.

Common workspace reads obtain operating/output/audio observations; scene-item,
selected-source detail and usage scans are included for Sources rather than
routine Live visits. Actions use authoritative rereads. Selected-media polling
runs only while the chosen media detail is visible. UI source callbacks retain
scope/freshness protection and explicit text Save/Cancel/conflict state. Media
polling pauses while a native popover is open; an already-in-flight media-only
reply preserves that popup when its binding is unchanged. Scope, full-read,
pending, error and freshness changes still invalidate it immediately. Structural
path expansion and named path focus survive ordinary detail refreshes.
The media timing readout updates in place through the existing status refresher.
It derives progress and remaining time only from valid observed cursor/duration
pairs, rejects stale workspace evidence, and does not introduce another timer or
OBS request. Seek editors remain separate from observed playback values.
A seek reads the media duration from OBS again before it is sent, and
`MediaCursor::within` refuses a position before the start or past the end, or
media that reports no positive duration. Which OBS input kinds count as media
or as editable text is OBS vocabulary, so only `obs/mapper/sources.rs` names them.

## Scene thumbnails

`controller::thumbnails` owns an independent capture worker and a two-second UI
response deadline; it never uses the workspace mutation pending flag. Timeout
reports failure without dropping an unanswered protocol future: the single
worker drains it, rejecting additional image work on that connection. This
bounds `obws`'s retained pending requests. A replacement connection can retire
the old worker without resetting the active controls socket. The adapter
returns validated PNG bytes; the UI does not decode the data URI.
`ui::previews::scheduler` chooses the next card from the visible set and the
clock it is given, with no GTK types. `ui::previews` reads the widgets,
bounds the texture cache and builds a texture from the PNG bytes. Session
epoch, endpoint/collection scope, generation and scene identity prevent
obsolete captures from being attached to current cards. Disabling the
preference, leaving visible Live or disconnecting suppresses thumbnail delivery
and follow-up requests. Cancellation is checked after delayed canvas settings
before sending a screenshot. An already sent request drains silently.
Control results take priority over stills in the bounded event channel: a
still never waits for capacity, and one that finds the queue full is dropped,
counted and logged at debug level. `ui::previews` recovers by expiring the
pending request and asking again. Each
capture checks collection before/after the screenshot and reads video settings
for aspect-fit dimensions. Failed scenes back off for 15 seconds independently;
an unanswered transaction temporarily blocks other images while controls remain
independent.

The current limits and implementation are described in
[OBS integration](obs-websocket.md). These are static bounds, not measured
performance.

## Inventory and themes

Inventory uses responsive native list rows with wrapped scene names and role
descriptions. Role controls reflow below scene details at compact widths;
secondary scene actions remain in a popover. Layout is allocation-driven, with
no column configuration or layout writes. Legacy width preferences are
accepted as unknown keys for config compatibility, ignored, and omitted on save.
Inventory refreshes compare presentation data, retaining unchanged rows, menus
and layout widgets; membership, order and metadata changes reconcile locally.

Refresh requests do not redraw old page contents before readbacks arrive.
Same-scope inventory observations retain Live preview paintables and header
selector models. Live audio observations update existing cards in place;
a same-scene refresh temporarily disables retained controls, while an owner
change discards them. Sources separates editor content from loading/result/
freshness metadata: status-only publications retain editor widgets and drafts,
while changed targets, observed content or scope take the rebind path. These
optimizations do not bypass scope fences or permit stale mutation controls.

The common CSS owns geometry, typography, semantic card states and motion.
Twelve built-in families provide light/dark palettes; optional custom CSS loads
for the effective side. Existing `.scene-card`, `.scene-card-active` and
`.scene-card-hotkey` selectors remain supported alongside the documented image,
scrim, Preview, audio/output and Inventory classes. See
[theme CSS reference](theme-css-reference.md).

Stats samples and activity records use local Unix-millisecond times. Charts
remain sample-spaced; event interpolation rejects long gaps, backwards clocks
and out-of-window events. An activity marker is contextual evidence. Stats and
its popout keep independent local marker selections.

### Preflight readiness

`domain::diagnostics::preflight` evaluates scoped scene/input identities, mute, recent signal,
and recording-space evidence. Missing and stale observations remain unknown.
Saved expectations live in configuration by actual connection ID and endpoint,
independent of the active collection; volatile checklist and signal evidence lives
only in the review window and is retired on plan or workspace-epoch changes.
`ui::preflight` and its editor use read-only workspace/statistics commands and the
ordered configuration persistence lane. The optional output-start continuation is
explicit, single-use and bound to the original OBS session/collection, and then
uses the existing output confirmation flow.

### Live health incidents

`domain::diagnostics::health::HealthMonitor` belongs to AppState and consumes scoped statistics
with monotonic observation times. Per-condition state requires sustained bad
intervals and a longer recovery cooldown; invalid, stale, duplicate, out-of-order
or reset counters cannot manufacture an incident or prove recovery. Rendering,
encoding and network counters retain separate baselines. The monitor's observed
output activity, rather than command fallback status, gates recording-space and
encoder checks.

Connection/output incident tracking is in `domain::diagnostics::health::output_alerts`. Connection
intent distinguishes deliberate retirement from loss. Output stop expectations
start at controller admission (`OutputCommandPending`), expire, and are retired on
definite failure or session change. Only actual output observations establish an
unexpected stop; acknowledgements and synthetic fallback states do not. Latched
incidents carry monotonically assigned IDs so stale dialog responses cannot
acknowledge a replacement incident.

`ui::health_alerts` presents the main-window cross-page summary and read-only detail
window. Its shell refresh source belongs to WindowSources, and details release their
weak widget timer when closed. Performance incident data is volatile; durable
optional session history on disk retains alert transitions as described below.


Selected-input checks live in `domain::diagnostics::health::audio_alerts`. `AudioRule` is persisted in
the scoped registry. `AudioAlerts` owns the rule set, the scope fence and the
evaluation throttle; each rule's evidence and hysteresis live on its watch.
Workspace epoch, registry generation or rule changes reset that evidence. Current
complete input identities and mute reads resolve the target before name-keyed OBS
meters are consumed. Malformed multipliers and duplicate meter names preserve an
invalid flag even though visual meters still decay/display silence. A repeated
receipt timestamp cannot advance failure or recovery; stale/missing/invalid data
retains already raised incidents as unobserved.

The application event-pump tick evaluates audio health independently of shell
visibility. A new meter reading or a rule or scope change is evaluated at once;
without one, a tick re-evaluates at most every 250 ms, so stale evidence still
retires as time passes. When enabled rules need inventory/mute evidence, it requests existing
read-only workspace observations with a ten-second retry interval, respecting
pending/loading work. The main shell and detached Stats each own a health summary;
closing/removing the detached window destroys its summary source. The application
pump remains until the last application window closes. Audio-rule editors fence
scope and their saved baseline, retain missing inputs, and use the registry's
ordered persistence/retry lane. Portable imports disable all audio rules.


Output admission, transport-receipt and read-request times travel with their
events, before executor/queue/GTK delays. Workspace snapshots retain separate
request-start times for stream and record reads, rather than dating those values
at the start or end of a larger workspace scan. AppState fences current output
observations and failed reads by those per-output monotonic times; the fences
survive collection changes and reset on connection retirement.
[ADR 0002](adr/0002-observation-fences-and-counters.md) explains how this
Instant fence and the `Observations` revision fence divide the work, and the
overflow policy of AppState's `Generation` and `Revision` counters. Normal resync
output-read failures also publish unavailable evidence, with repeated identical
failure notices coalesced. A missing workspace output read is Unknown, not stopped.

Admitted output intent is connection-owned, so a collection change cannot discard
its pending event while allowing the output operation to proceed. Session fences
still retire it on connection replacement. The thirty-second stop-correlation
window uses source times; GTK backlog cannot renew it. File facts remain distinct
from current run state: a late reported recording path is retained as evidence,
while an older state cannot undo a newer restart or replace a newer latest path.
A completed StopRecord response emits `RecordingStopObserved` file evidence only,
not an inactive status. Its command-admission time conservatively orders the path
behind any later recording observation; current state comes from status reads or
transport events.


## Bookmark timing and persistence

`domain::reporting::bookmark` distinguishes local operator notes from recording/chapter
commands. `AppState` starts a local observation-session clock on Connected and
retires it on connection reset, preserving existing notes across collection and
connection changes. Capture requires a current connection and keeps original
context. OBS duration is retained from GetRecordStatus only; transport events and
fallback statuses carry no timing. Duration advancement is excluded from run-state
change logging and disconnect-confirmation comparisons.

Bookmark capture uses the accepted output observation timestamp. A sample older
than five seconds, a future timestamp, uncertain/transitioning output, missing
duration or pending workspace mutation yields unavailable recording time. No local
extrapolation occurs. The captured sample age remains with the note.

`storage::bookmarks` validates version, count, IDs, names and file size, and uses
bounded regular-file reads and atomic writes. `ui::bookmarks` queues full snapshots
on its own background-I/O lane and exposes saved/error/retry state. Full snapshots
cover earlier edits; only a successful covering snapshot resolves their failure
evidence. Reading failure disables edits, and retry loading preserves the original
connection clock. Dialog capture is scope-bound; editing a historical note uses
its stable ID independently of current OBS scope. Closed/detached callbacks cannot
modify notes.

### Session reports and explicit exports

`domain::reporting::session_report` defines bounded report records and sanitized telemetry
samples. `session_report::document` is the export snapshot and the redaction applied to it.
`controller::state::session_reports` collects accepted evidence after each
app-owned event-pump publication and health tick, independently of open pages.
The activity log has a receipt cursor so ring-buffer gaps are measurable. Output
result snapshots retain Requested/Acknowledged/Observed/Failed/Unconfirmed as
separate immutable evidence. An old result does not become a new session's result.

Connection reset collects final evidence before clearing caches and ends the
report without claiming output termination. A connection-generation mapping routes
late terminal audits to their original retained report. The recent memory archive
holds eight sessions; each retains 4,096 events and 2,048 samples, with omission
counts and aggregates over all valid samples. Samples retain request-start time,
not a synthesized measurement at the UI tick. Nonfinite and negative measurements
become unavailable before JSON serialization. Bookmarks are references resolved
against the current separate archive, so renames and deletions remain effective.

`ui::session_reports` presents an explicitly refreshed review snapshot; Stats and
the command palette both open it. `storage::report_export` writes the selected
snapshot atomically to the exact FileDialog target on a dedicated FIFO lane.
CSV quotes cells and neutralizes formula prefixes; JSON retains exact structured
values. Returned errors participate in shutdown failure reporting, and a successful
explicit export retry resolves its own target/report failure. `controller::state::report_history` holds desired and observed disk archives
separately, plus eligible session IDs and bounded checkpoint admission state.
`ui::report_history` admits at most one history operation at a time; a forced
checkpoint during a pending write chains the latest snapshot before the existing
shutdown barrier can complete. Ordinary checkpoints are spaced by ten seconds,
with earlier writes for session boundaries. Per-report omissions remain explicit.

`storage::report_history` validates a versioned 64 MiB/32-session archive, holds
the shared `storage::lock` store lock and compares expected contents before
atomic writes.
Startup loads history off GTK. Reports without a stored end become interrupted
in the local view without an invented timestamp. Reload merges locally owned
report intent; clear intent survives retry. Settings and history saves retain
separate failure tickets. Connection generation routes late terminal audit to a
retained disk-history report even after it has left the eight-session memory ring.

The main shell closes through a checkpoint barrier. Closing the last document
window, including detached Stats, or choosing Quit finalizes the observation
session before draining writes. A temporary `ExitCheckpoint` owns application
state until final publication without retaining shell widgets; the application
event pump may release its state on last-window removal. Pending output requests
are copied into the report as unconfirmed without mutating live request tickets.
A failed or timed-out drain resumes the same observation session if its connection
still exists, records the interruption, and offers Cancel/Retry/informed abandon.
Retry reloads conflicting history before saving local intent; explicit abandon
suppresses additional automatic history writes during that exit attempt. A
second checkpoint check includes connection/terminal evidence delivered while the
first write ran. The shutdown hook remains a fallback for non-window shutdown.
None of these paths changes OBS or claims output termination. The
history settings window uses an explicit Apply action, so changing the retention
draft cannot delete reports. Clear requires its own confirmation and excludes the
current connection until another explicit opt-in or the next connection.

### Audio presets

`domain::audio::preset` contains bounded named input snapshots. `PresetGain` has a
private finite multiplier inside `domain::audio::gain::PRESET_RANGE` (0–20) with
checked deserialization, allowing the registry
to retain its equality contract without NaN or lossy decimal quantization.
`SceneRegistry::audio_presets` is scoped and persisted with existing curation.
`ui::audio_presets` captures from the fresh complete workspace input catalog/audio
snapshot, not the active-scene audio cards. It resolves UUIDs before capture,
preserves missing selections until the operator removes them, previews current and
saved values, and rejects retired scopes or concurrent preset edits. Explicit
save/replace reuses ordered registry persistence and same-value retries. Window
callbacks hold weak editor references; the bounded refresh source releases state
when the window closes.

`domain::audio::preset::run` separates a reviewed plan from per-input results.
`PresetPlan::review` is the one parse against the inputs the operator saw.
Dispatch still checks the plan's shape and review window, and the worker
compares each input with what OBS reports before it writes. `PresetRun` opens,
records, fails and finishes a step, and folds a terminal acknowledgement.
The controller logs those notes and does not write the run. `PresetLibrary`
admits each saved name exactly, at most 80 characters, and refuses a 65th
preset. The UI admits one fresh review through NavigationContext/AppCommand;
`controller::workspace::audio_presets` owns one sequential session-scoped worker.
It resolves current identities and checks previewed values before writing; gains
compare with `LinearGain::matches_at_obs_precision`, because OBS keeps gain at
single precision. Mute
precedes gain when muting; gain is acknowledged and read back before unmuting.
The adapter writes the saved linear multiplier without routing it through the
fader's narrower dB range. Each property has a lifecycle operation lease carrying
run, epoch, input identity and property; late terminal evidence preserves known
acknowledgements without asserting readback or crossing replacement runs.

Cancellation, topology and collection fences are checked at mutation admission.
An explicit scene-collection switch also cancels remaining preset work before
dispatching the switch. Network operations retain the normal ten-second budget;
publication into the bounded GTK queue is outside that deadline. A timed-out
socket cannot send later input mutations. AppState owns progress after editor
close, logs it for session reports, and retires unfinished rows on scope changes.
Results distinguish missing/changed inputs, acknowledgements, confirmed readback,
failure and uncertainty. Presets are not atomic OBS transactions and never replay.


### Desktop portal shortcuts

`ui::global_shortcuts` owns an explicit registration session per main-window
NavigationContext. It uses the existing asynchronous GIO bus API; no new runtime
or dependency is introduced. `portal.rs` checks the GlobalShortcuts version,
subscribes before request calls, verifies predicted request/session paths and
pins session calls/signals to the portal's unique bus owner. A dedicated D-Bus
peer calls [host Registry.Register](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html)
with `io.scenedeck.app` before any other portal method, so earlier GTK portal use
cannot lock in an unidentified peer. Older registries and sandbox-provided
identities can reject registration; CreateSession still decides admission. Bus
address lookup runs on GIO's blocking pool, and peer cleanup flushes close messages
then closes the private connection. Portal restart retires the session; a new
explicit Enable uses a newly registered peer. Request and session
handles close on drop, including cancellation while permission is pending.
Method calls have ten-second deadlines; human interaction is bounded to two
minutes. Portal loss, Closed, Stop, window removal and scope retirement end the
session. A watchdog runs throughout permission requests and active registration.

Only enabled, non-conflicting application bindings are offered (maximum 64).
SHA-256 IDs encode connection/endpoint/collection and the operator intention,
using UUID identity independently of display name, ordering or local key choice.
Duplicate action intentions share one desktop registration. BindShortcuts and
ShortcutsChanged provide the accepted subset and actual trigger descriptions;
unknown IDs are ignored. Activation rechecks scoped navigation and the captured
binding list before using the existing action catalog. Held keys dispatch once,
visible modals and active-window text editing suppress execution, and confirmed desktop bindings suppress
local copies. Stopping restores local handling. No persistent opt-in, background
registration, reconnect replay or global-key support claim for every desktop is
made. Tests use a fake portal on the native runner's disposable D-Bus session.
