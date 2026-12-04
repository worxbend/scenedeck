# Manual Test Runs

Record manual validation against a real OBS instance here. Use blocked entries
when a prerequisite is unavailable; do not infer results from unit tests or
source inspection.

## 2026-10-19 · Scene-wall redesign — completed with recorded limits

Final executable `f4c30ef96b17cca2b5387fd13eae02e25bd89c2727196c1d611f9c677541e8d9`.
Screenshots and raw evidence for this run are kept locally, not in git.

The suite passed 454 tests plus 9 separate native/locale tests; all format/check/
build/Clippy/audit/dependency-policy gates passed. Native coverage includes
Inventory widths/roles/order/icons/accents/YAML, Studio/cards/Take/transitions,
Sources Save/conflict/visibility/filter/media/advanced audio, output recording/
replay/camera, keyboard/focus, generated Orca speech and popup retention. The 69
app-theme captures, 60 core locale frames, six corrected Sources locale frames,
and later compiled-app supplements retain their actual binary hashes.

Six/twenty-scene and 800ms delayed-image fixtures met the recorded preview targets;
no new captures occurred while disabled, hidden, minimized or disconnected.
No broadcast was started. Simple/MKV split/chapter rejection, playlist/mode/
Escape limits, speech/editorial scope, startup incidents and the old site assets
remain explicit. The disposable OBS settings/registry were restored, 14 exact
load scenes removed and verified owned test processes stopped. Historical
operating-workspace results below predate this redesign and contain retired features.

## 2026-10-19 · OBS-only operating workspace

Implementation baseline: `003d9ba1aa72cdbddb16884c9eb0a8b97704418b`, with
uncommitted feature changes. OBS 32.2.2 / obs-websocket 5.7.4 at the isolated
loopback endpoint `127.0.0.1:4457`, authentication disabled for this fixture.
Both applications used disposable configuration directories and local test
media. GTK interactions used AT-SPI and X11 keyboard/window control.

Observed passes include Studio Stage/Take, recording pause/resume and stop
confirmation cancellation, replay saving with observed saved event/path,
explicit text Save and external-edit conflict protection, setup expectations,
read-only rehearsal difference, watched-source persistence and repeated manual
cues with independent local Next position. Wide/compact English and enlarged
Ukrainian light layouts were captured. A tools-pane minimum-size issue and
inspector focus lifecycle warning were fixed during this run.

This entry does not claim a complete focused Mixer mode/Retry/echo/churn run,
Orca speech, native-speaker review, remote-host/version qualification, virtual-camera
operation or successful split/chapter recording formats. No broadcast occurred.

## Focused Mixer Refresh Contract Entry Template

Use this structure for both blocked and passed focused Mixer runs. Mark a case
as passed only when the listed interaction was actually exercised against OBS
and SceneDeck.

Evidence gate:

- Treat this as an environment-readiness gate before it is a focused Mixer
  interaction run. Do not record a new focused Mixer run until every gate item
  passes.
- Verify OBS is running.
- Verify OBS WebSocket reachability and authentication mode first; record the
  host and port, but do not record secrets.
- Record OBS and obs-websocket versions from the environment used for the run.
- Verify or create a temporary fixture with at least two scenes, at least one
  global audio input, and at least one scene-specific audio input present in
  only one fixture scene.
- Verify an interaction/control path that can switch Mixer modes, select Mixer
  scenes, click Retry, set Mixer search text, and trigger page renders for the
  exercised cases.
- If any gate item fails, record only a readiness-blocked prerequisite entry
  instead of rerunning the interaction checklist. Make no pass/fail claims for
  ComboRow timing, Retry behavior, mute echoes, volume echoes, stale cards,
  visual layout, or rebuild churn.

Status: Passed, Failed, or Blocked.

Scope: focused Mixer interaction run for ComboRow mode and scene changes, Retry
after selected/pinned refresh failures, OBS mute and volume echo reconciliation,
stale visible cards, and perceived rebuild churn.

Environment:

- SceneDeck build: version and git commit.
- Host: OS and desktop/session type.
- Run context: interactive desktop, UI automation, or non-interactive session.
- OBS version: exact version and how it was collected.
- obs-websocket version: exact version and how it was collected.
- OBS WebSocket: host, port, reachability, and authentication state without
  recording secrets.
