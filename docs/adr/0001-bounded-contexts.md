# ADR 0001: Bounded contexts inside one crate

- Status: accepted
- Date: 2026-11-28
- Plan task: P4-T01 (findings `architecture-global-07`, `architecture-global-18`,
  `domain-services-ddd-18`)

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
| Diagnostics | supporting | Doctor findings, health alerts, preflight checks, stats health severity |
| Reporting | supporting | Activity log, session reports, report history, bookmarks, CSV export |
| Appearance | generic | Theme mode and id, density, language, motion, custom CSS preference |

The core contexts are what the operator drives during a show, so operator
safety rides on them. Supporting contexts serve them and stay simpler. The
subdomain class sets how deep a model goes; it does not by itself justify a
split.

Persistence (`storage/`), the OBS adapter (`obs/`), localization
(`presentation/`, `infra/i18n`) and the GTK shell are technical layers, not
contexts.

Section 3 of the [review plan](../review/deep-review-2026-11-14.md) lists
where each context lives today and its target module tree. Section 5 orders
the moves.

### Context map today

This is what the code has on 2026-11-28, before Phase 4 of the plan:

- **OBS WebSocket to SceneDeck: anti-corruption layer, partly built.** Only
  `src/obs/` imports `obws` (`only_the_obs_adapter_imports_obws`), and
  `obs/mapper.rs` converts its types. Advertised requests cross as
  `domain::capabilities::ObsCapabilities` (P4-T06); OBS errors still cross as
  strings.
- **Files on disk to SceneDeck: no anti-corruption layer for curation.**
  `SceneRegistry` is both the DTO and the aggregate, as described above.
- **Between domain contexts: no boundary.** `src/domain/` is one flat module,
  and cross-context transitions sit on `AppState` next to per-context fields.
- **Shared kernel: none.** OBS identities are `String` aliases (`SceneId`,
  `InputId`) plus `ActionTarget`, resolved by four hand-written copies.

### Target relationships

These are not built yet. The plan tasks named here build them.

- **OBS to every context: anti-corruption layer at `obs/`.** No `obws` type
  leaves it. All translation happens in `obs/mapper/`. Errors cross as
  `ObsError` and capabilities as `ObsCapabilities` (P4-T06, Phase 6).
- **Files to every context: anti-corruption layer at `storage/`.** Each file
  has a DTO with `TryFrom<Dto> for Domain` and `From<&Domain> for Dto`. Domain
  structs carry no file-format attributes beyond closed-set string enums
  (Phase 5).
- **Contexts to each other: a small shared kernel, otherwise translation.**
  `domain/kernel/` holds OBS identity references, `ProductionScope`, operator
  labels and key strokes, observation freshness (P4-T16), and
  `domain/revision.rs` holds `Generation` and
  `Revision` (P4-T02 onward). Nothing else is shared. A concept two contexts
  need in different shapes is duplicated per context.
- **Cross-context transitions only on `AppState`.** `apply_connected`,
  `reset_obs_session`, `invalidate_collection_runtime`,
  `apply_terminal_evidence`, `note_command_intent`, `apply_input_patch` and
  `complete_workspace` live in `state/mod.rs`. Today `apply_input_patch` does
  not exist yet (P8-T05) and `complete_workspace` is in
  `ui/event_reconciliation.rs` (P8-T11). Slices expose intent methods, not
  fields (Phase 8).

### Dependency rules

A module may import only the `crate::` paths listed. `src/architecture_tests/`
checks each rule by scanning imports; a rule lands in the change that makes it
true.

| From | May import | Checked today by |
|---|---|---|
| `infra` | `infra` only | `infra_is_a_leaf` |
| `domain` | `domain`, `infra::{error, clock}` | `domain_is_innermost` (outer modules only; the `infra` sub-path limit is not checked); `domain_has_no_presentation` bans `fl!(`, `LANGUAGE_LOADER`, `css_class` and `-symbolic` |
| `services` | `domain`, `infra` | `services_depend_only_on_domain` |
| `presentation` | `domain`, `infra::i18n` | `presentation_is_gtk_free` (outer modules and GTK; the `infra` sub-path limit is not checked); `nothing_below_presentation_uses_it` keeps `services`, `storage` and `obs` off it |
| `storage` | `domain`, `infra` | `storage_depends_only_on_domain_and_infra` |
| `obs` | `domain`, `infra` | `obs_adapter_depends_only_on_domain_and_infra` |
| `controller` | `domain`, `services`, `storage`, `obs`, `infra`, `presentation` | not yet (P8-T16 forbids `state` and `ui`) |
| `state` | `domain`, `services`, `presentation`, `infra`, `controller::{event, command}`; `storage` only from `state/local_store.rs` | not yet (P8-T01, P8-T09) |
| `ui` | everything except `obs` and `obws`; `controller::AppController` only from the window and `ui/navigation.rs` | `ui_never_reaches_the_obs_adapter_directly`, `pages_reach_the_controller_only_through_navigation` |
| `app` | everything | composition root |

`state` is `src/controller/state/` until P8-T01 moves it to `src/state/`.

### Rename rules

- Rename Rust identifiers only, one concept per change.
- On-disk names stay: file names (`config.json`, `show-workspaces.json`,
  `registry.json`), serde keys and field names. For example, `ScopeBinding`
  becomes `ProductionScope` but keeps `endpoint` and `collection` on disk.
- User-visible i18n message ids and texts stay. Changing one means changing
  all eight locales in one change.
- The P0-T05 golden fixtures stay green. A rename that changes a fixture is a
  format change, not a rename.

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
- Visibility stays `pub(crate)`. A context can still reach another's
  internals; the dependency rules and review catch it.
- New code uses the terms in the [ubiquitous language](../ubiquitous-language.md),
  even before the old identifiers are renamed.
- Moves are pure (`refactor:`) and separate from behavior changes, so the
  migration is long but each step is small and revertible.

## Revisit when

Phase 8 is done (`AppState` is split into slices and `controller` no longer
imports `state`), and compile times or team size become a problem. Then
reconsider one crate per layer.
