# Manual Test Plan

Use this checklist for operational validation before a release or commit that
touches OBS connection, output controls, themes, recording paths, or audio
mixer behavior.

## Prerequisites

- Use an isolated OBS instance with disposable profile, collection, config and
  local outputs. Record paths/ports and hash any real config that must stay
  untouched; never attach this test run to an active broadcast.
- OBS WebSocket is enabled.
- SceneDeck can connect to the configured OBS host, port, and password.
- OBS has at least two scenes, at least one audio source, and one scene-specific
  audio source.
- Recording is configured to write to a safe local test directory.
- Streaming is either pointed at a safe test target or skipped if no safe target
  is configured.

## Checklist

The OBS-only operating workspace has a separate [guide](obs-operating-workspace.md).
Record results in [manual test runs](manual-test-runs.md); this checklist alone
is not evidence of a pass.

### Owned Scene Items and Shared Sources

1. In a disposable collection, create two instances of one input, a nested
   scene and a group reused by several scenes.
2. Open Sources from the topbar and inspect a scene without switching Program.
   Search for an
   input and a container name; clear the search.
3. Toggle one item and compare its owner/item ID and enabled state with OBS.
4. Open the input details and follow a Used in link.
5. Rename/remove fixture items externally and refresh. Exercise a failed read,
   then reconnect or change collection while a read is outstanding.

Expected result: inspection does not switch Program; repeated items remain
distinct; shared-input controls explain their scope; missing/partial reads stay
unknown. Old callbacks/results cannot modify or repopulate a new session or
collection. Failed or stale observations disable mutations until refreshed.

### Scene Wall, Studio and Source Details

1. At 1280 × 800 with six scenes, compare previews disabled/enabled. Inspect
   bright, dark, detailed and unusual-aspect images, long names, registry accents,
   Program, Preview, both tallies, hover and keyboard focus. Capture screenshots.
2. In direct mode, activate a card and shortcut; verify Program changes. Toggle
   Studio in the topbar and externally in OBS; verify the switch follows without
   switching a scene. In Studio mode cards/shortcuts change only Preview. Check
   the conditional transition/duration/Take row and fixed-duration transitions.
3. Disable previews with a capture pending, leave Live, hide the window and
   disconnect. Verify capture scheduling/cancellation with request traces; return
   and reconnect/change collection while replies are delayed. Reject old images.
4. Inspect supported media transport/seek, filters and advanced audio on Sources.
   Leave the chosen media detail or Sources; verify selected-media polling stops.
5. Edit built-in text, Cancel, then explicitly Save. Make an external OBS edit
   while a draft is open and confirm conflict protection. Change source/scope
   with a draft and check the displayed context. Type scene digits into inputs.
6. With selected media playing, hold its monitor dropdown open across media
   ticks; it must remain open. Verify a read failure or scope loss invalidates it.
   Expand long structural usage paths and refresh; retain expansion and the
   same focused path Button without forcing horizontal overflow.
7. Expand/collapse Live audio; verify mute/gain/meters and detailed Mixer modes.
   Keep grid scrolling separate from audio/output controls.

Expected result: scene switching dominates Live. Rounded images retain readable
opaque titles and independent state/focus cues. Missing images do not disable
fresh controls. Unknown/stale mode blocks affected actions. Source inspection
never switches Program; unsupported/error states do not enable stale writes.

### Thumbnail Performance

1. Run isolated six- and twenty-scene fixtures with a moving source. Record
   resolution, capture p50/p95, response bytes/second, in-flight/queued requests,
   cache size, app input responsiveness and mean OBS render time with previews
   off/on. Include a remote-delay fixture and rapid page/reconnect races.
2. Confirm one capture at a time, request/rate/cache bounds and independent
   two-second transaction timeout and independent 15-second failed-scene
   backoff. Include the four native calls per successful capture (collection,
   video settings, image, collection) in latency/traffic counts, and verify
   portrait/wide-canvas dimension fitting and matte presentation.
   Trace zero further capture work while disabled,
   hidden or disconnected. Exercise an unavailable screenshot capability.
