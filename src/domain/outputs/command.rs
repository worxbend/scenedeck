//! Output controls an operator sends to OBS.

/// Controls whose state is independent of the currently inspected scene/source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GlobalToggle {
    StudioMode,
    VirtualCamera,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OutputCommand {
    SetRecordingPaused(bool),
    SplitRecording,
    RecordChapter(String),
    SetReplayActive(bool),
    SaveReplay,
    SetVirtualCamera(bool),
}
