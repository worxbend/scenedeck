//! One health alert: what it names and which phase it is in.
//!
//! The kind's order is the banner order. A variant reorder changes which
//! alert the shell shows first.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum AlertKind {
    ConnectionLost,
    StreamStopped,
    RecordStopped,
    NetworkDrops,
    RenderOverload,
    EncoderOverload,
    LowDisk,
    AudioSilence(usize),
    AudioClipping(usize),
}

impl AlertKind {
    /// The audio input an audio alert names, as an index into `AudioAlerts`.
    pub(crate) const fn audio_index(self) -> Option<usize> {
        match self {
            Self::AudioSilence(index) | Self::AudioClipping(index) => Some(index),
            Self::ConnectionLost
            | Self::StreamStopped
            | Self::RecordStopped
            | Self::NetworkDrops
            | Self::RenderOverload
            | Self::EncoderOverload
            | Self::LowDisk => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlertPhase {
    Active,
    Recovering,
    Unobserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Alert {
    pub(crate) event_id: Option<u64>,
    pub(crate) kind: AlertKind,
    pub(crate) phase: AlertPhase,
}