3. Investigate any preview-caused input stall above 100 ms or sustained mean
   OBS render-time increase above 1 ms. Reduce capture size/rate if needed and
   repeat affected measurements. Keep defaults conservative until qualified.

Expected result: measured budgets and exact gaps are recorded separately from
code bounds. OBS controls/results remain responsive when captures fail or lag.

### Recording, Replay and Output Evidence

1. Use a safe local recording directory. Start, pause, resume and stop a test
   recording. Cancel a stop confirmation once before confirming it.
2. Start replay buffering, save a replay, wait for OBS's saved event, then stop.
3. Compare the result tray's request, acknowledgement and observed entries.
   Copy a reported path and verify it is labeled as an OBS-host path.
4. With a compatible recording configuration, exercise split-file and chapter
   requests. Separately verify rejection from an incompatible configuration.
5. Exercise virtual-camera start/stop on a machine with its output available.
6. Check unsupported requests, delayed output events and disconnect while an
   operation is pending. Check explicit stop-and-disconnect cancellation.

Expected result: pause preserves an active recording; transitions guard duplicate
requests; acknowledgement alone never claims a saved file. Late or unrelated
observations remain separate evidence. Failed/aged/scope-lost requests remain
failed or unconfirmed. Never substitute a real broadcast for a local test.

### Retired Workflow Files and Retained Activity

1. Confirm retired rehearsal and cue surfaces remain removed. The new Preflight,
   health alerts and session reports must use their own scoped models and must
   not import retired setup expectations.
2. Put an existing `workflows.json` in disposable config, record its hash, run
   connected Live/Sources/output scenarios and restart. Confirm no routine
   workflow reads/writes and identical file bytes afterward.
3. Inspect Stats activity/markers, including an event outside retained history.
   Confirm activity remains bounded session context and output evidence remains
   available through the output menu.

### Responsive, Themes and Accessibility

1. Capture Live in both card modes at 640, 800, 1280 and 1600 logical pixels;
   repeat at 125% and 200% text size with German and Ukrainian long labels.
   Inspect Sources list/detail/Back, Inventory, Mixer, Doctor and Stats.
2. Inspect all 12 theme families in both light/dark variants with both card
   modes. Include Program, Preview, both tallies, focus, registry accent, pending,
   unavailable images and active outputs. Index all 24 variants explicitly.
3. Check custom light/dark examples, previous custom selectors, System switching,
   desktop/App Motion preferences and high contrast. Record GTK CSS warnings and
   measured contrast: normal text 4.5:1, large text and key boundaries/focus 3:1.
4. Select every role in Inventory. Check that scene names and role descriptions
   wrap and that the role controls move below the scene details at compact and
   enlarged widths. Test drag and keyboard ordering, refresh/restart
   persistence, icons/accents and the YAML metadata roundtrip.
5. Traverse cards, topbar Studio, transition/Take, audio, outputs and contextual
   source editing by keyboard. Refresh images/state during focus and drafts.
   Inspect AT-SPI names/state and run Orca separately where available.

Expected result: essential actions remain reachable without horizontal clipping;
role labels wrap; focus survives image updates; text entry never switches scenes.
Named badges/focus treatment supplement color. Record actual screen-reader
speech separately from accessible-tree inspection and do not infer visual
success from compilation.

### OBS Connect and Disconnect

1. Start SceneDeck with OBS running.
2. Connect from the sidebar.
3. Confirm Live, Mixer, Graph, Inventory, and Doctor receive OBS scene data.
4. Disconnect from the sidebar.
5. Reconnect without restarting SceneDeck.

Expected result: connection status changes accurately, disconnected views do not
show stale controls as usable, and reconnecting restores scenes, audio, profile,
collection, and output state.

### Theme Switching

1. Open Settings.
2. Switch between System, Light, and Dark color schemes.
3. Switch between at least two built-in theme families.
4. Navigate across Live, Mixer, Inventory, Graph, Doctor, and Settings.

