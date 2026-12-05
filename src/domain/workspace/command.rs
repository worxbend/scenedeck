//! Source controls an operator sends to OBS from the operating view.

use std::time::Duration;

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

/// A seek position checked against the media duration OBS reports when the
/// seek is sent, so a stale duration never admits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MediaCursor {
    position_ms: i64,
}

/// Why a seek is not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeekRefusal {
    /// OBS reports no positive duration, so there is no range to seek in.
    DurationUnknown,
    /// The position lies before the start or past the end of the media.
    OutsideDuration,
}

impl MediaCursor {
    /// `position_ms` when it lies within `duration`, both ends included.
    pub(crate) fn within(
        position_ms: i64,
        duration: Option<Duration>,
    ) -> Result<Self, SeekRefusal> {
        let duration = duration
            .filter(|duration| !duration.is_zero())
            .ok_or(SeekRefusal::DurationUnknown)?;
        let position = u64::try_from(position_ms)
            .map(Duration::from_millis)
            .map_err(|_| SeekRefusal::OutsideDuration)?;
        if position > duration {
            return Err(SeekRefusal::OutsideDuration);
        }
        Ok(Self { position_ms })
    }

    pub(crate) const fn position_ms(self) -> i64 {
        self.position_ms
    }
}

#[cfg(test)]
mod tests {
    use super::{MediaCursor, SeekRefusal};
    use std::time::Duration;

    const FIVE_SECONDS: Option<Duration> = Some(Duration::from_secs(5));

    #[test]
    fn a_seek_lands_anywhere_from_the_start_to_the_end_of_the_media() {
        for position_ms in [0, 2_500, 5_000] {
            let cursor = MediaCursor::within(position_ms, FIVE_SECONDS);
            assert_eq!(cursor.map(MediaCursor::position_ms), Ok(position_ms));
        }
    }

    #[test]
    fn a_seek_before_the_start_or_past_the_end_is_refused() {
        for position_ms in [-1, 5_001, i64::MIN, i64::MAX] {
            assert_eq!(
                MediaCursor::within(position_ms, FIVE_SECONDS),
                Err(SeekRefusal::OutsideDuration),
                "{position_ms}"
            );
        }
    }

    #[test]
    fn media_without_a_positive_duration_cannot_be_sought() {
        for duration in [None, Some(Duration::ZERO)] {
            assert_eq!(
                MediaCursor::within(0, duration),
                Err(SeekRefusal::DurationUnknown),
                "{duration:?}"
            );
        }
    }

    #[test]
    fn a_fractional_millisecond_of_duration_still_counts() {
        let duration = Some(Duration::from_micros(1_000_500));
        assert_eq!(
            MediaCursor::within(1_000, duration).map(MediaCursor::position_ms),
            Ok(1_000)
        );
        assert_eq!(
            MediaCursor::within(1_001, duration),
            Err(SeekRefusal::OutsideDuration)
        );
        let shorter_than_a_millisecond = Some(Duration::from_micros(500));
        assert!(MediaCursor::within(0, shorter_than_a_millisecond).is_ok());
    }
}
