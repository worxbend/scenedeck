//! What the operator expects to be ready before going live.

use std::num::NonZeroU64;

use crate::domain::{
    connection::{
        endpoint::{EndpointError, ObsEndpoint},
        id::ConnectionId,
    },
    diagnostics::observation::LOW_DISK_FLOOR_MIB,
    kernel::identity::{InputRef, SceneRef},
};
use serde::de::Error as DeserializeError;
use serde::{Deserialize, Serialize};

/// Whether the plan checks a microphone, and which input it remembers.
///
/// The check and the chosen input are one value. A check that is off still
/// remembers the last input, so the editor can show it again. A check that
/// is on with no input stays unknown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MicrophoneExpectation {
    /// The operator turned the microphone check off.
    Skip(Option<InputRef>),
    /// The check is on, and no input is chosen.
    Unset,
    /// The check is on for this input.
    Check(InputRef),
}

impl MicrophoneExpectation {
    /// Whether the operator asked for the microphone check.
    pub(crate) const fn is_required(&self) -> bool {
        !matches!(self, Self::Skip(_))
    }

    /// The input the editor should show, when one was chosen.
    pub(crate) const fn target(&self) -> Option<&InputRef> {
        match self {
            Self::Skip(remembered) => remembered.as_ref(),
            Self::Unset => None,
            Self::Check(target) => Some(target),
        }
    }

    fn from_stored(check: bool, microphone: Option<InputRef>) -> Self {
        if !check {
            Self::Skip(microphone)
        } else if let Some(target) = microphone {
            Self::Check(target)
        } else {
            Self::Unset
        }
    }

    fn to_stored(&self) -> (bool, Option<&InputRef>) {
        match self {
            Self::Skip(remembered) => (false, remembered.as_ref()),
            Self::Unset => (true, None),
            Self::Check(target) => (true, Some(target)),
        }
    }
}

/// The recording-space requirement. Zero is stored, and it is not a minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiskMinimum {
    /// The plan does not check free space.
    Skip,
    /// A stored zero. The check stays unknown.
    Invalid,
    /// Free space must be at least this many MiB.
    AtLeast(NonZeroU64),
}

impl DiskMinimum {
    pub(crate) const fn from_stored(value: Option<u64>) -> Self {
        match value {
            None => Self::Skip,
            Some(0) => Self::Invalid,
            Some(mib) => match NonZeroU64::new(mib) {
                Some(mib) => Self::AtLeast(mib),
                None => Self::Invalid,
            },
        }
    }

    /// The number written as `minimum_disk_mib`. `None` skips the check.
    pub(crate) const fn stored_mib(self) -> Option<u64> {
        match self {
            Self::Skip => None,
            Self::Invalid => Some(0),
            Self::AtLeast(mib) => Some(mib.get()),
        }
    }
}

const fn default_disk() -> DiskMinimum {
    match NonZeroU64::new(LOW_DISK_FLOOR_MIB) {
        Some(mib) => DiskMinimum::AtLeast(mib),
        None => DiskMinimum::Skip,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PreflightPlanWire", into = "PreflightPlanWire")]
pub(crate) struct PreflightPlan {
    pub(crate) expected_collection: String,
    pub(crate) required_scenes: Vec<SceneRef>,
    pub(crate) microphone: MicrophoneExpectation,
    pub(crate) disk: DiskMinimum,
    pub(crate) manual_items: Vec<String>,
    pub(crate) review_before_output: bool,
}

impl Default for PreflightPlan {
    fn default() -> Self {
        Self {
            expected_collection: String::new(),
            required_scenes: Vec::new(),
            microphone: MicrophoneExpectation::Unset,
            disk: default_disk(),
            manual_items: Vec::new(),
            review_before_output: false,
        }
    }
}

impl PreflightPlan {
    /// The scene collection the plan expects; `None` when it names none.
    pub(crate) fn collection_expectation(&self) -> Option<&str> {
        Some(self.expected_collection.as_str()).filter(|name| !name.is_empty())
    }

    /// The number written as `minimum_disk_mib`.
    pub(crate) const fn minimum_disk_mib(&self) -> Option<u64> {
        self.disk.stored_mib()
    }
}

/// Text the editor has not accepted yet. A saved plan can be older than the caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreflightPlanDraft {
    pub(crate) expected_collection: String,
    pub(crate) required_scenes: Vec<SceneRef>,
    pub(crate) microphone: MicrophoneExpectation,
    pub(crate) disk: DiskMinimum,
    pub(crate) manual_items: Vec<String>,
    pub(crate) review_before_output: bool,
}

/// Why the editor refuses a draft. Loading a saved plan does not ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DraftError {
    CollectionTooLong,
    TooManyManualItems,
    ManualItemTooLong,
}