Expected result: the selected appearance applies immediately, text remains
readable, controls remain visible, and navigation does not reset OBS state.

### Valid Custom CSS

1. Create a small valid custom CSS file, such as changing a card border color.
2. Set it as the active custom CSS path for the current color scheme in
   Settings.
3. Navigate away from and back to Settings.
4. Restart SceneDeck.

Expected result: the CSS applies immediately, persists across restart, and does
not break built-in layout or controls.

### Invalid Custom CSS

1. Set a custom CSS path that exists but contains invalid CSS.
2. Set a custom CSS path that does not exist.
3. Reset the custom CSS path.

Expected result: SceneDeck stays usable, reports or surfaces the load failure,
keeps the built-in theme fallback, and recovers when the path is reset.

### Stream Start and Stop Confirmations

1. In Settings, enable Confirm stream start and Confirm stream stop.
2. On Live, click Start stream and cancel the confirmation.
3. Click Start stream again and confirm.
4. Click Stop stream and cancel the confirmation.
5. Click Stop stream again and confirm.
6. Disable Confirm stream start and Confirm stream stop, then repeat start and
   stop.

Expected result: canceled confirmations do not send OBS output commands,
confirmed actions update button labels and output state, pending controls are
disabled during transitions, and disabled confirmations run immediately.

### Recording Start and Stop Confirmations

1. In Settings, enable Confirm recording start and Confirm recording stop.
2. On Live, click Start recording and cancel the confirmation.
3. Click Start recording again and confirm.
4. Click Stop recording and cancel the confirmation.
5. Click Stop recording again and confirm.
6. Disable Confirm recording start and Confirm recording stop, then repeat
   start and stop.

Expected result: canceled confirmations do not send OBS output commands,
confirmed actions update button labels and recording state, pending controls are
disabled during transitions, and disabled confirmations run immediately.

### Recording Path Copy

1. Start a recording from Live's output bar.
2. Stop the recording and wait for OBS to report the final output path.
3. Use the recording path copy button.
4. Paste into a text field outside SceneDeck.

Expected result: the copied text is the latest OBS recording path, the record
status tooltip reflects the same path, and no stale path is copied after a newer
recording completes.

### Scene Hotkeys: Modifier Binding

1. Connect to OBS with at least three `Primary` scenes assigned in Inventory.
2. Open Live and confirm the first cards show badges `1`, `2`, `3`, and that the
   caption beside the Scenes heading reads `Press Ctrl+1 … 0`.
3. Press `Ctrl+1`, then `Ctrl+3`.
4. Press `Ctrl+9` with fewer than nine cards present.
5. Press plain `1`, then `Ctrl+Alt+1`.
6. Reorder the scenes in Inventory, return to Live, and press `Ctrl+1` again.
7. Open Settings, switch to another page such as Doctor, and press `Ctrl+1`.

Expected result: `Ctrl+1` and `Ctrl+3` switch to the first and third cards; an
unbound digit replaces the caption with a "no scene" notice for about two
seconds and switches nothing; neither the bare digit nor the extra modifier
switches anything; badges and shortcuts follow the new Inventory order; and no
switch happens from a page other than Live.

### Scene Hotkeys: Bare Digits and Leader Key

1. Open Settings → Scene hotkeys and select the digit-only combination.
2. Return to Live and press `1`, then `2`.
3. Go back to Settings, select the leader style with Space as the leader, and
   set the leader timeout to its minimum.
4. Return to Live, press Space, and confirm the caption reads `Leader armed`.
5. Press `1` while armed.
6. Press Space, wait past the timeout, then press `1`.
7. Press Space, then Escape.
8. Press Space alone with the Settings page open and a text field focused.
9. Turn Scene hotkeys off and press the previously working keys.

Expected result: bare digits switch scenes; Space arms the leader and the next
digit switches; an expired or Escape-cancelled leader switches nothing and
restores the normal caption; the leader never arms while a text field has focus
and typing a space there is unaffected; and with hotkeys off no digit switches a
scene, the badges disappear, and the caption is hidden.

