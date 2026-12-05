//! Control actions sent to the live OBS session.

use crate::domain::audio::settings::AudioMonitoring;
use crate::domain::outputs::command::OutputCommand;
use crate::domain::program::command::ProgramCommand;
use crate::domain::workspace::command::{MediaAction, SourceCommand};
use crate::infra::error::{AppError, ObsRequestError};

use crate::obs::mapper;

use super::super::error::{control_request, from_gate, protocol, refused};

impl super::ObsClient {
    /// Directional actions never toggle against potentially stale UI state.
    #[cfg(test)]
    pub async fn execute_control(
        &self,
        action: &crate::domain::control::ControlAction,
    ) -> Result<(), AppError> {
        self.execute_control_if(action, &|| true).await
    }

    pub(crate) async fn execute_control_if(
        &self,
        action: &crate::domain::control::ControlAction,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        self.execute_control_with_identity_if(action, None, valid)
            .await
    }

    pub(crate) async fn execute_control_with_identity_if(
        &self,
        action: &crate::domain::control::ControlAction,
        target_uuid: Option<&str>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        use crate::domain::{audio::command::AudioCommand, control::ControlAction as A};
        use obws::requests::{inputs::InputId, scenes::SceneId, sources::SourceId};
        let identity = target_uuid
            .map(|value| value.parse().map(InputId::Uuid))
            .transpose()
            .map_err(|error| protocol("identity", error))?;
        let uuid = identity.and_then(|id| id.as_uuid());
        match action {
            A::Program(ProgramCommand::ActivateScene {
                scene,
                studio_enabled,
            }) => {
                return self
                    .activate_scene_if(
                        uuid.map(SceneId::Uuid).unwrap_or(SceneId::Name(scene)),
                        *studio_enabled,
                        valid,
                    )
                    .await;
            }
            A::Source(SourceCommand::SetItemEnabled {
                owner,
                item_id,
                enabled,
            }) => {
                self.mutation(
                    valid,
                    self.inner
                        .scene_items()
                        .set_enabled(obws::requests::scene_items::SetEnabled {
                            scene: SceneId::Name(owner),
                            item_id: item_id.get(),
                            enabled: *enabled,
                        }),
                )
                .await
            }
            A::Program(ProgramCommand::SetStudioMode(enabled)) => {
                self.mutation(valid, self.inner.ui().set_studio_mode_enabled(*enabled))
                    .await
            }
            A::Program(ProgramCommand::SetProgram(name)) => {
                self.mutation(
                    valid,
                    self.inner
                        .scenes()
                        .set_current_program_scene(SceneId::Name(name)),
                )
                .await
            }
            A::Program(ProgramCommand::Take) => {
                self.mutation(valid, self.inner.transitions().trigger())
                    .await
            }
            A::Program(ProgramCommand::SetTransition(name)) => {
                self.mutation(valid, self.inner.transitions().set_current(name))
                    .await
            }
            A::Program(ProgramCommand::SetTransitionDuration(duration)) => {
                self.mutation(
                    valid,
                    self.inner
                        .transitions()
                        .set_current_duration(time::Duration::milliseconds(i64::from(*duration))),
                )
                .await
            }
            A::Output(OutputCommand::SetRecordingPaused(paused)) => {
                if *paused {
                    self.mutation(valid, self.inner.recording().pause()).await
                } else {
                    self.mutation(valid, self.inner.recording().resume()).await
                }
            }
            A::Output(OutputCommand::SplitRecording) => {
                self.mutation(valid, self.inner.recording().split_file())
                    .await
            }
            A::Output(OutputCommand::RecordChapter(name)) => {
                self.mutation(
                    valid,
                    self.inner.recording().create_chapter(Some(name.as_str())),
                )
                .await
            }
            A::Output(OutputCommand::SetReplayActive(active)) => {
                if *active {
                    self.mutation(valid, self.inner.replay_buffer().start())
                        .await
                } else {
                    self.mutation(valid, self.inner.replay_buffer().stop())
                        .await
                }
            }
            A::Output(OutputCommand::SaveReplay) => {
                self.mutation(valid, self.inner.replay_buffer().save())
                    .await
            }
            A::Output(OutputCommand::SetVirtualCamera(active)) => {
                if *active {
                    self.mutation(valid, self.inner.virtual_cam().start()).await
                } else {
                    self.mutation(valid, self.inner.virtual_cam().stop()).await
                }
            }
            A::Source(SourceCommand::Media { input, action }) => {
                self.mutation(
                    valid,
                    self.inner.media_inputs().trigger_action(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        match action {
                            MediaAction::Play => obws::common::MediaAction::Play,
                            MediaAction::Pause => obws::common::MediaAction::Pause,
                            MediaAction::Stop => obws::common::MediaAction::Stop,
                            MediaAction::Restart => obws::common::MediaAction::Restart,
                            MediaAction::Next => obws::common::MediaAction::Next,
                            MediaAction::Previous => obws::common::MediaAction::Previous,
                        },
                    ),
                )
                .await
            }
            A::Source(SourceCommand::SeekMedia { input, position_ms }) => {
                let status = self
                    .request(
                        self.inner
                            .media_inputs()
                            .status(uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input))),
                    )
                    .await
                    .map_err(|error| from_gate("GetMediaInputStatus", error))?;
                let cursor = mapper::map_media_cursor(*position_ms, status.duration)?;
                self.mutation(
                    valid,
                    self.inner.media_inputs().set_cursor(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        time::Duration::milliseconds(cursor.position_ms()),
                    ),
                )
                .await
            }
            A::Source(SourceCommand::SetFilterEnabled {
                input,
                filter,
                enabled,
            }) => {
                self.mutation(
                    valid,
                    self.inner
                        .filters()
                        .set_enabled(obws::requests::filters::SetEnabled {
                            source: uuid.map(SourceId::Uuid).unwrap_or(SourceId::Name(input)),
                            filter,
                            enabled: *enabled,
                        }),
                )
                .await
            }
            A::Source(SourceCommand::SetText { input, text }) => {
                let settings = self
                    .request(self.inner.inputs().settings::<serde_json::Value>(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                    ))
                    .await
                    .map_err(|error| from_gate("GetInputSettings", error))?;
                if !mapper::is_text_kind(&settings.kind) {
                    return Err(refused(ObsRequestError::TEXT_BUILTIN));
                }
                let defaults = self
                    .request(
                        self.inner
                            .inputs()
                            .default_settings::<serde_json::Value>(&settings.kind),
                    )
                    .await
                    .map_err(|error| from_gate("GetInputDefaultSettings", error))?;
                if super::text_is_file_backed(&settings.settings, &defaults) {
                    return Err(refused(ObsRequestError::TEXT_FILE));
                }
                self.mutation(
                    valid,
                    self.inner
                        .inputs()
                        .set_settings(obws::requests::inputs::SetSettings {
                            input: uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                            settings: &serde_json::json!({"text":text}),
                            overlay: Some(true),
                        }),
                )
                .await
            }
            A::Audio(AudioCommand::Mute { input, muted }) => {
                self.mutation(
                    valid,
                    self.inner.inputs().set_muted(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        *muted,
                    ),
                )
                .await
            }
            A::Audio(AudioCommand::Volume { input, db }) => {
                let mul = f64::from(db.to_gain()) as f32;
                self.mutation(
                    valid,
                    self.inner.inputs().set_volume(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        obws::requests::inputs::Volume::Mul(mul),
                    ),
                )
                .await
            }
            A::Audio(AudioCommand::Monitoring { input, monitor }) => {
                self.mutation(
                    valid,
                    self.inner.inputs().set_audio_monitor_type(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        match monitor {
                            AudioMonitoring::Off => obws::common::MonitorType::None,
                            AudioMonitoring::MonitorOnly => obws::common::MonitorType::MonitorOnly,
                            AudioMonitoring::MonitorAndOutput => {
                                obws::common::MonitorType::MonitorAndOutput
                            }
                        },
                    ),
                )
                .await
            }
            A::Audio(AudioCommand::SyncOffset { input, offset }) => {
                self.mutation(
                    valid,
                    self.inner.inputs().set_audio_sync_offset(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        time::Duration::milliseconds(i64::from(*offset)),
                    ),
                )
                .await
            }
            A::Audio(AudioCommand::Balance { input, balance }) => {
                self.mutation(
                    valid,
                    self.inner.inputs().set_audio_balance(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        f32::from(*balance),
                    ),
                )
                .await
            }
            A::Audio(AudioCommand::Tracks { input, tracks }) => {
                self.mutation(
                    valid,
                    self.inner.inputs().set_audio_tracks(
                        uuid.map(InputId::Uuid).unwrap_or(InputId::Name(input)),
                        tracks.enabled().map(Some),
                    ),
                )
                .await
            }
        }
        .map_err(|error| from_gate(control_request(action), error))
    }
}
