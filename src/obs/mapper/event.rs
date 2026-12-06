//! One OBS event as one controller-facing event.

use obws::events::{Event, OutputState};

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::kernel::identity::{ObsRef, ObsUuid};
use crate::domain::outputs::output::OutputStatus;
use crate::obs::event::ObsEvent;

use super::audio::map_input_levels;
use super::outputs::map_output_status;

/// Convert a raw OBS event into the controller-facing event model.
pub(in crate::obs) fn map_event(event: Event) -> ObsEvent {
    match event {
        Event::StreamStateChanged { active, state } => {
            ObsEvent::StreamStatusUpdated(map_output_status(active, state, None))
        }
        Event::RecordStateChanged {
            active,
            state,
            path,
        } => ObsEvent::RecordStatusUpdated(map_output_status(
            // OBS reports outputActive=false while paused. The recording still
            // exists and must keep Resume/Stop available.
            active || matches!(state, OutputState::Paused | OutputState::Resumed),
            state,
            path,
        )),
        Event::RecordFileChanged { path } => {
            ObsEvent::RecordStatusUpdated(OutputStatus::active_with_detail(path))
        }
        Event::CurrentProgramSceneChanged { id } => {
            ObsEvent::CurrentProgramSceneChanged(obs_ref(id.name, id.uuid))
        }
        Event::InputMuteStateChanged { id, muted } => ObsEvent::InputMuteChanged {
            input: obs_ref(id.name, id.uuid),
            muted,
        },
        Event::InputVolumeChanged { id, mul, db } => ObsEvent::InputVolumeChanged {
            input: obs_ref(id.name, id.uuid),
            volume_mul: LinearGain::new(mul),
            volume_db: Decibels::new(db),
        },
        Event::InputVolumeMeters { inputs } => ObsEvent::InputLevelsUpdated(
            inputs
                .iter()
                .map(|input| map_input_levels(input.name.as_str().into(), &input.levels))
                .collect(),
        ),
        Event::InputCreated { .. }
        | Event::InputRemoved { .. }
        | Event::InputNameChanged { .. } => ObsEvent::InputsChanged,
        Event::SceneItemCreated { .. }
        | Event::SceneItemRemoved { .. }
        | Event::SceneItemListReindexed { .. } => ObsEvent::SceneItemsChanged,
        Event::SceneItemEnableStateChanged { .. } => ObsEvent::SceneItemVisibilityChanged,
        Event::CurrentProfileChanged { name } => ObsEvent::CurrentProfileChanged(name),
        Event::ProfileListChanged { profiles } => ObsEvent::ProfileListChanged(profiles),
        Event::CurrentSceneCollectionChanged { name } => {
            ObsEvent::CurrentSceneCollectionChanged(name)
        }
        Event::SceneCollectionListChanged { collections } => {
            ObsEvent::SceneCollectionListChanged(collections)
        }
        Event::SceneListChanged { .. } => ObsEvent::SceneListChanged,
        Event::SceneNameChanged {
            uuid,
            old_name,
            new_name,
        } => ObsEvent::SceneRenamed {
            uuid: ObsUuid::parse(uuid.to_string()),
            old: old_name.into(),
            new: new_name.into(),
        },
        Event::ReplayBufferSaved { path } => {
            ObsEvent::ReplaySaved(path.to_string_lossy().into_owned())
        }
        Event::CurrentSceneCollectionChanging { .. } => ObsEvent::CollectionChanging,
        Event::StudioModeStateChanged { enabled } => ObsEvent::StudioModeChanged(enabled),
        Event::VirtualcamStateChanged { active, state } => {
            let status = map_output_status(active, state, None);
            ObsEvent::VirtualCameraChanged((!status.state.is_transitioning()).then_some(active))
        }
        // Program/Preview events already publish the resulting scene. Ended is
        // the transition cut point, not a mode or topology change.
        Event::SceneTransitionEnded { .. } => ObsEvent::Ignored,
        Event::ReplayBufferStateChanged { .. }
        | Event::CurrentPreviewSceneChanged { .. }
        | Event::CurrentSceneTransitionChanged { .. }
        | Event::CurrentSceneTransitionDurationChanged { .. }
        | Event::SourceFilterCreated { .. }
        | Event::SourceFilterRemoved { .. }
        | Event::SourceFilterEnableStateChanged { .. }
        | Event::SourceFilterNameChanged { .. }
        | Event::SourceFilterSettingsChanged { .. }
        | Event::SourceFilterListReindexed { .. }
        | Event::InputSettingsChanged { .. }
        | Event::InputAudioBalanceChanged { .. }
        | Event::InputAudioSyncOffsetChanged { .. }
        | Event::InputAudioTracksChanged { .. }
        | Event::InputAudioMonitorTypeChanged { .. }
        | Event::MediaInputPlaybackStarted { .. }
        | Event::MediaInputPlaybackEnded { .. }
        | Event::MediaInputActionTriggered { .. } => ObsEvent::ControlsChanged,
        _ => ObsEvent::Ignored,
    }
}

/// Name plus the uuid OBS sent. A nil uuid is no identity.
fn obs_ref(name: String, uuid: impl ToString) -> ObsRef<String> {
    ObsRef {
        name,
        uuid: ObsUuid::parse(uuid.to_string()),
    }
}