### Volume Meters Track OBS

1. Connect to OBS with at least one microphone and one desktop-audio source.
2. Open Live and compare each card's meter with the matching meter in OBS.
3. Speak into the microphone, then stop, and watch the bar fall.
4. Push a source until it reaches the red zone, then let it go quiet, and check
   the peak-hold bar within the following twenty seconds.
5. Mute a source in OBS.
6. Pull a source's fader down while it is still producing audio.
7. Switch to a stereo source, and to a mono one if you have one.
8. Leave Live for Settings for a minute, then return.
9. Disconnect from OBS.

Expected result: the columns match OBS's own meter; the bar jumps up instantly
and falls off gradually; the peak-hold bar keeps the loudest recent peak and its
colour, then drops; a muted source empties its column while the dot at the base
keeps showing device level; lowering the fader lowers the column but not the
base dot; the column count follows the source's channel count; returning to Live
does not make the bars jump; and disconnecting empties every meter rather than
freezing it.

### Scene and Source Icons

1. Open Inventory and choose an icon for two scenes from the picker at the left
   of each row.
2. Go to Live and check both scene cards.
3. Return to Inventory and clear one of the icons.
4. Open an audio card's overflow button on Live, choose an icon, and check the
   card's scope bar.
5. Open the Mixer page and confirm the same source shows the same icon.
6. Restart SceneDeck.
7. Inspect this connection/collection entry in `show-workspaces.json` and confirm
   the `icon` keys and the `inputs` section. The legacy `registry.json` is retained.
8. Hand-edit one icon key to something invented, and restart again.

Expected result: icons appear beside the scene name on Live cards and in the
scope bar of audio cards; clearing one removes it everywhere; both surfaces
agree; the choices survive a restart; and an unknown key silently falls back to
no icon rather than breaking the row.

### Active Mixer Follows OBS Scene

1. Open Mixer and select Active mode.
2. Change the program scene from OBS.
3. Change the program scene from SceneDeck Live scene cards.
4. Repeat with scenes that have different audio sources.

Expected result: Active Mixer target follows the current OBS program scene and
updates the displayed scene-scoped audio sources after each scene change.

### Selected Mixer Remains Stable

1. Open Mixer and select Selected mode.
2. Choose a scene in the Mixer scene selector.
3. Change the OBS program scene from OBS and from Live.
4. Adjust search and grouping controls.

Expected result: the selected Mixer target does not change when the OBS program
scene changes, displayed audio stays scoped to the selected scene, and search or
grouping changes do not replace the selected scene.

### Pinned Mixer Remains Stable

1. Open Mixer and select Pinned mode.
2. Pin a scene as the Mixer target.
3. Change the OBS program scene from OBS and from Live.
4. Switch away from Mixer and back.

Expected result: the pinned Mixer target remains unchanged, displayed audio
stays scoped to the pinned scene, and navigation does not clear the pinned
selection.

### Focused Mixer Refresh Contract

Evidence gate:

Treat the focused Mixer runtime evidence gap as an environment-readiness gate
first, not as another checklist to rerun while prerequisites are absent. Do not
record a new focused Mixer run until all gate prerequisites below pass. If any
item fails, record only the missing prerequisite as a readiness-blocked entry in
`docs/manual-test-runs.md` and do not proceed through the interaction
checklist.

Prerequisites:

- OBS is running.
- OBS WebSocket is reachable from SceneDeck with the configured host, port, and
  authentication mode verified and recorded without secrets.
- OBS version and obs-websocket version are recorded from the same environment
  that will run the focused Mixer test.
- A temporary fixture exists in a throwaway OBS profile or clearly temporary
  `SceneDeck Test ...` scenes. The fixture has at least two scenes, at least
  one global audio input visible in the OBS Audio Mixer, and at least one
  scene-specific audio input present in only one fixture scene.
