# ADR 0001: Bounded contexts inside one crate

- Status: accepted
- Date: 2026-11-28
- Amended: 2026-12-05, to bring the context map and the dependency table up
  to date with the code
- Amended: 2026-12-06, to record that a failed OBS request crosses as
  `AppError::Obs` with its cause chain
- Amended: 2026-12-06, to record `ShowCuration` beside the registry DTO

## Context

SceneDeck is one binary crate, split by technical layer: `obs`, `controller`,
`domain`, `services`, `storage`, `ui`, `infra`. A review in November 2026 found
that most maintenance cost comes from coupling between concepts, not from file
length:

- `AppState` (`src/controller/state.rs`) holds the fields of every concept.
  Every page and every event handler reaches into it.
- `src/domain/` is a flat list of modules. `domain/workflow.rs` holds both
  the command scope (`ScopeBinding`) and the activity log.
- The storage type `storage::registry::SceneRegistry` is the serde
  representation of the curation files *and* the in-memory curation.
  `AppState`, `app.rs`, `ui/persist.rs` and `ui/pages/live.rs` hold and mutate
  it directly. Only Doctor and the graph page read the domain
  `SceneRegistrySnapshot`.
- One word carries several meanings. "Workspace" has four and "registry" has
  three. [The ubiquitous language](../ubiquitous-language.md) fixes one term
  per concept.

Quality attributes, ranked for a desktop tool that runs for hours during a live
show:

1. Operator safety: the right scene and output, with no stale command reaching
   OBS.
2. Responsiveness of the GTK thread.
3. Evolvability: features keep arriving.
4. Testability without a running OBS.
5. Idle resource use.

## Decision

Build a modular monolith by bounded context inside the existing layers:

- domain contexts become sub-modules of `src/domain/`;
- `AppState` becomes one slice per context;
- `obs/` and `storage/` become anti-corruption layers;
- localized labels for domain values move to a GTK-free `presentation`
  module.

The crate, the threads and the `AppCommand`/`AppEvent` flow stay as they are.
Each step lands behind shims, and the build stays green between steps.

### Contexts

| Context | Subdomain | Owns |
|---|---|---|
| Program | core | Scenes, scene inventory, Program and Preview, Studio Mode, transitions, scene graph and dependency policy, deck slots, scene hotkeys |
| Outputs | core | Stream, record, replay buffer, virtual camera, output commands and results, confirmations, recording evidence |
| Operating workspace | core | Source inventory, source detail, operator actions, action bindings, quick actions, shortcuts, the operating view's read fence |
| Audio | core | Inputs, gain and dB, meters, mixer selection, audio presets and runs, audio settings |
| Session | supporting | OBS connection lifecycle, endpoint, connection profiles, credentials, server info and capabilities, session generation, retirement |
| Show curation | supporting | Per-show-workspace curation: scene roles, order, accent, icons, retained scenes, decks, filters; the show-workspace store |
| Diagnostics | supporting | Doctor findings, OBS statistics and stream health, health alerts, preflight checks, stats health severity |
| Reporting | supporting | Activity log, session reports, report history, statistics history, bookmarks, CSV export |
| Appearance | generic | Theme mode and id, density, language, motion, custom CSS preference |

The core contexts are what the operator drives during a show, so operator
safety rides on them. Supporting contexts serve them and stay simpler. The
subdomain class sets how deep a model goes; it does not by itself justify a
split.

Persistence (`storage/`), the OBS adapter (`obs/`), localization
(`presentation/`, `infra/i18n`) and the GTK shell are technical layers, not
contexts.

### Context map today

This is what the code has on 2026-12-06:

- **OBS WebSocket to SceneDeck: anti-corruption layer, partly built.** Only
  `src/obs/` imports `obws` (`only_the_obs_adapter_imports_obws`), and
  `obs/mapper/` converts its types. Advertised requests cross as
  `domain::connection::capabilities::ObsCapabilities`. A failed request
  crosses as `AppError::Obs` (`ObsRequestError`) and keeps its cause chain.
  A domain type named `ObsError` is still only the target.
