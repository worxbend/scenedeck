//! One health alert: which family it belongs to, and which phase it is in.
//!
//! Stats, output and audio alerts are different kinds of evidence. A monitor
//! keys its own map on its own family, and [`AlertKind`] is the wrapper the
//! shell and the session report share. Banner order is [`AlertKind`]'s order,
//! not the order of the variants in source.

use crate::domain::kernel::identity::InputRef;
use std::cmp::Ordering;

/// A sampled statistics condition. Stats alerts key on this, not on [`AlertKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum StatsAlert {
    NetworkDrops,
    RenderOverload,
    EncoderOverload,
    LowDisk,
}

/// A latched connection or output incident. Output alerts key on this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OutputAlert {
    ConnectionLost,
    StreamStopped,
    RecordStopped,
}

/// Silence or clipping of one input. The input is the identity, not its
/// place in the rule list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AudioAlert {
    Silence(InputRef),
    Clipping(InputRef),
}

impl AudioAlert {
    fn input(&self) -> &InputRef {
        match self {
            Self::Silence(input) | Self::Clipping(input) => input,
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Silence(_) => 0,
            Self::Clipping(_) => 1,
        }
    }
}

impl PartialOrd for AudioAlert {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AudioAlert {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank()
            .cmp(&other.rank())
            .then_with(|| cmp_input(self.input(), other.input()))
    }
}

/// The alert the shell shows and the session report records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AlertKind {
    Output(OutputAlert),
    Stats(StatsAlert),
    Audio(AudioAlert),
}

impl AlertKind {
    /// Banner rank. Output incidents, then sampled stats, then audio.
    /// Silence stays ahead of clipping, as it did when both were arms of one enum.
    fn rank(&self) -> u8 {
        match self {
            Self::Output(OutputAlert::ConnectionLost) => 0,
            Self::Output(OutputAlert::StreamStopped) => 1,
            Self::Output(OutputAlert::RecordStopped) => 2,
            Self::Stats(StatsAlert::NetworkDrops) => 3,
            Self::Stats(StatsAlert::RenderOverload) => 4,
            Self::Stats(StatsAlert::EncoderOverload) => 5,
            Self::Stats(StatsAlert::LowDisk) => 6,
            Self::Audio(AudioAlert::Silence(_)) => 7,
            Self::Audio(AudioAlert::Clipping(_)) => 8,
        }
    }

    /// The input an audio alert names. Other families do not name one.
    pub(crate) fn input(&self) -> Option<&InputRef> {
        match self {
            Self::Audio(alert) => Some(alert.input()),
            Self::Output(_) | Self::Stats(_) => None,
        }
    }
}

impl PartialOrd for AlertKind {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AlertKind {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank()
            .cmp(&other.rank())
            .then_with(|| match (self, other) {
                (Self::Audio(left), Self::Audio(right)) => left.cmp(right),
                _ => Ordering::Equal,
            })
    }
}

fn cmp_input(left: &InputRef, right: &InputRef) -> Ordering {
    left.name
        .cmp(&right.name)
        .then_with(|| left.uuid.as_deref().cmp(&right.uuid.as_deref()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlertPhase {
    Active,
    Recovering,
    Unobserved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alert {
    pub(crate) event_id: Option<u64>,
    pub(crate) kind: AlertKind,
    pub(crate) phase: AlertPhase,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::kernel::identity::ObsUuid;

    fn input(name: &str) -> InputRef {
        InputRef {
            name: name.into(),
            uuid: ObsUuid::parse(name),
        }
    }

    #[test]
    fn banner_order_is_fixed_and_audio_alerts_order_by_input() {
        let amy = input("amy");
        let bob = input("bob");
        let ordered = [
            AlertKind::Output(OutputAlert::ConnectionLost),
            AlertKind::Output(OutputAlert::StreamStopped),
            AlertKind::Output(OutputAlert::RecordStopped),
            AlertKind::Stats(StatsAlert::NetworkDrops),
            AlertKind::Stats(StatsAlert::RenderOverload),
            AlertKind::Stats(StatsAlert::EncoderOverload),
            AlertKind::Stats(StatsAlert::LowDisk),
            AlertKind::Audio(AudioAlert::Silence(amy.clone())),
            AlertKind::Audio(AudioAlert::Silence(bob.clone())),
            AlertKind::Audio(AudioAlert::Clipping(amy)),
            AlertKind::Audio(AudioAlert::Clipping(bob)),
        ];
        let mut sorted = ordered.clone();
        sorted.sort();
        assert_eq!(sorted, ordered);
    }
}
