# Ubiquitous language

One term per concept. Use these terms in new code, comments, commit messages
and docs. [ADR 0001](adr/0001-bounded-contexts.md) lists the contexts and the
rename rules.

Each entry gives the term, what it means, today's identifiers and the target
Rust identifier. A target identifier marked *(planned)* does not exist yet.
Renames change Rust identifiers only, one concept per change. File names,
serde keys and user-visible i18n keys stay as they are.

## Overloaded words

Two words carry several meanings today. Always qualify them.

"Workspace" means four things:

1. a **show workspace**: persisted curation for one connection and scene
   collection (`storage::show_workspaces`);
2. the **operating view**: the live, read-fenced source inventory and controls
   (`WorkspaceState`);
3. an **operating read**: one controller read of OBS for that view
   (`WorkspaceRequest`, `WorkspaceObservation`, `controller::workspace`);
4. the GTK-side commands that start operating reads (`ui/workspace.rs`).

"Registry" means three things:

1. the **legacy registry**: the pre-workspace `registry.json`;
2. **show curation**: the curation content (`SceneRegistry`,
   `SceneRegistrySnapshot`);
3. the **workspace selection**: which show workspace is active
   (`ShowRegistryState`).

Bare "workspace" or "registry" in new names is ambiguous. Pick the term below.

## Session

**Endpoint**:
The host and port of one OBS WebSocket server.
Code: `ObsEndpoint { host: ObsHost, port: NonZeroU16 }` in
`domain::connection::endpoint`. Its `EndpointKey` is the `"host:port"` text
that show workspaces and session records are filed under; those fields are
still `String`. A preflight plan stores the same text as an `ObsEndpoint`.
_Avoid_: address, URL, server.

**Connection profile**:
A saved connection with an id, a name, an endpoint and a password in Secret
Service.
Code: `SavedConnection`, identified by `ConnectionId`
(`domain::connection::id`). `ConnectionId::legacy_default()` is the setup
migrated from before saved connections; only it keeps the original keyring
username and may adopt the legacy registry. Every saved profile has a
non-empty id and a name with text, and no two share an id
(`check_profiles`, `ProfileError`). Session reports and bookmarks still
record the id as a `String`. A preflight plan stores a `ConnectionId`.
_Avoid_: account, server.

**OBS profile / scene collection**:
The OBS profile holds output and encoder settings; the scene collection holds
the scenes and sources. The operator picks either from the lists OBS reports,
and OBS keeps each name unique. An OBS profile is not a connection profile.
Code: `ProfileName`, `CollectionName`, `ProfileList` and `CollectionList` in
`domain::connection::obs_lists`; `AppCommand::SetCurrentProfile` and
`AppCommand::SetCurrentSceneCollection` carry the chosen name. The production
scope still holds the collection as a `String`.
_Avoid_: profile (bare) where a connection profile could be meant; collection
(bare) in prose.

**Capability**:
An OBS request that the connected server says it supports.
Today: `ObsCapability` names one request a control checks, and
`ObsCapabilities` in `domain::connection::capabilities` is the set the connected server
advertised. Only `obs/mapper/capabilities.rs` spells the request names.
_Avoid_: feature, permission.

**Production scope**:
The (endpoint, scene collection) pair that a command or read is bound to. A
result from another scope is dropped. A scope is bound when both parts are
known.
Today: `ProductionScope { endpoint, collection }` in `domain::kernel::scope`,
read through `AppState::workflow_scope()`. The serde field names `endpoint`
and `collection` stay.
_Avoid_: workflow scope, binding.

## Program and audio

