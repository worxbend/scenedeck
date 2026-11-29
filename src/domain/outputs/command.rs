//! Output controls an operator sends to OBS.

/// Controls whose state is independent of the currently inspected scene/source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalToggle {
    StudioMode,
    VirtualCamera,
}