- A chosen interaction/control path is available and can switch Mixer modes,
  select Mixer scenes, click the Mixer Retry button, set Mixer search text, and
  trigger page renders for each exercised case. For the interactive desktop
  path, the tester can also inspect the visible Mixer cards directly. For the
  debug inspection path, the tester can run SceneDeck with
  `SCENEDECK_MIXER_INSPECT=1` and capture the structured Mixer inspection lines
  after the interaction/control path drives each case and causes the page to
  render.
- Record SceneDeck build or commit and any skipped cases in
  `docs/manual-test-runs.md`.

Fixture setup:

- Use a throwaway OBS profile when possible. If the normal profile must be
  used, create clearly temporary scenes and inputs only; destructive mutations
  to a user's normal OBS setup are not part of the default run.
- Create two test scenes named, for example, `SceneDeck Test A` and
  `SceneDeck Test B`.
- Add at least one global audio input visible in both scenes through the OBS
  Audio Mixer, named, for example, `SceneDeck Global Mic` or
  `SceneDeck Global Desktop`. This may be a safe disabled/test device if it
  still appears as a global mixer input.
- Add at least one scene-specific audio input to only one test scene, named,
  for example, `SceneDeck Scene A Audio`. Do not add that source to the other
  test scene. The focused run must be able to tell that `SceneDeck Test A` and
  `SceneDeck Test B` have different scene-scoped audio.
- Optional for fallback checks: add a second scene-specific source only to
  `SceneDeck Test B`, named, for example, `SceneDeck Scene B Audio`.
- Use only temporary scenes or the throwaway profile for failure/retry testing.
  If the failure case requires renaming or removing a scene, rename or remove
  only a `SceneDeck Test ...` fixture scene.
- Cleanup after the run by deleting the temporary `SceneDeck Test ...` scenes
  and scene-specific sources, or by switching away from and deleting the
  throwaway OBS profile. Confirm that the user's normal scenes, sources,
  profile, and collection were not changed by the default run.

Execution path:

Use one of these paths before recording pass/fail results. If neither path is
available, record only the readiness blocker instead of repeating the
interaction checklist.

- Interactive desktop path: run SceneDeck in a desktop session where the tester
  can operate GTK ComboRows, click the Mixer Retry button, and inspect visible
  Mixer cards directly while each mode, scene, Retry, search, and OBS echo case
  causes the page to render. This path can validate pointer interaction,
  visible card contents, Retry behavior, stale visible cards, visual layout
  quality, and perceived rebuild churn.
- Debug inspection path: run SceneDeck with `SCENEDECK_MIXER_INSPECT=1` and
  capture the structured Mixer inspection lines emitted while exercising the
  cases below. This path can prove rendered Mixer state, visible input names,
  mute state, volume labels, loading/error state, and Retry visible/enabled
  state. It can also show selected and pinned target/fallback state when the
  application renders those modes. Inspection lines are emitted from the same
  rendered UI branch that appends Mixer placeholders or visible cards, so the
  status must describe what the page showed rather than only the pre-render
  reducer state. Structured `volume_label` evidence is valid card-data
  evidence only because it is derived with the same rendered audio-card dB
  formatter used by the Mixer UI.

Debug inspection limits:

- The debug inspection path cannot prove actual pointer interaction success.
  Mode and scene changes must still be triggered by a real desktop interaction
  or another documented control path before their rendered inspection lines can
  be used as evidence.
- The debug inspection path cannot prove visual layout quality.
- The debug inspection path cannot prove perceived rebuild churn unless a
  tester also observes the interactive session while repeated OBS volume echoes
  occur.
- For any automated or alternate control path, record the exact tool or method
  in `docs/manual-test-runs.md`. Cases outside that method's control and
  inspection limits remain blocked, not passed.
- Scene-specific missing snapshots can trigger an automatic refresh during
  rendering. When that branch shows the loading/requested placeholder, the
  inspection line must be recorded as loading/requested, not as a stale
  `missing` result.
- Loaded empty states are distinct. A loaded scene with no audio sources should
  be recorded separately from a loaded scene whose audio sources were filtered
  out by search as `No Matching Audio Sources`.
