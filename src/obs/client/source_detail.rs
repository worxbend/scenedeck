//! One input's settings, filters, media state and audio.

use obws::requests::{inputs::InputId, sources::SourceId};

use crate::domain::audio::settings::{AudioMonitoring, AudioSettings};
use crate::domain::kernel::identity::InputName;
use crate::domain::workspace::source::SourceDetail;
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::error::{
    advanced_audio, audio_mute, audio_volume, filters, input_settings, is_definite_non_audio,
    media, text_defaults,
};
use super::super::requests::GateError;

pub(super) fn monitor_setting(
    monitor: Option<AudioMonitoring>,
) -> Result<AudioMonitoring, GateError> {
    monitor.ok_or(GateError::UnknownMonitor)
}

impl super::ObsClient {
    pub(crate) async fn get_source_detail(
        &self,
        input: &InputName,
    ) -> Result<SourceDetail, AppError> {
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
                Ok(media) => detail.media = Some(mapper::map_media_status(media)),
                Err(error) => detail.warnings.push(media(&error)),
            }
        }
        match self
            .request(self.inner.inputs().muted(InputId::Name(input)))
            .await
        {
            Ok(muted) => detail.muted = Some(muted),
            Err(GateError::Upstream(ref error)) if is_definite_non_audio(error) => {}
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
                    monitor_setting(mapper::map_monitor_type(monitor))?,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_monitor_type_is_not_stored_as_off() {
        assert!(monitor_setting(None).is_err());
        assert_eq!(
            monitor_setting(Some(AudioMonitoring::Off)).ok(),
            Some(AudioMonitoring::Off)
        );
        assert_eq!(
            monitor_setting(Some(AudioMonitoring::MonitorOnly)).ok(),
            Some(AudioMonitoring::MonitorOnly)
        );
    }
}
