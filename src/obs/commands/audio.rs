//! Audio commands for one input: mute, level and the advanced settings.

use obws::requests::inputs::InputId;

use crate::domain::audio::command::AudioCommand;
use crate::domain::audio::settings::AudioMonitoring;
use crate::domain::control::ControlAction;
use crate::infra::error::AppError;

use super::super::client::identity::input_id;
use super::super::client::ObsClient;
use super::gate_failure;

impl ObsClient {
    pub(in crate::obs) async fn execute_audio(
        &self,
        command: &AudioCommand,
        target: Option<InputId<'_>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let sent = match command {
            AudioCommand::Mute { input, muted } => {
                self.mutation(
                    valid,
                    self.inner
                        .inputs()
                        .set_muted(input_id(target, input), *muted),
                )
                .await
            }
            AudioCommand::Volume { input, db } => {
                let mul = f64::from(db.to_gain()) as f32;
                self.mutation(
                    valid,
                    self.inner.inputs().set_volume(
                        input_id(target, input),
                        obws::requests::inputs::Volume::Mul(mul),
                    ),
                )
                .await
            }
            AudioCommand::Monitoring { input, monitor } => {
                self.mutation(
                    valid,
                    self.inner
                        .inputs()
                        .set_audio_monitor_type(input_id(target, input), monitor_type(*monitor)),
                )
                .await
            }
            AudioCommand::SyncOffset { input, offset } => {
                self.mutation(
                    valid,
                    self.inner.inputs().set_audio_sync_offset(
                        input_id(target, input),
                        time::Duration::milliseconds(i64::from(*offset)),
                    ),
                )
                .await
            }
            AudioCommand::Balance { input, balance } => {
                self.mutation(
                    valid,
                    self.inner
                        .inputs()
                        .set_audio_balance(input_id(target, input), f32::from(*balance)),
                )
                .await
            }
            AudioCommand::Tracks { input, tracks } => {
                self.mutation(
                    valid,
                    self.inner
                        .inputs()
                        .set_audio_tracks(input_id(target, input), tracks.enabled().map(Some)),
                )
                .await
            }
        };
        sent.map_err(|error| gate_failure(ControlAction::Audio(command.clone()), error))
    }
}

/// OBS monitor type for a monitoring command. The domain enum is closed.
fn monitor_type(monitor: AudioMonitoring) -> obws::common::MonitorType {
    match monitor {
        AudioMonitoring::Off => obws::common::MonitorType::None,
        AudioMonitoring::MonitorOnly => obws::common::MonitorType::MonitorOnly,
        AudioMonitoring::MonitorAndOutput => obws::common::MonitorType::MonitorAndOutput,
    }
}
