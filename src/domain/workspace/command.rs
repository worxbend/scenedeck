//! Source controls an operator sends to OBS from the operating view.

use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::workspace::source::{FilterName, SceneItemId};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SourceCommand {
    SetItemEnabled {
        owner: SceneName,
        item_id: SceneItemId,
        enabled: bool,
    },
    Media {
        input: InputName,
        action: MediaAction,
    },
    SeekMedia {
        input: InputName,
        position_ms: i64,
    },
    SetFilterEnabled {
        input: InputName,
        filter: FilterName,
        enabled: bool,
    },
    SetText {
        input: InputName,
        text: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MediaAction {
    Play,
    Pause,
    Stop,
    Restart,
    Next,
    Previous,
}