impl PreflightPlanDraft {
    /// Longest expected collection name the editor accepts, in characters.
    pub(crate) const COLLECTION_MAX_CHARS: usize = 256;
    /// Most manual checklist items the editor accepts.
    pub(crate) const MANUAL_ITEM_LIMIT: usize = 50;
    /// Longest manual checklist item the editor accepts, in characters.
    pub(crate) const MANUAL_ITEM_MAX_CHARS: usize = 200;

    /// Accept the draft when its text stays within the editor's caps.
    ///
    /// The caps keep a saved plan far below the config file's size limit, so
    /// one oversized paste cannot make every later config save fail. A plan
    /// saved before the caps existed still loads: this runs only on a draft.
    pub(crate) fn validate(&self) -> Result<PreflightPlan, DraftError> {
        let fits = |text: &str, max_chars| text.chars().count() <= max_chars;
        if !fits(&self.expected_collection, Self::COLLECTION_MAX_CHARS) {
            return Err(DraftError::CollectionTooLong);
        }
        if self.manual_items.len() > Self::MANUAL_ITEM_LIMIT {
            return Err(DraftError::TooManyManualItems);
        }
        if !self
            .manual_items
            .iter()
            .all(|item| fits(item, Self::MANUAL_ITEM_MAX_CHARS))
        {
            return Err(DraftError::ManualItemTooLong);
        }
        Ok(PreflightPlan {
            expected_collection: self.expected_collection.clone(),
            required_scenes: self.required_scenes.clone(),
            microphone: self.microphone.clone(),
            disk: self.disk,
            manual_items: self.manual_items.clone(),
            review_before_output: self.review_before_output,
        })
    }
}

/// The stored plan. Omitted fields use each field's default, not
/// [`PreflightPlan::default`]: a missing microphone check is off, and a
/// missing disk minimum skips the check.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct PreflightPlanWire {
    expected_collection: String,
    required_scenes: Vec<SceneRef>,
    check_microphone: bool,
    microphone: Option<InputRef>,
    minimum_disk_mib: Option<u64>,
    manual_items: Vec<String>,
    review_before_output: bool,
}

impl From<PreflightPlanWire> for PreflightPlan {
    fn from(wire: PreflightPlanWire) -> Self {
        Self {
            expected_collection: wire.expected_collection,
            required_scenes: wire.required_scenes,
            microphone: MicrophoneExpectation::from_stored(wire.check_microphone, wire.microphone),
            disk: DiskMinimum::from_stored(wire.minimum_disk_mib),
            manual_items: wire.manual_items,
            review_before_output: wire.review_before_output,
        }
    }
}

impl From<PreflightPlan> for PreflightPlanWire {
    fn from(plan: PreflightPlan) -> Self {
        let (check_microphone, microphone) = plan.microphone.to_stored();
        Self {
            expected_collection: plan.expected_collection,
            required_scenes: plan.required_scenes,
            check_microphone,
            microphone: microphone.cloned(),
            minimum_disk_mib: plan.disk.stored_mib(),
            manual_items: plan.manual_items,
            review_before_output: plan.review_before_output,
        }
    }
}

/// An expectation follows the connected production, not the OBS collection picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedPreflight {
    pub(crate) connection: ConnectionId,
    #[serde(
        serialize_with = "serialize_endpoint",
        deserialize_with = "deserialize_endpoint"
    )]
    pub(crate) endpoint: ObsEndpoint,
    pub(crate) plan: PreflightPlan,
}

fn serialize_endpoint<S>(endpoint: &ObsEndpoint, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&endpoint.to_string())
}

fn deserialize_endpoint<'de, D>(deserializer: D) -> Result<ObsEndpoint, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let text = String::deserialize(deserializer)?;
    text.parse().map_err(|error: EndpointError| {
        DeserializeError::custom(format!(
            "preflight endpoint {text:?} is not an OBS endpoint: {error:?}"
        ))
    })
}