**Scene reference / input reference**:
An OBS scene or input named by its name plus an optional OBS uuid. A
reference with a uuid matches only that uuid, never a reused name, so it
survives a rename in OBS. A name-only reference matches by name, for servers
that report no uuid.
Today: `ObsRef<N> { name, uuid: Option<ObsUuid> }` in `domain::kernel::identity`,
with `SceneRef`, `InputRef` and `ActionTarget` (what an operator action points
at) all still `ObsRef<String>`. Scene and input names are the `SceneName`
and `InputName` newtypes in the same module, and the controller, OBS adapter
and UI hold them as those types. These still keep a plain `String`: a scene
item's `SourceItem.input`, because the item can be a nested scene or group;
the owner name in `InventoryReadWarning`; the Mixer page's scene-refresh tracking
(`MixerPageHandle.requested_scene` and the `&str` mixer helpers it
feeds); and the storage registry's keys. `resolve` holds the rule for finding
the object a reference means.
Target: `SceneName`, `InputName` as the `N` of `ObsRef<N>` *(planned)*.
_Avoid_: scene id, source id (OBS ids are uuids, not names).

**Deck slot**:
The shortcut slot a live-switchable scene holds on Live: its position in the
show curation's display order, counting live-switchable scenes only. Search,
deck filters and favorites decide which scene cards Live shows and in what
order, never which slot a scene holds.
The first ten slots are reached by the digit keys `1`–`9` then `0`; later
slots hold their scene but have no shortcut.
Code: `DeckSlot` (the position, counted from 0) and `SceneDeckView` in
`domain::program::deck`; storage builds the view with
`SceneRegistry::deck_view`.
_Avoid_: card index, scene position.

**Deck card**:
A scene card Live shows: one slotted scene and the deck slot it holds. Search
and deck filters hide cards and favorites lead them, so a card's place on the
page can differ from its slot.
Code: `DeckCard` from `SceneDeckView::visible_cards` in `domain::program::deck`.
_Avoid_: deck slot (the slot is the position, not the card).

**Linear gain / decibels / fader level**:
OBS reports an input's level on two scales: a linear gain multiplier (1.0 is
0 dB, 0.0 is silence) and decibels. A fader level is a finite level in dB that
SceneDeck's fader can show or send: -100 dB (exact silence) to 0 dB, never a
boost. An audio preset stores linear gain in a wider range, up to 20, because
it saves observed OBS gain exactly.
Today: `LinearGain`, `Decibels`, `VolumeDb`, `FADER_RANGE` and `PRESET_RANGE`
in `domain::audio::gain`. `AudioInput` holds both scales as `volume_mul`
(`LinearGain`) and `volume_db` (`Decibels`), named after the OBS fields
`inputVolumeMul` and `inputVolumeDb`. Volume events still carry plain `f64`.
The fader debouncer carries `LinearGain`.
_Avoid_: volume (bare), when it is unclear which scale is meant.

**Input audio setting**:
One audio setting of one input: its mute, volume, monitoring, sync offset,
balance or tracks. Commands for the same input audio setting overwrite each
other in OBS, so SceneDeck sends them one at a time, in send order, and a
newer command replaces one still waiting. Commands for different settings
never replace each other.
Code: `InputAudioSetting` and `AudioSetting` in `domain::audio::command`.
_Avoid_: audio property, audio key.

**Audio monitoring**:
Where OBS plays an input for the operator to hear: off, monitor only, or
monitor and output.
Today: `AudioMonitoring` in `domain::audio::settings`.
_Avoid_: audio monitor, for the Diagnostics `AudioAlerts` that watches
audio rules.

## Outputs

**Chapter name**:
The name an operator types for a chapter marker in the recording. It is
trimmed and never blank, so the Create chapter button does nothing while the
field is blank.
Code: `ChapterName::parse` in `domain::outputs::command`, carried by
`OutputCommand::RecordChapter`.
_Avoid_: chapter title, marker.

## Operating workspace

**Operating view**:
The live view of the source inventory and controls, guarded by a read fence so
a stale read never overwrites a newer one.
Today: `WorkspaceState`.
Target: `OperatingView` *(planned, optional rename)*.
_Avoid_: workspace (bare), workspace state.

**Operating read / operating observation**:
One controller read of OBS for the operating view, and what it observed.
Today: `WorkspaceRequest`, `WorkspaceObservation`.
Target: `OperatingRead`, `OperatingObservation` *(planned)*.
_Avoid_: workspace request, refresh.

