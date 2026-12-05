# ADR 0002: Observation fences and counter policies

- Status: accepted
- Date: 2026-11-28

## Context

Results reach `AppState` late and out of order. A read started before a
mutation can land after it, and a reply from a superseded request can land
after its replacement. `AppState` drops these with counters, and a review found
two problems.

1. It looked like three fences guard one output observation: the
   `Observations` revision, the `Instant` in `AppState::accept_output_observation`,
   and the `HealthMonitor`. Nothing said why there were several, or why they
   reset at different times.
2. The counters had four overflow policies: `wrapping_add`,
   `checked_add().expect(..)`, `checked_add()?` and `+= 1`. Cargo.toml sets no
   `overflow-checks`, so `+= 1` panics in debug builds and wraps in release.
   Wrapping is wrong for a counter compared with `<`: after the wrap, every
   stale value looks newer.

## Decision

### Two fences, both kept

**Revision fence (`controller::observations::Observations` and the topology
and active-audio revisions on `AppState`).** It orders events that the
controller publishes. Each one carries a wire revision taken from the session's
`ObsClient::next_observation` when the work started. An output status older
than the newest one applied is dropped. A transport echo outranks any read that
started before it. A graph or active-audio result applies only if it carries
the revision of the `GraphInvalidated` or `ActiveAudioLoading` event that
started it. `invalidate_collection_runtime`
resets this fence. Scene and input names belong to one collection, so its
echoes mean nothing in the next one.

**Instant fence (`AppState::accept_output_observation`, with
`stream_observed_at` and `record_observed_at`).** It orders output observations
from every source by request-start or ingress time: transport events, controller
readback, and workspace readback (`ui::event_reconciliation`). Workspace readback
has no wire revision, so only this fence covers it. Output identity belongs to
the connection, so a collection change keeps this fence. Only
`reset_obs_session` clears it.

The two reset at different times on purpose. After a collection change the
revision fence starts again from 0 and accepts any wire revision. An output
status issued before the change still has to pass the Instant fence, which
survived. The Instant fence keeps the guarantee; the revision reset only
forgets per-collection echoes.

**`HealthMonitor` is not a fence.** It runs only after
`accept_output_observation` has accepted the observation. It reads accepted
facts and decides nothing about ordering.

### Two counter kinds, one policy each

Both value objects live in `domain::revision`.

| Kind | Type | Compared with | Overflow policy | Why |
|---|---|---|---|---|
| Equality fence | `Generation` | `==` | wraps | A token only has to differ from the previous one. A stale token would have to survive 2^64 advances to match again. Wrapping never panics. |
| Ordering fence | `Revision` | `<`, `max` | saturates at `u64::MAX` | An ordering fence must never move backwards; wrapping would make every stale value look newer. Saturating keeps it monotonic and never panics on the GTK thread. |

Equality fences: the workspace epoch, sequence and render revision, operator
inspection tokens, mixer audio request ids and scope epochs, the show-registry
generation and revision, the audio preset serial, the session report
revision and run number, the audio meter snapshot sequence, and the output
alert event id.

Ordering fences: the topology and active-audio revisions on `AppState`, and
every revision held by `Observations` (stream and record status, Program echo,
input echoes, and the discarded-echo watermark).

Requests and events carry the fence types themselves. The operating read
(`WorkspaceRequest`, its `WorkspaceObservation` audio revision and the
workspace events) and the thumbnail request carry `Generation` and `Revision`,
so an epoch cannot be compared with a sequence or a revision without a type
error. A fence becomes a plain `u64` only where a number has to leave the
type: `Revision::new` admits the wire revision from
`ObsClient::next_observation`, `Generation::get` issues a token that a UI
binding or a report keeps, and `Generation::is_current` checks that token
later. The mixer and preset request envelopes still carry `u64` until they
are reworked.

## Consequences

- An exhausted ordering fence keeps rejecting everything older than
  `u64::MAX`. It no longer panics with "active audio revision exhausted".
- Mixer request ids, mixer scope epochs and the preset serial wrap instead of
  panicking or refusing at `u64::MAX`. Equality is all that reads them.
- No counter in these slices can be bumped with `+= 1` any more. The type
  allows only its own `advance`.
- Persistence write counters still use raw `u64`: the report-history and
  bookmark write revisions in `controller::state::{report_history, bookmarks}`.
  Their GTK-side persistence code compares them with `<=` and `max`, so they
  are ordering fences. They move to `Revision` when local persistence gets
  its own `AppState` slice. Counters owned by `src/ui` and the controller's
  session counters are also out of scope here.
- Persisted identifiers are not fences. The bookmark id and session number
  allocators in `controller::state::bookmarks` refuse to allocate at
  `u64::MAX`, so an id already on disk is never handed out again.

## Revisit when

- A request or event type gets a typed envelope. Carry `Generation` or
  `Revision` in it instead of `u64`.
- A new fence is added. Classify it as equality or ordering and use the
  matching type. Add a third type only for a third comparison.
