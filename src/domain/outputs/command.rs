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
    RecordChapter(ChapterName),
    SetReplayActive(bool),
    SaveReplay,
    SetVirtualCamera(bool),
}

/// The name an operator gives a recording chapter marker: trimmed, and never
/// blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChapterName(String);

impl ChapterName {
    /// The typed text without surrounding whitespace; `None` when nothing is
    /// left.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let name = text.trim();
        (!name.is_empty()).then(|| Self(name.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::ChapterName;

    #[test]
    fn a_chapter_name_is_the_typed_text_without_surrounding_whitespace() {
        for (typed, name) in [
            ("Intro", "Intro"),
            ("  Q&A \t", "Q&A"),
            ("Part 2", "Part 2"),
        ] {
            assert_eq!(
                ChapterName::parse(typed).as_ref().map(ChapterName::as_str),
                Some(name)
            );
        }
    }

    #[test]
    fn blank_text_is_not_a_chapter_name() {
        for blank in ["", " ", "\t\n "] {
            assert_eq!(ChapterName::parse(blank), None, "{blank:?}");
        }
    }
}