- OBS inventory: scene names/count, global audio inputs, and the differing
  scene-specific audio inputs used for the run.

Prerequisite result:

- OBS running: pass/fail.
- OBS WebSocket reachable: pass/fail.
- OBS WebSocket authentication mode verified without recording secrets:
  pass/fail.
- OBS version recorded: pass/fail.
- obs-websocket version recorded: pass/fail.
- At least two scenes: pass/fail.
- Global audio inputs available: pass/fail.
- Differing scene-specific audio input available between two scenes:
  pass/fail.
- Interaction/control path can switch Mixer modes, select scenes, click Retry,
  set search text, and trigger renders: pass/fail.
- SceneDeck GTK ComboRows and visible Mixer cards inspectable, when using an
  interactive desktop path: pass/fail/skipped with reason.
- Non-destructive selected/pinned refresh failure setup available: pass/fail or
  skipped with reason.

Executed observations:

- ComboRow Active mode changes and scene following: pass/fail with notes.
- ComboRow Selected mode fallback and explicit scene changes: pass/fail with
  notes.
- ComboRow Pinned mode explicit target and fallback order: pass/fail with
  notes.
- Retry after failed selected/pinned refresh: pass/fail with notes.
- OBS mute echoes updating visible Mixer cards: pass/fail with notes.
- OBS volume echoes updating visible Mixer cards: pass/fail with notes.
- Stale visible cards after OBS echoes: pass/fail with notes.
- Perceived rebuild churn during repeated volume echoes: pass/fail with notes.

Skipped cases:

- List each skipped case and the exact prerequisite or safety reason.

Non-claims:

- State every behavior that was not exercised. For blocked runs, explicitly say
  no pass/fail behavior is claimed for unexecuted ComboRow changes, Retry,
  mute echoes, volume echoes, stale cards, visual layout, or rebuild churn.

## Focused Mixer Inspection Run Template

Use this structure for focused Mixer runs that capture the opt-in structured
inspection output. Mark every case `pass`, `fail`, `blocked`, or `skipped`,
and include an explicit reason in the row. Do not convert inspection output
into claims about pointer interaction success, visual layout quality, or
perceived rebuild churn unless those were also observed in an interactive
session.

Status: Passed, Failed, Blocked, or Mixed.

Scope: focused Mixer render-state inspection using the debug inspection path,
optionally paired with interactive OBS and GTK observations.

Evidence gate:

- Do not start a focused inspection run until OBS is running, OBS WebSocket
  reachability and authentication mode are verified, OBS and obs-websocket
  versions are recorded, a temporary two-scene fixture with global and
  scene-specific audio inputs exists, and an interaction/control path can
  switch Mixer modes, select scenes, click Retry, set search text, and trigger
  renders.
- If the gate is not satisfied, record a readiness-blocked prerequisite entry
  only instead of rerunning the inspection cases. Do not claim ComboRow timing,
  Retry behavior, mute/volume echoes, stale-card behavior, visual layout, or
  rebuild churn from source inspection or from an incomplete environment probe.

Inspection contract:

- `SCENEDECK_MIXER_INSPECT=1` lines describe the rendered Mixer branch that
  appended placeholders or visible cards, not merely the raw pre-render reducer
  state.
- When a scene-specific missing state dispatches an automatic refresh and the
  page shows the loading/requested placeholder, record the inspection status as
  loading/requested. Do not treat that branch as a passing `missing` result.
- Loaded scenes with no audio sources and loaded scenes with audio sources
  hidden by search are separate rendered states. Record `No Audio Sources` and
  `No Matching Audio Sources` evidence separately when those cases are
  exercised.
- Structured `volume_label` evidence is valid visible-card evidence only
  because inspection output shares the same dB formatter used by rendered Mixer
  audio cards. Do not accept labels produced by a duplicated inspection-only
  formatter as proof of the visible card label.
- Structured inspection can support rendered state and card-data claims. It
  still does not prove pointer interaction success, visual layout quality, or
  perceived rebuild churn without an interactive observation or equivalent
  instrumentation.

Environment:

