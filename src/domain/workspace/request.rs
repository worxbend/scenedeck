//! Operating-view reads the GTK state asks the controller for, and what the
//! controller observed in OBS to answer them.

use crate::domain::audio::input::AudioInput;
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::kernel::scope::ScopeBinding;
use crate::domain::outputs::output::OutputStatus;
use crate::domain::workspace::operator_input::{InputIdentity, InputObservation, InputRead};
use crate::domain::workspace::source::{
    ControlSnapshot, InventoryReadWarning, SourceDetail, SourceItem,
};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct WorkspaceRequest {
    pub operator_reads: Vec<InputRead>,
    /// Stable target for explicit actions; never fall back to its cached name.
    pub target_uuid: Option<String>,
    pub epoch: u64,
    pub sequence: u64,
    pub scope: ScopeBinding,
    pub scene: Option<SceneName>,
    pub input: Option<InputName>,
    pub include_sources: bool,
    pub screenshot: bool,
    pub result_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceObservation {
    /// Transport observation clock issued before this read starts.
    pub audio_revision: u64,
    pub input_catalog: Result<Vec<InputIdentity>, String>,
    pub operator_inputs: Vec<InputObservation>,
    pub snapshot: ControlSnapshot,
    pub detail: Option<SourceDetail>,
    pub usage: Vec<SourceItem>,
    pub audio: Vec<AudioInput>,
    pub stream_status: Option<OutputStatus>,
    pub stream_observed_at: Instant,
    pub record_status: Option<OutputStatus>,
    pub record_observed_at: Instant,
    pub screenshot: Option<String>,
    pub warnings: Vec<InventoryReadWarning>,
    pub observed_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThumbnailRequest {
    pub(crate) epoch: u64,
    pub(crate) generation: u64,
    pub(crate) scope: ScopeBinding,
    pub(crate) scene: SceneName,
}
