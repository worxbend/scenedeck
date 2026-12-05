//! Program commands: scene activation, Studio Mode and transitions.

use obws::requests::inputs::InputId;
use obws::requests::scenes::SceneId;

use crate::domain::control::ControlAction;
use crate::domain::program::command::ProgramCommand;
use crate::infra::error::AppError;

use super::super::client::identity::scene_id;
use super::super::client::ObsClient;
use super::gate_failure;

impl ObsClient {
    pub(in crate::obs) async fn execute_program(
        &self,
        command: &ProgramCommand,
        target: Option<InputId<'_>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let sent = match command {
            ProgramCommand::ActivateScene {
                scene,
                studio_enabled,
            } => {
                return self
                    .activate_scene_if(scene_id(target, scene), *studio_enabled, valid)
                    .await;
            }
            ProgramCommand::SetStudioMode(enabled) => {
                self.mutation(valid, self.inner.ui().set_studio_mode_enabled(*enabled))
                    .await
            }
            ProgramCommand::SetProgram(name) => {
                self.mutation(
                    valid,
                    self.inner
                        .scenes()
                        .set_current_program_scene(SceneId::Name(name)),
                )
                .await
            }
            ProgramCommand::Take => {
                self.mutation(valid, self.inner.transitions().trigger())
                    .await
            }
            ProgramCommand::SetTransition(name) => {
                self.mutation(valid, self.inner.transitions().set_current(name))
                    .await
            }
            ProgramCommand::SetTransitionDuration(duration) => {
                self.mutation(
                    valid,
                    self.inner
                        .transitions()
                        .set_current_duration(time::Duration::milliseconds(i64::from(*duration))),
                )
                .await
            }
        };
        sent.map_err(|error| gate_failure(ControlAction::Program(command.clone()), error))
    }
}