- Treat structured volume labels as visible-card evidence only for builds where
  inspection output shares the rendered Mixer audio-card dB formatter. A local
  or duplicated inspection formatter is not acceptable evidence for visible dB
  labels.

1. Open Mixer and select Active mode with the mode ComboRow.
2. Change the current OBS program scene from OBS and from SceneDeck Live.
3. Record whether Active mode follows the current scene. With debug inspection,
   capture the rendered mode, visible render source/status, visible input names,
   mute states, and volume labels.
4. Switch to Selected mode with the mode ComboRow and no selected scene
   configured.
5. Record whether the summary copy identifies the current-scene fallback and
   whether the visible cards match that fallback scene. With debug inspection,
   capture the selected scene, refresh target/reason, render source/status, and
   visible input names.
6. Choose an explicit scene with the scene ComboRow.
7. Record whether the selected-scene summary and visible cards follow the
   explicit scene after additional OBS program-scene changes. With debug
   inspection, capture the selected scene, refresh target/reason, render
   source/status, and visible input names.
8. Switch to Pinned mode with the mode ComboRow.
9. Test pinned fallback order by using an explicit pinned scene, then a missing
   pinned scene with a selected scene available, then no pinned or selected
   scene with a current scene available.
10. Record the summary copy and visible card target for each pinned case. With
    debug inspection, capture the pinned scene, selected scene, refresh
    target/reason, render source/status, and visible input names.
11. Force a selected or pinned scene refresh failure with a non-destructive
    setup, such as selecting a temporary test scene and then removing or
    renaming only that temporary scene in OBS.
12. Use the Mixer Retry button after the failure.
13. Record whether Retry sends a new refresh attempt and whether the error,
    loading, and visible-card states recover or remain failed. With debug
    inspection, capture loading/error/missing status and whether Retry is
    visible/enabled before and after Retry is activated.
14. For loaded fixture scenes, exercise both empty-state branches when
    available: a scene with no audio sources, and a scene with audio sources
    hidden by the Mixer search filter. With debug inspection, capture the
    distinct rendered statuses for `No Audio Sources` and
    `No Matching Audio Sources`.
15. In OBS Audio Mixer, toggle mute for a visible Mixer source in Active,
    Selected, and Pinned modes where the source is present.
16. Record whether each OBS mute echo updates the visible Mixer card without a
    manual page change. With debug inspection, capture the matching input name
    and mute state before and after the OBS echo.
17. In OBS Audio Mixer, move volume for a visible Mixer source repeatedly in
    Active, Selected, and Pinned modes where the source is present.
18. Record whether each OBS volume echo updates the visible Mixer card without a
    manual page change. With debug inspection, capture the matching input name,
    volume value, and volume label before and after the OBS echo.
19. After mute and volume echoes, check for stale visible cards by comparing the
    SceneDeck mute state and dB readout with OBS.
20. During repeated volume echoes, record perceived rebuild churn: visible
    flicker, scroll position jumps, focus loss, control resets, or no noticeable
    churn.

Expected result: cases are marked passed only when exercised. A complete pass
through the interactive desktop path shows ComboRow mode and scene changes
selecting the expected Mixer target, Retry recovering or retrying after a
failed selected or pinned refresh, OBS mute and volume echoes updating visible
Mixer cards, no stale visible cards after echoes, acceptable visual layout, and
no noticeable rebuild churn under repeated volume echoes. A complete pass
through the debug inspection path shows structured lines matching the rendered
Mixer state, visible input names, mute states, volume values and labels that
share the rendered audio-card dB formatter,
loading/requested, error, missing/no-target, loaded-card, loaded-empty, and
filtered-empty state, and Retry visible/enabled state for the exercised cases.
Structured inspection can support rendered state and card-data claims only; it
still cannot prove pointer interaction success, visual layout quality, or
perceived rebuild churn without interactive observation. If any prerequisite or
interaction path is unavailable, record the case as blocked or skipped and make
no pass/fail claim for that behavior. Until the relevant cases are actually
executed, preserve explicit non-claims for ComboRow timing, Retry behavior,
mute/volume echoes, stale cards, visual layout, and rebuild churn.