**Scene item**:
One use of a source inside a scene or group. OBS numbers it from zero up, and
the number is unique only within its owner, so an item is addressed by owner
and number together. The OBS adapter refuses a negative number at the
boundary, because obs-websocket refuses one in every request.
Code: `SourceItem` and `SceneItemId` (built with `SceneItemId::parse`) in
`domain::workspace::source`.
_Avoid_: item id (bare), source id.

**Source filter**:
A filter OBS runs on one source, named by a name that is unique among that
source's filters and that the user can rename. An operator action that sets
or toggles a filter stores the name as plain text, so the saved format does
not change.
Code: `SourceFilter` and `FilterName` in `domain::workspace::source`; the OBS
adapter builds them in `obs::mapper::map_source_filter`.
_Avoid_: effect.

**Inventory read warning**:
A warning that a source inventory read was partial: truncated, a failed
lookup, or a stopped nested scan.
Today: `InventoryReadWarning` in `domain::workspace::source`.
_Avoid_: workspace warning.

**Action resolution / observed action state**:
Checking a stored operator action against what the operating view knows now:
identity, capability, scope readiness and freshness decide whether it may run
and what it sends. The observed action state is what the action's target is
doing now, whatever direction the action asks for.
Today: `OperatorAction::resolve` and `OperatorAction::observe` over a
`ResolutionContext`, returning `ResolvedAction` and `ObservedActionState`, in
`domain::control::resolution`. Scope readiness is `Readiness`: `Loading`,
`CollectionReady` (a connected session names its collection) or `Ready` (the
show curation for it has loaded too).
_Avoid_: pin state, requested state.

## Show curation

**Show workspace**:
The persisted curation for one (connection profile, endpoint, scene
collection) key, stored in `show-workspaces.json`.
Today: `CurationTarget::ShowWorkspace`, `StoredWorkspace`, `WorkspaceKey`.
Target: `ShowWorkspace`, `ShowWorkspaceId`, `WorkspaceKey` in the domain
*(planned)*.
_Avoid_: workspace (bare), registry.

**Show curation**:
The content of a show workspace: scene roles, order, accent colors, icons,
retained scenes, decks, filters, operator setup and audio setup.
Today: `ShowCuration` in `domain::curation::show_curation` is the domain
aggregate. `SceneRegistry` (`SceneRegistryDto`) is the storage DTO, and
`AppState` still edits it. Doctor and the graph page read
`SceneRegistrySnapshot` (`domain::curation::snapshot` re-exports it).
Target: `AppState` holds `ShowCuration` *(planned)*.
User text calls its YAML export and import the **scene setup file**.
_Avoid_: registry, scene registry.

**Legacy registry**:
The pre-workspace `registry.json`, read once and adopted into show workspaces.
Today: `CurationTarget::LegacyRegistry`. The file name stays `registry.json`.
Target: the file name stays.
_Avoid_: registry (bare).

**Workspace selection**:
Which show workspace is active, with the generation and revision that fence
edits to it.
Today: `ShowRegistryState`.
Target: `ShowWorkspaceSelection` *(planned)*.
_Avoid_: registry state.

## Fences

**Generation**:
A counter compared for equality. A new value only has to differ from the old
one, so it wraps.
Today and target: `domain::revision::Generation`. See
[ADR 0002](adr/0002-observation-fences-and-counters.md).
_Avoid_: epoch, serial, version (in new names).

**Revision**:
A counter compared for order. It must never move backwards, so it saturates.
Today and target: `domain::revision::Revision`. See
[ADR 0002](adr/0002-observation-fences-and-counters.md).
_Avoid_: generation, sequence (in new names).

## Known leftovers

The `controller-workspace-*` message ids still say "workspace" for the
operating view. Their texts say "source change" instead, so every "workspace"
a user reads means a show workspace. Renaming the ids changes no text, so it
can wait for an id-only change across all eight catalogs.
