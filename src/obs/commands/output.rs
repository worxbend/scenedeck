//! Output commands: recording, replay buffer and the virtual camera.

use crate::domain::control::ControlAction;
use crate::domain::outputs::command::OutputCommand;
use crate::infra::error::AppError;

use super::super::client::ObsClient;
use super::gate_failure;

impl ObsClient {
    pub(in crate::obs) async fn execute_output(
        &self,
        command: &OutputCommand,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let sent = match command {
            OutputCommand::SetRecordingPaused(paused) => {
                if *paused {
                    self.mutation(valid, self.inner.recording().pause()).await
                } else {
                    self.mutation(valid, self.inner.recording().resume()).await
                }
            }
            OutputCommand::SplitRecording => {
                self.mutation(valid, self.inner.recording().split_file())
                    .await
            }
            OutputCommand::RecordChapter(name) => {
                self.mutation(
                    valid,
                    self.inner.recording().create_chapter(Some(name.as_str())),
                )
                .await
            }
            OutputCommand::SetReplayActive(active) => {
                if *active {
                    self.mutation(valid, self.inner.replay_buffer().start())
                        .await
                } else {
                    self.mutation(valid, self.inner.replay_buffer().stop())
                        .await
                }
            }
            OutputCommand::SaveReplay => {
                self.mutation(valid, self.inner.replay_buffer().save())
                    .await
            }
            OutputCommand::SetVirtualCamera(active) => {
                if *active {
                    self.mutation(valid, self.inner.virtual_cam().start()).await
                } else {
                    self.mutation(valid, self.inner.virtual_cam().stop()).await
                }
            }
        };
        sent.map_err(|error| gate_failure(ControlAction::Output(command.clone()), error))
    }
}