- **Files on disk to SceneDeck: anti-corruption layer for scene curation, partly built.**
  `SceneRegistry` (`SceneRegistryDto`) stays the serde form.
  `TryFrom<SceneRegistryDto> for ShowCuration` and
  `From<&ShowCuration> for SceneRegistryDto` live in `storage/registry/convert.rs`.
  The conversion keeps scene entries, order, role-key rules, retained scenes,
  views and input icons. Bindings, pins, audio alerts and presets stay on the
  DTO. `AppState` still holds and edits `SceneRegistry`. The file writer still
  serializes that DTO, so `registry.json` stays byte-identical.
- **Between domain contexts: modules with a checked map.** Each context is a
  child module of `src/domain/`. `DOMAIN_CONTEXT_EDGES` in
  `src/architecture_tests/rules/domain.rs` lists the domain modules each one
  may import (`domain_modules_import_only_what_the_context_map_allows`).
  Cross-context transitions still sit on `AppState` next to per-context
  fields.
- **Shared kernel: built.** `domain/kernel/` holds OBS identity references,
  key strokes, the production scope (`ProductionScope`), operator label policies,
  observation freshness and the string-enum serde macro. `domain/revision.rs`
  holds `Generation` and `Revision`.

The domain imports below come from the `crate::domain::` paths under
`src/domain/`, grouped imports included. Test code is left out: the
`test_support` module and `#[cfg(test)]` modules import more. Session is
`connection/`; `control.rs` and `control/` belong to the Operating workspace.

| Module | Imports from the rest of `domain` | Why |
|---|---|---|
| `kernel` | nothing | |
| `revision` | nothing | |
| `connection` | nothing | |
| `program` | `kernel` | |
| `outputs` | `kernel` | |
| `audio` | `kernel` | |
| `workspace` | `kernel`, `program`, `outputs`, `audio` | `workspace/request.rs` carries `OutputStatus` |
| `control` | `kernel`, `program`, `outputs`, `audio`, `workspace`, `connection` | `ControlAction` wraps each context's command; `control/resolution.rs` resolves operator actions into `ControlAction` |
| `curation` | `kernel`, `program` | |
| `diagnostics` | `kernel`, `program`, `outputs`, `audio`, `workspace`, `curation` | |
| `reporting` | `kernel`, `outputs`, `diagnostics` | Session reports and the statistics history carry `ObsStats` and `StreamHealth`; `session_report.rs` converts health alert kinds and phases into the kinds a report records |
| `appearance` | `kernel` | |

No pair imports each other. `DOMAIN_CONTEXT_EDGES` allows these edges and
some that no code uses yet: every context may import the shared kernel,
`revision` included, and every context but `curation` and `appearance` may
import `connection`. The kernel and `revision` import nothing else in the
domain. A domain module without a row fails
`every_domain_module_has_one_context_row`, and a table that reaches back to
an importer fails `the_domain_context_map_has_no_cycle`.

### Target relationships

This is the target. Where the map above differs, the target is not built
yet. The edge-by-edge target map between contexts is left to a later ADR.

- **OBS to every context: anti-corruption layer at `obs/`.** No `obws` type
  leaves it. All translation happens in `obs/mapper/`. Errors cross as
  `ObsError` and capabilities as `ObsCapabilities`.
- **Files to every context: anti-corruption layer at `storage/`.** Each file
  has a DTO with `TryFrom<Dto> for Domain` and `From<&Domain> for Dto`. Domain
  structs carry no file-format attributes beyond closed-set string enums.
- **Contexts to each other: a small shared kernel, otherwise translation.**
  `domain/kernel/` holds OBS identity references, `ProductionScope`, operator
  labels and key strokes, and observation freshness, and
  `domain/revision.rs` holds `Generation` and `Revision`. Nothing else is
  shared. A concept two contexts need in different shapes is duplicated per
  context.
- **Cross-context transitions only on `AppState`.** `apply_connected`,
  `reset_obs_session`, `invalidate_collection_runtime`,
  `apply_terminal_evidence`, `note_command_intent`, `apply_input_patch` and
  `complete_workspace` live on the `AppState` root, in `src/state/` once
  `AppState` moves there. Today the first five are in
  `src/controller/state.rs`, `apply_input_patch` does not exist and
  `complete_workspace` is in `ui/event_reconciliation.rs`. Slices expose
  intent methods, not fields.

### Dependency rules

