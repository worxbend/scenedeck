//! Source commands: scene items, media, filters and text.

use obws::requests::inputs::InputId;

use crate::domain::control::ControlAction;
use crate::domain::kernel::identity::InputName;
use crate::domain::workspace::command::{MediaAction, SourceCommand};
use crate::infra::error::{AppError, ObsRequestError};

use super::super::client::identity::{input_id, source_id};
use super::super::client::ObsClient;
use super::super::error::{from_gate, refused};
use super::super::mapper;
use super::gate_failure;

impl ObsClient {
    pub(in crate::obs) async fn execute_source(
        &self,
        command: &SourceCommand,
        target: Option<InputId<'_>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let sent = match command {
            SourceCommand::SetItemEnabled {
                owner,
                item_id,
                enabled,
            } => {
                self.mutation(
                    valid,
                    self.inner
                        .scene_items()
                        .set_enabled(obws::requests::scene_items::SetEnabled {
                            scene: obws::requests::scenes::SceneId::Name(owner),
                            item_id: item_id.get(),
                            enabled: *enabled,
                        }),
                )
                .await
            }
            SourceCommand::Media { input, action } => {
                self.mutation(
                    valid,
                    self.inner
                        .media_inputs()
                        .trigger_action(input_id(target, input), media_action(*action)),
                )
                .await
            }
            SourceCommand::SeekMedia { input, position_ms } => {
                return self.seek_media(input, *position_ms, target, valid).await;
            }
            SourceCommand::SetFilterEnabled {
                input,
                filter,
                enabled,
            } => {
                self.mutation(
                    valid,
                    self.inner
                        .filters()
                        .set_enabled(obws::requests::filters::SetEnabled {
                            source: source_id(target, input),
                            filter,
                            enabled: *enabled,
                        }),
                )
                .await
            }
            SourceCommand::SetText { input, text } => {
                return self.set_text(input, text, target, valid).await;
            }
        };
        sent.map_err(|error| gate_failure(ControlAction::Source(command.clone()), error))
    }

    async fn seek_media(
        &self,
        input: &InputName,
        position_ms: i64,
        target: Option<InputId<'_>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let status = self
            .request(self.inner.media_inputs().status(input_id(target, input)))
            .await
            .map_err(|error| from_gate("GetMediaInputStatus", error))?;
        let cursor = mapper::map_media_cursor(position_ms, status.duration)?;
        self.mutation(
            valid,
            self.inner.media_inputs().set_cursor(
                input_id(target, input),
                time::Duration::milliseconds(cursor.position_ms()),
            ),
        )
        .await
        .map_err(|error| {
            gate_failure(
                ControlAction::Source(SourceCommand::SeekMedia {
                    input: input.clone(),
                    position_ms,
                }),
                error,
            )
        })
    }

    async fn set_text(
        &self,
        input: &InputName,
        text: &str,
        target: Option<InputId<'_>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let settings = self
            .request(
                self.inner
                    .inputs()
                    .settings::<serde_json::Value>(input_id(target, input)),
            )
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
        if crate::obs::client::text_is_file_backed(&settings.settings, &defaults) {
            return Err(refused(ObsRequestError::TEXT_FILE));
        }
        self.mutation(
            valid,
            self.inner
                .inputs()
                .set_settings(obws::requests::inputs::SetSettings {
                    input: input_id(target, input),
                    settings: &serde_json::json!({ "text": text }),
                    overlay: Some(true),
                }),
        )
        .await
        .map_err(|error| {
            gate_failure(
                ControlAction::Source(SourceCommand::SetText {
                    input: input.clone(),
                    text: text.to_owned(),
                }),
                error,
            )
        })
    }
}

/// OBS media action for a media command. The domain enum is closed.
fn media_action(action: MediaAction) -> obws::common::MediaAction {
    match action {
        MediaAction::Play => obws::common::MediaAction::Play,
        MediaAction::Pause => obws::common::MediaAction::Pause,
        MediaAction::Stop => obws::common::MediaAction::Stop,
        MediaAction::Restart => obws::common::MediaAction::Restart,
        MediaAction::Next => obws::common::MediaAction::Next,
        MediaAction::Previous => obws::common::MediaAction::Previous,
    }
}
