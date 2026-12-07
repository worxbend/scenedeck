# Configuration

SceneDeck stores local settings under the XDG config directory.

## Config File

Default path:

```text
$XDG_CONFIG_HOME/scenedeck/config.json
```

Fallback path:

```text
$HOME/.config/scenedeck/config.json
```

A relative `XDG_CONFIG_HOME` or `XDG_STATE_HOME` is ignored, as the XDG Base
Directory spec requires, and SceneDeck never falls back to the directory it was
started from. With no absolute XDG value and no absolute home directory, paths
resolve under `/`, so saves fail instead of landing in an unexpected place.

Current schema version: `5`.

Example:

```json
{
  "session_history": {
    "enabled": false,
    "retain_sessions": 8
  },
  "version": 5,
  "obs": {
    "host": "127.0.0.1",
    "port": 4455
  },
  "connection_id": "default",
  "connections": [
    { "id": "default", "name": "OBS", "obs": { "host": "127.0.0.1", "port": 4455 } }
  ],
  "legacy_registry_endpoint": "127.0.0.1:4455",
  "live": {
    "scene_previews": false,
    "audio_inputs": []
  },
  "outputs": {
    "confirm_start_stream": false,
    "confirm_stop_stream": true,
    "confirm_start_recording": false,
    "confirm_stop_recording": true
  },
  "appearance": {
    "mode": "system",
    "theme": "adwaita-default",
    "ui_density": "comfortable",
    "motion": "full",
    "custom_css": {
      "enabled": false,
      "light_path": null,
      "dark_path": null
    }
  },
  "language": "system",
  "mixer": {
    "mode": "active",
    "selected_scene": null,
    "pinned_scene": null,
    "grouping": "scope"
  },
  "hotkeys": {
    "enabled": true,
    "style": "ctrl",
    "leader": "space",
    "leader_timeout_ms": 1500
  },
  "onboarding": {
    "welcome_shown": true
  }
}
```

A saved file also carries the legacy `live.show_roles` and
`live.allow_switching_only` keys described below, and a `preflight_plans` array
once a plan exists.

Fields:

