//! Stream and recording status, and the calls that start or stop them.

use crate::domain::outputs::output::OutputStatus;
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::error::from_gate;

impl super::ObsClient {
    pub(crate) async fn get_stream_status(&self) -> Result<OutputStatus, AppError> {
        self.request(self.inner.streaming().status())
            .await
            .map(mapper::map_stream_status)
            .map_err(|error| from_gate("GetStreamStatus", error))
    }

    pub(crate) async fn set_streaming_if(
        &self,
        active: bool,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let streaming = self.inner.streaming();
        if active {
            self.mutation(valid, streaming.start()).await
        } else {
            self.mutation(valid, streaming.stop()).await
        }
        .map_err(|error| from_gate(if active { "StartStream" } else { "StopStream" }, error))
    }

    pub(crate) async fn get_record_status(&self) -> Result<OutputStatus, AppError> {
        self.request(self.inner.recording().status())
            .await
            .map(mapper::map_record_status)
            .map_err(|error| from_gate("GetRecordStatus", error))
    }

    pub(crate) async fn set_recording_if(
        &self,
        active: bool,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<Option<String>, AppError> {
        let recording = self.inner.recording();
        if active {
            self.mutation(valid, recording.start())
                .await
                .map(|()| None)
                .map_err(|error| from_gate("StartRecord", error))
        } else {
            self.mutation(valid, recording.stop())
                .await
                .map(Some)
                .map_err(|error| from_gate("StopRecord", error))
        }
    }
}
