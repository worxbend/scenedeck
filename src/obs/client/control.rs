//! Control actions sent to the live OBS session.

use crate::infra::error::AppError;

use super::identity::target_identity;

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
        use crate::domain::control::ControlAction as A;
        let target = target_identity(target_uuid)?;
        match action {
            A::Program(command) => self.execute_program(command, target, valid).await,
            A::Output(command) => self.execute_output(command, valid).await,
            A::Source(command) => self.execute_source(command, target, valid).await,
            A::Audio(command) => self.execute_audio(command, target, valid).await,
        }
    }
}