### Volume and Mute Sync: SceneDeck to OBS

1. In Live or Mixer, change an audio source volume with the slider.
2. Use the +/- dB controls and reset-to-0 dB control.
3. Toggle mute from SceneDeck.
4. Observe the same source in OBS Audio Mixer.

Expected result: OBS reflects SceneDeck volume and mute changes, the SceneDeck
dB readout remains consistent with OBS, a locked Mixer card sends no volume
change from its slider or its +/- dB and reset controls, mute still works on a
locked card, and compact Live cards ignore the lock.

### Volume and Mute Sync: OBS to SceneDeck

1. In OBS Audio Mixer, change the same source volume.
2. Toggle mute in OBS.
3. Change scenes so the source appears or disappears from the active scene.
4. Return to the relevant Live or Mixer view.

Expected result: SceneDeck reflects OBS volume and mute events, source visibility
matches the active or selected Mixer scope, and no stale mute or volume state is
shown after scene changes.


## Show workflow acceptance checks

Run these on disposable setups; record actual results and unavailable prerequisites
in `manual-test-runs.md`. Automated fixture results do not certify a real
OBS/desktop combination.

| Area | Exercise | Expected result |
| --- | --- | --- |
| Connections/workspaces | Two saved endpoints and collections with identical scene names; switch, rename a UUID-backed scene, restart | Credentials and curation remain separate; rename preserves identity; legacy files remain intact |
| Decks and bindings | Edit tags/favorites; filter, save/select decks, reorder cards; bind a named scene/action | Filtering does not retarget explicit or positional bindings; only Inventory ordering changes positional slots |
| Palette/quick actions | Ctrl+K, pin/reorder/remove actions, rename/reuse a source name, make observations stale | Current capabilities and UUID identity govern admission; refresh never replays a rejected action |
| Desktop shortcuts | A supporting desktop and an unsupported desktop; accept/cancel permission, choose only a subset, change keys externally, revoke, hold key, edit text/modal, switch collection/disconnect/close | Actual assigned keys shown; no duplicate local firing, stale-session action or automatic re-registration; Stop restores local bindings |
| Preflight | Missing scene, wrong collection, muted/silent chosen microphone, unavailable meter/disk read, manual checklist | Passed/failed/unknown remain distinct; explicit check never starts an output; stale signal is not healthy |
| Health | Sustained recent drop/render/encode incidents, recovery, low disk, unexpected output stop, selected-input silence/clipping | Cross-page alerts use intervals/persistence/cooldowns; old cumulative drops do not imply an active incident |
| Media/bookmarks | Pause/resume, seek known/unknown duration media, bookmark during a pause and after reconnect | Progress and remaining time follow observations; local session/recording elapsed timing is distinguished from encoded-file position |
| Audio presets | Capture selected inputs, rename/reuse UUID/name, missing/changed preview, positive gain, 64 inputs, one failed write, stop/reconnect during Apply | Shared-input effects disclosed; gain confirmed before unmute; per-input ack/readback/partial results retained after editor closes; unsent changes never replay |
| Reports/history | Opt in/out; long session, scene/output events, incidents, bookmarks; export CSV/JSON with and without the include-address/include-paths options; retry failed disk writes; retention and final-window Close/Quit | Bounded history, no credentials, endpoint/connection name/host paths redacted unless included, original scopes retained, requests separate from acknowledgements/readback; unsaved evidence is handled explicitly |
| Presentation | Ukrainian/German, large text, 360×600 dialogs, keyboard-only operation, supported desktop theme variants | Wrapped literal names, reachable controls, visible status and no minimum-size overflow |

The portal backend and packaging permissions vary by desktop; record the actual
portal/backend version when testing. Tests must never require or invoke an active
production broadcast. A file path reported by OBS belongs to the OBS host.
