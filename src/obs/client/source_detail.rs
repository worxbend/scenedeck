//! One input's settings, filters, media state and audio.

use crate::domain::audio::settings::{AudioMonitoring, AudioSettings};
use crate::domain::kernel::identity::InputName;
use crate::domain::workspace::source::{MediaStatus, SourceDetail};
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::audio::is_non_audio;
use super::super::error::{
    advanced_audio, audio_mute, audio_volume, filters, input_settings, media, text_defaults,
};
use super::super::requests::GateError;

impl super::ObsClient {
    pub async fn get_source_detail(&self, input: &InputName) -> Result<SourceDetail, AppError> {
        use obws::requests::{inputs::InputId, sources::SourceId};
        let settings = self
            .request(
                self.inner
                    .inputs()
                    .settings::<serde_json::Value>(InputId::Name(input)),
            )
            .await;
        let mut detail = SourceDetail {
            input: input.clone(),
            ..Default::default()
        };
        match settings {
            Ok(settings) => {
                detail.kind = settings.kind;
                if mapper::is_text_kind(&detail.kind) {
                    match self
                        .request(
                            self.inner
                                .inputs()
                                .default_settings::<serde_json::Value>(&detail.kind),
                        )
                        .await
                    {
                        Ok(defaults) => {
                            detail.text = settings
                                .settings
                                .get("text")
                                .or_else(|| defaults.get("text"))
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned);
                            detail.text_from_file =
                                super::text_is_file_backed(&settings.settings, &defaults);
                        }
                        Err(error) => detail.warnings.push(text_defaults(&error)),
                    }
                }
            }
            Err(error) => detail.warnings.push(input_settings(&error)),
        }
        match self
            .request(self.inner.filters().list(SourceId::Name(input)))
            .await
        {
            Ok(filters) => {
                detail.filters = filters.into_iter().map(mapper::map_source_filter).collect()
            }
            Err(error) => detail.warnings.push(filters(&error)),
        }
        if mapper::is_media_kind(&detail.kind) {
            match self
                .request(self.inner.media_inputs().status(InputId::Name(input)))
                .await
            {
                Ok(media) => {
                    detail.media = Some(MediaStatus {
                        state: mapper::map_media_state(media.state),
                        duration_ms: media.duration.map(|d| d.whole_milliseconds() as i64),
                        cursor_ms: media.cursor.map(|d| d.whole_milliseconds() as i64),
                    })
                }
                Err(error) => detail.warnings.push(media(&error)),
            }
        }
        match self
            .request(self.inner.inputs().muted(InputId::Name(input)))
            .await
        {
            Ok(muted) => detail.muted = Some(muted),
            Err(error) if is_non_audio(&error) => {}
            Err(error) => detail.warnings.push(audio_mute(&error)),
        }
        if detail.muted.is_some() {
            match self
                .request(self.inner.inputs().volume(InputId::Name(input)))
                .await
            {
                Ok(volume) => detail.volume_db = Some(f64::from(volume.db)),
                Err(error) => detail.warnings.push(audio_volume(&error)),
            }
        }
        if detail.muted.is_some() {
            let audio = async {
                let inputs = self.inner.inputs();
                let (balance, offset, monitor, tracks) = tokio::join!(
                    self.request(inputs.audio_balance(InputId::Name(input))),
                    self.request(inputs.audio_sync_offset(InputId::Name(input))),
                    self.request(inputs.audio_monitor_type(InputId::Name(input))),
                    self.request(inputs.audio_tracks(InputId::Name(input)))
                );
                let (balance, offset, monitor, tracks) = (balance?, offset?, monitor?, tracks?);
                Ok::<_, GateError>(AudioSettings::observed(
                    balance,
                    offset.whole_milliseconds() as i64,
                    match monitor {
                        obws::common::MonitorType::MonitorOnly => AudioMonitoring::MonitorOnly,
                        obws::common::MonitorType::MonitorAndOutput => {
                            AudioMonitoring::MonitorAndOutput
                        }
                        _ => AudioMonitoring::Off,
                    },
                    tracks,
                ))
            }
            .await;
            match audio {
                Ok(audio) => detail.audio = Some(audio),
                Err(error) => detail.warnings.push(advanced_audio(&error)),
            }
        }
        Ok(detail)
    }
}
