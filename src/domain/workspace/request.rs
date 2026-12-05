//! Operating-view reads the GTK state asks the controller for, and what the
//! controller observed in OBS to answer them.

use crate::domain::audio::input::AudioInput;
use crate::domain::kernel::identity::{InputName, ObsUuid, SceneName};
use crate::domain::kernel::scope::ProductionScope;
use crate::domain::outputs::output::OutputStatus;
use crate::domain::revision::{Generation, Revision};
use crate::domain::workspace::operator_input::{InputIdentity, InputObservation, InputRead};
use crate::domain::workspace::source::{
    ControlSnapshot, InventoryReadWarning, SourceDetail, SourceItem,
};
use std::time::Instant;

#[derive(Debug, Clone)]
pub(crate) struct WorkspaceRequest {
    pub(crate) operator_reads: Vec<InputRead>,
    /// Stable target for explicit actions; never fall back to its cached name.
    pub(crate) target_uuid: Option<ObsUuid>,
    pub(crate) epoch: Generation,
    pub(crate) sequence: Generation,
    pub(crate) scope: ProductionScope,
    pub(crate) scene: Option<SceneName>,
    pub(crate) input: Option<InputName>,
    pub(crate) include_sources: bool,
    pub(crate) screenshot: bool,
    pub(crate) result_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub(crate) struct WorkspaceObservation {
    /// Transport observation clock issued before this read starts.
    pub(crate) audio_revision: Revision,
    pub(crate) input_catalog: Result<Vec<InputIdentity>, String>,
    pub(crate) operator_inputs: Vec<InputObservation>,
    pub(crate) snapshot: ControlSnapshot,
    pub(crate) detail: Option<SourceDetail>,
    pub(crate) usage: Vec<SourceItem>,
    pub(crate) audio: Vec<AudioInput>,
    pub(crate) stream_status: Option<OutputStatus>,
    pub(crate) stream_observed_at: Instant,
    pub(crate) record_status: Option<OutputStatus>,
    pub(crate) record_observed_at: Instant,
    pub(crate) screenshot: Option<String>,
    pub(crate) warnings: Vec<InventoryReadWarning>,
    pub(crate) observed_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThumbnailRequest {
    pub(crate) epoch: Generation,
    pub(crate) generation: Generation,
    pub(crate) scope: ProductionScope,
    pub(crate) scene: SceneName,
}