A module may import only the `crate::` paths listed. `src/architecture_tests/`
checks each rule by scanning imports; a rule lands in the change that makes it
true. The layer rows live in one table, `LAYER_RULES` in
`rules/layers.rs`, checked by `layers_import_only_what_their_row_allows`; a
top-level module without a row fails `every_top_level_module_has_one_layer_row`.
Only `app` and `ui` may name GTK (`gtk4`, `adw`, `glib`, `gio`), and only `obs`
names `obws` (`only_the_obs_adapter_imports_obws`).

| From | May import | Checked today by |
|---|---|---|
| `app_info` | `app_info` only | `LAYER_RULES` |
| `infra` | `infra` only | `LAYER_RULES`; `storage_and_infra_return_values_not_text` bans `fl!(` and `LANGUAGE_LOADER` outside `infra::i18n` |
| `domain` | `domain` (per `DOMAIN_CONTEXT_EDGES`), `infra::error`, the `infra::clock::Now` type | `LAYER_RULES`; `domain_modules_import_only_what_the_context_map_allows`; `the_domain_never_captures_the_time` bans `Now::capture`; `domain_has_no_presentation` bans `fl!(`, `LANGUAGE_LOADER`, `css_class` and `-symbolic`; `the_domain_declares_no_bare_pub` holds bare `pub` at zero |
| `presentation` | `domain`, `infra::{i18n, error}` | `LAYER_RULES` |
| `storage` | `domain`, `infra`, `app_info` | `LAYER_RULES`; `storage_and_infra_return_values_not_text` bans `fl!(` and `LANGUAGE_LOADER` |
| `obs` | `domain`, `infra` | `LAYER_RULES` |
| `controller` | `domain`, `storage`, `obs`, `infra`, `presentation` | `LAYER_RULES` |
| `state` | `domain`, `presentation`, `infra`, `controller::{event, command}`; `storage` only from `state/local_store.rs` | only the `controller` row of `LAYER_RULES`: it refuses `ui`, `app` and GTK, but allows `obs` and `storage` from any file |
| `ui` | everything except `obs`, `obws` and `app`; `controller::AppController` only from the window and `ui/navigation.rs` | `LAYER_RULES`, `pages_reach_the_controller_only_through_navigation` |
| `app` | everything | `LAYER_RULES` (composition root) |

The domain names `infra::error` so a port can return a closed error such as
`CredentialError`. It does not name `AppError`. The controller wraps
`CredentialError` where the rest of the crate already matches `AppError`.

`state` is `src/controller/state.rs` and `src/controller/state/` until
`AppState` moves to `src/state/`. The move gives `state` its own
`LAYER_RULES` row, and the narrower row above is checked from then on.

### Rename rules

- Rename Rust identifiers only, one concept per change.
- On-disk names stay: file names (`config.json`, `show-workspaces.json`,
  `registry.json`), serde keys and field names. For example, `ScopeBinding`
  becomes `ProductionScope` but keeps `endpoint` and `collection` on disk.
- User-visible i18n message ids and texts stay. Changing one means changing
  all eight locales in one change.
- The golden fixtures under `src/storage/fixtures/` stay green. A rename
  that changes a fixture is a format change, not a rename.

## Alternatives considered

- **Keep the layers and only split large files.** Cheapest, but it leaves the
  `AppState` hub, the missing anti-corruption layers and presentation code in
  the domain. Rejected: the cost is the coupling, not the length.
- **One crate per layer (domain, obs adapter, storage, app).** The compiler
  would enforce the edges. Rejected for now: the inverted edges
  (`obs` to `controller`, `state` to `controller`) block the split, and
  removing them is the work this decision already schedules.

## Consequences

- Inside one crate the compiler does not enforce context boundaries.
  `src/architecture_tests/` does, and its import scanner is the gate.
- Visibility stays `pub(crate)`. A domain item another module names is
  `pub(crate)`, the rest is private, and
  `the_domain_declares_no_bare_pub` holds bare `pub` under `src/domain/`
  at zero. A context can still reach another's `pub(crate)` items; the
  dependency rules and review catch it.
- New code uses the terms in the [ubiquitous language](../ubiquitous-language.md),
  even before the old identifiers are renamed.
- Moves are pure (`refactor:`) and separate from behavior changes, so the
  migration is long but each step is small and revertible.

## Revisit when

`AppState` is split into slices under `src/state/`, no module under
`src/controller/` imports it, and compile times or team size become a
problem. Then reconsider one crate per layer.