- `version`: the schema version. See [Config Migration](#config-migration).
- `connection_id`, `connections`: the saved connections. See
  [Saved connections](#saved-connections).
- `legacy_registry_endpoint`: the endpoint whose first confirmed scene
  collection adopts the legacy `registry.json`. See
  [Show workspaces and curation data](#show-workspaces-and-curation-data).
- `session_history`: optional automatic session history. See
  [Session report exports](#session-report-exports).
- `preflight_plans`: saved preflight plans, left out while there are none. See
  [Preflight plans](#preflight-plans).
- `obs.host`: OBS WebSocket host: an IP address or a DNS name. Write an IPv6
  address with or without brackets (`::1` or `[::1]`); Settings stores it in
  brackets. A DNS name is kept exactly as written, so `Studio.Local` and
  `studio.local` are separate endpoints with separate show workspaces. A DNS
  name may hold only ASCII letters, digits, `-`, `_` and `.`; write an
  internationalised name in its `xn--` form. Any other host is refused, and
  Connect reports it instead of connecting.
- `obs.port`: OBS WebSocket port, from 1 to 65535.
- `live.scene_previews`: scene thumbnails on Live. Defaults to `false`; change it
  in Settings. Disabling previews returns compact scene tiles.
- `live.audio_inputs`: optional allow-list of OBS input names for scene audio.
  Empty means discover all active scene audio inputs.
- `live.show_roles`, `live.allow_switching_only`: legacy keys. SceneDeck reads
  them and writes them back on save, but they have no effect. Live shows and
  switches the scenes whose role is `primary` in the current show workspace.
- `outputs.confirm_start_stream`: whether the Live output bar asks before
  starting the stream. Defaults to `false`.
- `outputs.confirm_stop_stream`: whether the Live output bar asks before
  stopping the stream. Defaults to `true`.
- `outputs.confirm_start_recording`: whether the Live output bar asks before
  starting a recording. Defaults to `false`.
- `outputs.confirm_stop_recording`: whether the Live output bar asks before
  stopping a recording. Defaults to `true`.
- `appearance.mode`: `system`, `light`, or `dark`.
- `appearance.theme`: selected built-in theme id. `adwaita-default` is the
  fallback. Choose a built-in theme family in Settings under Appearance.
- `appearance.ui_density`: `comfortable` or `compact`. The field is reserved
  for density-specific styling; the current UI does not expose it.
- `appearance.motion`: `full`, `reduced`, or `off`. Controls how much the
  interface animates:
  - `full` — looping animations play. The recording indicator blinks like a
    tally light, the streaming indicator swells slowly, and the header band
    breathes while you are live.
  - `reduced` — nothing loops, but state *changes* still animate briefly, so
    you can see that a scene switched rather than having to spot it.
  - `off` — no animation at all.

  Animation never carries meaning on its own: every state that animates is also
  shown by colour, an icon and a text label, so nothing becomes unreadable at
  `reduced` or `off`.

  If your desktop's own "reduce animation" accessibility setting is on, `full`
  behaves as `reduced` without you having to change anything here. An explicit
  `off` is always honoured and is never promoted back up.
- `appearance.custom_css.enabled`: whether a user CSS file should be loaded.
- `appearance.custom_css.light_path`: optional absolute path to a user CSS
  file used when the effective color scheme is light.
- `appearance.custom_css.dark_path`: optional absolute path to a user CSS file
  used when the effective color scheme is dark. A relative path in either key
  is refused with a warning, not resolved against the launch directory. The
  Snap and Flatpak builds can read only some folders; see
  [Custom Themes](custom-themes.md#snap-and-flatpak).
- `language`: the interface language. `system` (the default) follows the
  desktop locale; `en`, `en-gb`, `de`, `de-ch`, `es`, `it`, `pl`, `pt-pt` and
  `uk` pin one. Unknown values fall back to `system`.
- `mixer.mode`: `active`, `selected`, or `pinned`.
- `mixer.selected_scene`: optional scene name used by Selected mode.
- `mixer.pinned_scene`: optional scene name remembered by Pinned mode.
- `mixer.grouping`: `scope`, `scene_path`, or `none`.
- Legacy `inventory.name_width` / `inventory.role_width` keys are accepted but
  ignored, and omitted when settings are saved. The responsive Inventory list
  adapts automatically; there are no width controls.
- `hotkeys.enabled`: whether Live scene cards can be switched from the keyboard.
  Defaults to `true`.
- `hotkeys.style`: which key combination activates a scene slot. One of
  `plain` (bare digits), `ctrl`, `alt`, `shift`, `super`, `ctrl-alt`,
  `ctrl-shift`, or `leader` (vim-style two-stroke). Defaults to `ctrl`, which
  cannot fire while typing. Unknown values fall back to `ctrl`.
- `hotkeys.leader`: leader key used when `style` is `leader`. One of `space`,
  `comma`, `semicolon`, `backslash`, or `grave`. Defaults to `space`. Unknown
  values fall back to `space`.
- `hotkeys.leader_timeout_ms`: how long an armed leader waits for its digit.
  Defaults to `1500`, and is clamped to `250`–`5000`.

- `onboarding.welcome_shown`: whether the first-run welcome dialog has already
  been shown. It is written the moment the dialog appears, so the greeting can
  interrupt at most one launch, and upgrading an existing config sets it without
  ever showing the dialog. Set it back to `false` to see the welcome dialog
  again; the Help page itself is always available from the
  sidebar, the header button, or `F1`.

Scene hotkeys act only on the Live page. Slot `1` is the first scene card, `9`
the ninth, and `0` the tenth; cards past the tenth have no shortcut. The card
order — and therefore the slot numbers — comes from the current show workspace’s
`scene_order`, which the Inventory page writes, filtered to scenes whose role is
live-switchable. Bindings that need no modifier (`plain`, and the leader key
itself) stand down while a text field has focus.

Themes are light/dark-aware theme families. If `appearance.mode` is `system`,
SceneDeck follows the effective libadwaita/system color preference and applies
the selected theme family's light or dark variant. If `appearance.mode` is
`light` or `dark`, SceneDeck forces that side of the selected theme family.
Custom CSS follows the same rule by loading `light_path` or `dark_path`.

Unknown or missing fields fall back through Serde defaults. If the app cannot
read or parse the config, it starts with defaults and reports a startup notice.
At startup an unparsable file is first moved to `config.json.invalid`, so the
next save cannot overwrite it. Later reads, such as the one on each connect,
never write, migrate on disk, or move the file.

SceneDeck does not follow symbolic links for its config files. If
`config.json` is a symlink, for example one placed by a dotfile manager, the
app starts with defaults and Settings says the file is a symbolic link. Saves
are refused while the link is there, so the linked file is never replaced.
Replace the link with a regular file to keep settings changes.

A config whose `version` is above the one this build supports was written by a
newer SceneDeck. This build loads what it understands and shows a startup
notice in Settings, but never moves that file aside or saves over it:
changes made here are not saved, so going back to the newer build loses
nothing. The one value adjusted in memory is a legacy stylesheet path, and
that adjustment is not written back.

Each save of `config.json`, `registry.json`, `show-workspaces.json`,
`bookmarks.json` and the session history holds an advisory lock on a sibling
file named after it (`config.lock`, `registry.lock`, and so on). Two SceneDeck
processes, which the snap build allows, therefore cannot interleave a save of
the same file: the second save is refused with "another running SceneDeck is
saving the same file", writes nothing, and can be retried. Startup takes the
`config.lock` lock too before it moves an unparsable `config.json` aside, and
reads the file again under it: if another SceneDeck has already moved the bad
file and saved a valid one, startup loads that config instead of moving it.
While the lock is busy, startup leaves the file where it is. The lock files are
empty and safe to delete while SceneDeck is not running.

## Config Migration

Schema version `1` stored the color preference as a top-level `theme_mode`
field:

```json
{
  "version": 1,
  "theme_mode": "dark"
}
```

On load, SceneDeck automatically migrates version `1` configs to version `2` by
moving that value to `appearance.mode`, preserving the existing color
preference. Startup writes the migrated config back through the same ordered
save as the Settings page, so a failed write blocks Close until you retry or
choose to lose it. Unknown old or new theme values fall back to `system`.

Version `3` added the `onboarding` section. Migrating a version `2` config sets
`onboarding.welcome_shown` to `true`, because a config file that already exists
belongs to someone who has been using SceneDeck and does not need the first-run
welcome dialog. Only a machine with no config file at all is treated as a first
run.

Version `4` added `legacy_registry_endpoint`. Migrating a version `3` config
records its `obs` endpoint there, so only that endpoint can adopt the legacy
`registry.json`. A host that is not a valid endpoint records nothing.

Version `5` changes no field. It marks configs written since saved connections
(`connection_id` and `connections`) were added.

Migrations are applied in one pass, so a version `1` config lands directly on
the current version. These repairs also run on every load of a config at or
below the current version:

- An empty `connections` list is filled with one connection named OBS that
  takes its ID from `connection_id` and its endpoint from the top-level `obs`.
- An unset `legacy_registry_endpoint` records the `default` connection's
  endpoint, when that endpoint is valid.
- The top-level `obs` is set to the endpoint of the connection that
  `connection_id` names, when that connection exists.
- A legacy `appearance.custom_css.path` key fills `light_path` and `dark_path`
  where they are unset.

A config from a newer SceneDeck does not get the connection repairs above,
and nothing in this list is written back. A legacy `appearance.custom_css.path`
still fills a missing `light_path` or `dark_path` in memory, so the stylesheet
can load. The file keeps `path`.

## Show workspaces and curation data

Current curation is stored in `$XDG_CONFIG_HOME/scenedeck/show-workspaces.json`
(or `$HOME/.config/scenedeck/show-workspaces.json`). Its versioned entries are
keyed by saved connection ID, connected endpoint, and OBS scene collection name.
Each entry holds that show workspace's curation under a `registry` key.
Switching collections automatically selects the matching entry; identical scene
names in other collections or connections do not share metadata. Changing the
endpoint also selects separate curation.

The store keeps at most 64 show workspaces and holds up to 16 MiB. Each entry
records `last_used_unix_ms`. Saving a show workspace updates it. Opening one
updates it with the next store write, so reading never costs a write. Entries
saved before this field existed read as `0`. Creating a show workspace past the
limit removes the least recently used one, but never the one being opened or the
one that adopted the legacy registry. A notification names the collections whose
curation was removed.

The legacy `registry.json` is adopted once, by the first confirmed collection of
the `default` connection at the endpoint in `legacy_registry_endpoint` (or at
the selected endpoint, when that key is unset). On a fresh installation there is
no `registry.json`, so that first show workspace starts empty. The original file
remains untouched. Other show workspaces start empty. Corrupt or unsupported
show workspace data produces an error with Retry in Inventory; it is never
overwritten with an empty fallback. Manage named connections in Settings.

`registry.json` carries a schema `version`, currently `1`; a file without one
reads as version `1`. A file from a newer SceneDeck is read as far as this build
understands it, but registry saves over it fail with Retry instead of dropping
the newer fields. A `registry.json` that cannot be read or parsed at startup
loads defaults and adds a notice to the Settings page; saves refuse to replace
it, so the file stays as it was until you fix it.

All writes and YAML imports capture their destination when accepted. Switching
while an import is running does not redirect it, and controls from the previous
show workspace cannot edit the newly selected one. Loading disables curation
edits until the selected show workspace is available.

Edits appear immediately in the cached view, but persistence is confirmed
separately. Inventory shows a failed-save message and Retry when a curation
write fails. Repeating an unchanged dirty edit also retries retained intent;
successful retry preserves newer accepted edits. Close/Quit keeps unresolved
failures explicit rather than treating a later unrelated save as recovery.

Scene UUID bindings are stored with the show workspace. Confirmed identities
carry metadata and card order across renames, including changes made while
disconnected and simultaneous name swaps. A replacement scene that reuses an old
name does not inherit its curation. Conflicting entries remain in
`retained_scenes`, outside active scene metadata, and appear for review/removal
in Inventory. If the original UUID returns without conflicting curation, its
retained entry can be restored. Unknown identities retain name-based behavior;
duplicate identities do not infer moves. All changes use the same retryable
curation writer.

YAML imports are portable named intent: imported `scene_uuids` are cleared and
rebound to this collection's current inventory. Retained entries remain in the
export, but imported retained UUIDs are cleared so they cannot attach themselves
to a scene in another collection. To resolve a retained conflict manually,
export a backup, move the desired metadata into the named `scenes` entry, and
import it. Merely removing a retained row discards that retained version.

Scene entries also support `favorite` (a boolean, default false) and editable
`tags`. Tags are normalized when edited in Inventory; clearing the last tag
never removes a favorite or another metadata field.

`scene_filter` stores the current `query` and `favorites_only` values. `decks`
maps unique view names to filters of the same shape. Both belong to the selected
show workspace and are included in YAML. Applying a deck changes the current
filter; removing one does not change the current filter or scene metadata. Names
are trimmed and duplicate names are rejected without regard to letter case.
Typing in search changes the view at once but saves `scene_filter` only after
the query has stayed unchanged for one second, as a single write; closing the
window saves a query that has not settled yet.

Curation payload (the `registry` key) within each show workspace entry:

```json
{
  "scenes": {
    "Main": {
      "role": "primary",
      "accent_color": "#336699",
      "icon": "camera",
      "tags": [],
      "protected": false
    },
    "Camera Frame": {
      "role": "module",
      "tags": ["camera"],
      "protected": true
    }
  },
  "scene_order": ["Main", "Camera Frame"],
  "inputs": {
    "Mic/Aux": { "icon": "microphone" }
  },
  "rules": {
    "primary_can_depend_on": [],
    "module_can_depend_on": [],
    "forbidden_edges": []
  }
}
```

Roles:

- `primary`: live-switchable scene.
- `secondary`: valid scene hidden from Live by default.
- `module`: reusable nested scene.
- `raw`: hardware or source wrapper scene.
- `debug`: temporary test scene.
- `archive`: preserved scene, kept off Live and out of scene switching.

The UI edits scene roles, optional scene accent colors, scene and source icons,
scene ordering, and stale entries. Accent colors use `#RRGGBB`; Live renders a small accent chip that stays separate
from Program/Preview state and image shading. Tags, protected flags, and custom
rule fields remain available in the file for curation metadata and Doctor logic.

`icon` holds a key from SceneDeck's curated icon catalogue — `camera`,
`microphone`, `game`, and so on — not a raw Nerd Fonts glyph name, so the
underlying glyph can change without invalidating saved curation. An unknown key
is ignored and the scene or source simply shows no icon. Scene icons are chosen
in Inventory; audio source icons come from the overflow button on an audio card.

`inputs` holds per-audio-source metadata keyed by OBS input name. It currently
carries only icons, and is omitted entirely when no source has one.

`scene_order` stores the order chosen by dragging scenes in Inventory. Inventory
and Live use this order; newly discovered scenes not yet listed are appended.

### Explicit action bindings

Each show workspace's curation stores `action_bindings`: an ordered list of an
explicit `action`, an `enabled` flag and a `shortcut` containing a logical `key`
and exact `ctrl`/`alt`/`shift`/`logo` modifiers. Configure these in Settings
rather than editing the representation directly. Older curation defaults to an
empty list. Bindings are independent of `scene_order`, saved decks and the first
ten slots.

Known target UUIDs are preserved through local saves and renames and used for
OBS mutation requests. A known UUID never falls back to a reused name. A target
`uuid` is either `null` or a non-empty, non-nil UUID; an empty string or the nil
UUID makes the file fail to load. YAML imports keep the target identity but
disable every binding for review in the destination show workspace. Invalid,
duplicate or reserved keys cannot dispatch a custom action. Changing the
scene-slot configuration can disable a conflicting custom binding without
discarding it. Disabling slot hotkeys does not disable explicit bindings.

### Live quick actions

`quick_actions` is an ordered list of `{ action, enabled }` pins in each show
workspace's curation. Older curation defaults to an empty list. Configure pins
through the Live strip's add button and each pin's menu. Local JSON saves
preserve order, identity and enabled state. YAML imports preserve action
identity and order but disable every pin for review. No keyboard assignment or
scene slot is implied.

Pins and action bindings share the operator-action representation. Explicit mute
and filter setters retain their requested values; mute/filter toggles resolve to
the opposite of a current observation before dispatching an explicit setter.
Media/filter pins contribute property reads while enabled. Unknown or failed
observations never imply an off state, and refreshing never queues a future write.

## YAML Import and Export

The **Scene setup file (YAML)** row in Inventory exports the selected show
workspace's curation to a YAML file and imports one back. The file holds the
same keys as the curation payload above: scenes with their roles, accents,
icons, tags, favorites and protected flags, `scene_order`, retained scenes,
source icons, the current filter and decks, action bindings, quick actions,
audio health rules, audio presets and graph rules. It never holds settings,
saved connections or passwords.

Example:

```yaml
scenes:
  Main:
    role: primary
    accent_color: "#336699"
    tags:
      - live
    protected: false
scene_order:
  - Main
rules:
  primary_can_depend_on: []
  module_can_depend_on: []
  forbidden_edges:
    - [primary, debug]
```

Import replaces the selected show workspace's curation with the file's content.
Other show workspaces and `config.json` are left alone. Before anything is
written, SceneDeck applies these rules:

- The file must be at most 8 MiB of valid YAML. Malformed YAML is reported and
  nothing is replaced.
- It is refused if it holds more than 2,000 scenes, `scene_order` entries or
  retained scenes; 200 decks, action bindings or quick actions; 500 source
  icons or audio health rules; 64 tags on one scene; 64 entries in one graph
  rule list; or any name or value longer than 512 bytes.
- `scene_uuids` and retained-scene UUIDs are cleared. Scenes bind again by name
  to this collection's inventory, and a retained entry cannot attach itself to
  a scene here.
- Every action binding, quick action and audio health rule is disabled, so you
  review them before they act on this production.

The import is written on the same ordered lane as other curation saves, and the
new curation appears only after that write succeeds.

## Saved connections

`connections` stores each connection’s immutable `id`, editable `name`, and
`obs` host/port. `connection_id` selects the setup to use for the next connection.
The top-level `obs` object remains the selected endpoint snapshot for existing
callers; loading resolves it from the selected saved profile. Use Settings to
edit profiles and apply host/port/name changes together. New connections get a
new ID and default endpoint; they do not copy another connection’s password.

The existing setup becomes the `default` connection named OBS. Config writes
materialize this profile before reconnect reads settings, and migration retains
the original endpoint used for the one-time adoption of the legacy registry.
Renaming a connection preserves its credential identity and curation. Choosing a
different endpoint selects separate curation once that endpoint and collection
are observed.

Selecting a saved setup does not change the current OBS session. **Connect saved
setup** waits for its configuration save to succeed before requesting a new
connection. The status row identifies the connection and endpoint OBS is
actually using. A failed save does not trigger reconnect.

## Secrets

Each connection’s OBS password is stored through the system Secret Service
(GNOME Keyring, KWallet, or any service that owns `org.freedesktop.secrets`).
It is not written to configuration, show workspaces, or YAML exports. When no
secret service can start, the password stays optional. A saved password is
then kept in `$XDG_CONFIG_HOME/scenedeck/credentials.json`, mode `0600`,
unencrypted. A locked secret service is not bypassed: SceneDeck waits for the
unlock instead of writing a second copy. A password saved in the file moves
into the secret service the next time that service accepts a write.

Startup does not read the password store. Settings reads the selected
connection's password in the background, and the connection fields stay
disabled until that read answers. Connecting reads the password again.

The default connection keeps the existing `obs-websocket` keyring username.
Other connections use `obs-websocket:<connection-id>` under the same application
ID, with no fallback to the default credential. Selecting another profile clears
the password field before its own credential is read. Failed reads remain empty
and are reported in Settings. Delayed writes retain their original destination
and cannot update another selected connection’s password field.

## Preflight plans

The additive `preflight_plans` array defaults to empty in older configuration
files. Each entry contains `connection`, `endpoint`, and `plan`. The key uses the
actual connected profile ID and endpoint; `plan.expected_collection` is an explicit
expectation, independent of OBS's currently selected collection. Renaming a saved
connection preserves the key; changing its endpoint selects a separate plan.
Ambiguous duplicate entries are not silently selected; an explicit editor save
replaces entries for that exact key.

A plan contains `required_scenes` and optional `microphone` identity targets
(`name`, optional `uuid`), `check_microphone`, `minimum_disk_mib` (null skips the
check; zero is invalid), `manual_items`, and `review_before_output` (default false).
Checklist completions, signal latches and report results are never persisted.
The editor refuses to save an `expected_collection` longer than 256 characters,
more than 50 `manual_items`, or an item longer than 200 characters, so one
pasted block cannot push the file past its size limit. Loading applies no such
cap: a longer plan saved by an earlier version still loads.
Saves use the ordered configuration writer; failure remains visible in the editor
and can be retried. This data contains no OBS credentials.


### Audio health rules

Each show workspace's curation has an additive `audio_alerts` array, empty by
default. A rule contains `target: { name, uuid }`, `enabled`, `silence`, and
`clipping`. All three booleans default to false when omitted. Targets preserve
identity across renames; a known UUID never falls back to a reused name. Portable
YAML imports retain targets and warning choices but force `enabled: false` for
review. Rules are separate from `preflight_plans`.

Stats → Live health alerts → Audio monitoring manages these rules. The
editor preserves missing targets, uses the actual connected show workspace
rather than the profile selected in Settings, and saves on the ordered curation
lane. Save failures retain their intended writes for retry. Scope or external
rule changes retire an open editor. Runtime meter evidence is not serialized.
Optional session history retains alert transitions.

Built-in audio thresholds are fifteen seconds at/below −50 dBFS post-fader (or
muted) for silence and one second at full scale pre-fader for clipping while
unmuted. Both require fresh, valid meters (at most two seconds old) and ten
seconds of clear readings to recover. Rules run whenever that show workspace is
connected, independently of output activity. Disable a rule for intentional
silence.


## Explicit bookmarks

`bookmarks.json` lives beside `config.json`. It holds explicitly created operator
notes and is independent of optional automatic session history. Version 1 stores
monotonically allocated bookmark/session IDs, UTC creation time, local session
elapsed time, original connection/endpoint/collection/scene context, and separate
recording-time evidence (`unavailable`, `inactive`, or an observed duration with
pause state and sample age). Credentials are not included.

The startup worker reads the file before GTK. Missing files start empty; corrupt,
unsupported or unreadable files disable edits and are never replaced with defaults.
Writes use a dedicated FIFO background lane and atomic replacement, with visible
failure/retry state and shutdown draining. Every write validates the existing file
and its replacement. The archive admits at most 2,000 named notes and a 16 MiB
serialized file. IDs are retained across deletes/restarts; old notes are not
silently dropped to make room for new ones.

## Session report exports

Current and recent session reports retain eight sessions in memory, up to
4,096 events and 2,048 telemetry samples each, with explicit omission counts.
Session reports in Stats offers JSON/CSV export to a user-selected path. Exports
use atomic background writes, retain observed evidence separately from requests
and acknowledgements, and contain no configuration or connection password. The
OBS endpoint, connection name and OBS host paths are replaced with `[redacted]`
unless the operator ticks the matching include option in the report window.
Event text and bookmark names are scrubbed too: endpoints, their bare hosts and
the connection name as whole words, recorded paths wherever they appear.
`session_history` defaults to `{ "enabled": false, "retain_sessions": 8 }`.
Retention is bounded to 1–32 sessions. Settings → Session history applies both
choices explicitly. Disabling leaves saved reports intact; reducing retention
while enabled removes the oldest saved sessions. Receipt/session order, rather
than wall-clock sorting, handles clock changes.

Optional history is stored at `$XDG_STATE_HOME/scenedeck/session-history.json`, or
`~/.local/state/scenedeck/session-history.json` when XDG_STATE_HOME is unset.
Version 1 has a 64 MiB file limit and at most 32 reports. A sibling `.lock` file
serializes cooperating writers; writes compare the loaded archive before atomic
replacement and refuse conflicting external changes. Unsupported, malformed,
symlink and special-file inputs are preserved. Reload/retry keeps locally owned
report changes while rereading disk. Explicit clear can be retried without
resurrecting the removed reports.

A session's `ended` event stores a stable `reason` code: `reconnected`,
`app_closed`, `exit_requested`, `disconnected` or `connection_error`. The
report viewer translates it when it shows the report, so saved history and JSON
exports no longer change language with the locale. Reports saved by earlier
versions hold the translated label itself; they load unchanged and show that
text as saved. A `health` event stores the alert `kind` (for example
`network_drops` or `audio_silence`) and its `phase` (`active`, `recovering`,
`unobserved`, or `null` once the alert cleared, which does not imply recovery).

History contains bookmark IDs, not copies of bookmark names/content. Startup
marks reports lacking an end as interrupted with an unavailable end time. The
original archive remains the expected disk snapshot until a write succeeds.
Settings and history failures have separate retry evidence. Accepted writes
participate in the Close/Quit and shutdown drains, including when a detached
window is the last open window. A failed final save keeps an explicit retry,
cancel or informed abandonment decision available before application exit.

### Audio presets

Each show workspace's curation may contain `audio_presets`, a map from preset
name to selected-input settings. Older curation defaults to an empty map. Names
must be nonempty, trimmed, contain no control characters and contain at most 80
characters. At most 64 presets with 1–64 unique inputs each are accepted.

```json
{
  "audio_presets": {
    "Interview": {
      "inputs": [
        {
          "target": { "name": "Microphone", "uuid": null },
          "muted": false,
          "gain": 0.5
        }
      ]
    }
  }
}
```

`gain` is a finite linear multiplier in OBS's supported range 0–20; zero means
digital silence. This preserves observed gain independently of the fader's dB
range. See
[OBS SetInputVolume](https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md#setinputvolume).
The editor stores a UUID whenever one was observed. A saved UUID never resolves
to a different input merely because its name was reused. Invalid gain, duplicate
targets, unknown preset fields or exceeded limits fail parsing without replacing
the original file. Show workspace writes and imports use the existing curation
lane.


### Desktop shortcut registration

Global shortcuts reuse the current show workspace's enabled `action_bindings`.
Registration is explicitly enabled for the current connection session in the
shortcut manager and is not written to config or show workspace files.
Desktop-selected keys and permissions belong to the GlobalShortcuts portal.
Re-enable after connection, show workspace or binding changes or reopening the
main window. App-local bindings continue to persist normally; registered desktop
actions temporarily suppress their corresponding local keys to avoid duplicate
dispatch.