- SceneDeck commit: `TODO`.
- OBS running: `TODO`.
- OBS version: `TODO`.
- obs-websocket version: `TODO`.
- WebSocket URL/auth mode: `TODO`; do not record secrets.
- Desktop/session type: `TODO`.
- Fixture scene names: `TODO`.
- Global input names: `TODO`.
- Scene-specific input names: `TODO`; identify which fixture scene owns each
  scene-specific input.
- Interaction/control path: `TODO`; must cover Mixer mode switching, scene
  selection, Retry activation, search text entry, and render triggering.
- Inspection method: `SCENEDECK_MIXER_INSPECT=1` structured output,
  interactive desktop observation, UI automation, or a combination.
- Captured structured inspection lines: paste the relevant lines or reference
  the attached log artifact.

Fixture notes:

- Use a throwaway OBS profile or clearly temporary `SceneDeck Test ...` scenes.
- Keep at least one global audio input visible in both fixture scenes.
- Keep at least one scene-specific audio input present in only one fixture
  scene.

Per-case results:

| Case | Result | Explicit reason and evidence |
| --- | --- | --- |
| Active mode following | TODO: pass/fail/blocked/skipped | TODO: cite the inspection line showing mode, visible source, and visible input names, or explain why unavailable. |
| No Active scene-specific refresh target | TODO: pass/fail/blocked/skipped | TODO: cite the inspection line showing no scene-specific refresh target in Active mode, or explain why unavailable. |
| Selected direct | TODO: pass/fail/blocked/skipped | TODO: cite selected scene, refresh target/reason, render source/status, and visible card input names. |
| Selected fallback | TODO: pass/fail/blocked/skipped | TODO: cite fallback reason, effective refresh target, render source/status, and visible card input names. |
| Pinned direct | TODO: pass/fail/blocked/skipped | TODO: cite pinned scene, refresh target/reason, render source/status, and visible card input names. |
| Pinned fallback | TODO: pass/fail/blocked/skipped | TODO: cite fallback reason, effective refresh target, render source/status, and visible card input names. |
| Missing to automatic loading/requested placeholder | TODO: pass/fail/blocked/skipped | TODO: cite the inspection line from the rendered branch showing loading/requested placeholder state after automatic refresh dispatch, or explain why unavailable. |
| Retry after failure | TODO: pass/fail/blocked/skipped | TODO: cite error/loading/Retry visible and enabled state before and after retry, or explain why failure setup was unavailable. |
| Loaded with no audio sources | TODO: pass/fail/blocked/skipped | TODO: cite the rendered status for `No Audio Sources` and the empty visible card list, or explain why no empty fixture scene was available. |
| Loaded with no matching audio sources | TODO: pass/fail/blocked/skipped | TODO: cite the rendered filtered-empty status for `No Matching Audio Sources`, the search query/filter used, and the empty visible card list. |
| OBS mute echo | TODO: pass/fail/blocked/skipped | TODO: cite before/after inspection lines showing the visible card mute state changed for the expected input. |
| OBS volume echo | TODO: pass/fail/blocked/skipped | TODO: cite before/after inspection lines showing the visible card volume value/label changed for the expected input. |
| Stale visible cards | TODO: pass/fail/blocked/skipped | TODO: cite inspection lines proving cards matched the current render source after scene or OBS input changes, or describe the stale mismatch. |
| Rebuild churn | TODO: pass/fail/blocked/skipped | TODO: cite interactive observation or instrumentation; inspection lines alone do not prove perceived churn. |

Inspection evidence captured:

- Mode, selected scene, and pinned scene: `TODO`.
- Scene-specific refresh target and fallback reason: `TODO`.
- Render source kind and rendered status: loading/requested placeholder, error
  placeholder, missing/no target, loaded cards, loaded with no audio sources,
  or loaded with no matching audio sources after filtering: `TODO`.
- Visible card input names: `TODO`.
- Mute states: `TODO`.
- Volume values and labels: `TODO`; for labels, note that the build shares the
  rendered audio-card dB formatter.
- Retry visible/enabled state: `TODO`.

Non-claims:

- List any behavior not exercised. If this run used only structured inspection
  output, explicitly state that it does not prove pointer interaction success,
  visual layout quality, or perceived rebuild churn. For readiness-blocked
  runs, also explicitly preserve non-claims for ComboRow timing, Retry
  behavior, mute/volume echoes, stale cards, visual layout, and rebuild churn.
