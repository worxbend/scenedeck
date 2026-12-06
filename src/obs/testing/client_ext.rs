//! Test-only calls on an [`ObsClient`](crate::obs::client::ObsClient).
//!
//! Production code does not see these. A test imports the trait.

use crate::domain::audio::input::AudioInput;
use crate::domain::control::ControlAction;
use crate::domain::program::command::ProgramCommand;
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;

pub(crate) trait ObsClientTestExt {
    async fn get_all_audio_inputs(&self) -> Result<Vec<AudioInput>, AppError>;

    async fn execute_control(&self, action: &ControlAction) -> Result<(), AppError>;

    async fn set_current_program_scene(&self, name: &str) -> Result<(), AppError>;
}

impl ObsClientTestExt for ObsClient {
    async fn get_all_audio_inputs(&self) -> Result<Vec<AudioInput>, AppError> {
        let inventory = self.get_input_catalog().await?;
        self.get_audio_for_catalog(&inventory).await
    }

    async fn execute_control(&self, action: &ControlAction) -> Result<(), AppError> {
        self.execute_control_if(action, &|| true).await
    }

    async fn set_current_program_scene(&self, name: &str) -> Result<(), AppError> {
        self.execute_control(&ProgramCommand::SetProgram(name.into()).into())
            .await
    }
}
