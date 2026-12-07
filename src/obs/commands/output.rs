//! Output commands: recording, replay buffer and the virtual camera.

use crate::domain::outputs::command::OutputCommand;
use crate::infra::error::AppError;

use super::super::client::ObsClient;
use super::super::error::from_gate;

impl ObsClient {
    pub(in crate::obs) async fn execute_output(
        &self,
        command: &OutputCommand,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let (request, sent) = match command {
            OutputCommand::SetRecordingPaused(true) => (
                "PauseRecord",
                self.mutation(valid, self.inner.recording().pause()).await,
            ),
            OutputCommand::SetRecordingPaused(false) => (
                "ResumeRecord",
                self.mutation(valid, self.inner.recording().resume()).await,
            ),
            OutputCommand::SplitRecording => (
                "SplitRecordFile",
                self.mutation(valid, self.inner.recording().split_file())
                    .await,
            ),
            OutputCommand::RecordChapter(name) => (
                "CreateRecordChapter",
                self.mutation(
                    valid,
                    self.inner.recording().create_chapter(Some(name.as_str())),
                )
                .await,
            ),
            OutputCommand::SetReplayActive(true) => (
                "StartReplayBuffer",
                self.mutation(valid, self.inner.replay_buffer().start())
                    .await,
            ),
            OutputCommand::SetReplayActive(false) => (
                "StopReplayBuffer",
                self.mutation(valid, self.inner.replay_buffer().stop())
                    .await,
            ),
            OutputCommand::SaveReplay => (
                "SaveReplayBuffer",
                self.mutation(valid, self.inner.replay_buffer().save())
                    .await,
            ),
            OutputCommand::SetVirtualCamera(true) => (
                "StartVirtualCam",
                self.mutation(valid, self.inner.virtual_cam().start()).await,
            ),
            OutputCommand::SetVirtualCamera(false) => (
                "StopVirtualCam",
                self.mutation(valid, self.inner.virtual_cam().stop()).await,
            ),
        };
        sent.map_err(|error| from_gate(request, error))
    }
}
