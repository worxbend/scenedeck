//! A failed OBS request, with the cause chain still attached.
//!
//! `infra` never names the OBS client crate. The adapter boxes that error
//! into [`ObsRequestError::source`] before the value crosses this module.
//! The source is an `Arc` because `AppEvent` clones `AppError` onto the GTK
//! thread, and a boxed trait object is not `Clone`.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

/// Why an OBS request failed, independent of the text OBS sent back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObsErrorKind {
    /// OBS reported that the named resource does not exist.
    NotFound,
    /// OBS or the request gate refused the call before it could succeed.
    Refused,
    /// The request or the connect wait ran out of time.
    Timeout,
    /// The socket is gone, or this connection's admission was retired.
    Disconnected,
    /// The failure is a protocol, parse, or unexpected processing error.
    Protocol,
}

/// One failed OBS request.
///
/// `request` is the obs-websocket request type, or a stable id for a refusal
/// SceneDeck makes before any request is sent. `subject` is the input, scene
/// item, or container the sentence names. `source` keeps the cause chain.
#[derive(Debug, Clone)]
pub struct ObsRequestError {
    /// obs-websocket request type, or a stable id for a local refusal.
    pub request: &'static str,
    /// Coarse class of the failure.
    pub kind: ObsErrorKind,
    /// Catalog id for the operator sentence, or empty when the cause text is enough.
    ///
    /// Kept apart from `request`: an obs-websocket request name is spelled
    /// only inside the adapter, and this id is what the catalogs match.
    pub notice: &'static str,
    /// The input, item, or container a sentence names, when it has one.
    pub subject: Option<Arc<str>>,
    /// The cause chain. Absent when SceneDeck refused before sending.
    pub source: Option<Arc<dyn Error + Send + Sync>>,
}

/// Why outstanding OBS work was abandoned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObsRetirement {
    /// The caller cancelled the connection.
    Cancelled,
    /// A request missed its deadline and admission was retired.
    Deadline,
}

impl ObsRequestError {
    /// A refusal SceneDeck makes with no upstream error.
    pub(crate) const THUMBNAIL_CANCELLED: &'static str = "thumbnail-cancelled";
    /// The source walk ran out of inspected items.
    pub(crate) const SOURCE_BUDGET: &'static str = "source-inspection-budget";
    /// The source walk ran out of containers.
    pub(crate) const CONTAINER_BUDGET: &'static str = "container-inspection-budget";
    /// The input list is larger than the inspection budget.
    pub(crate) const INPUT_BUDGET: &'static str = "input-inventory-budget";
    /// The audio list is larger than the inspection budget.
    pub(crate) const AUDIO_BUDGET: &'static str = "audio-inventory-budget";
    /// The source kind has no text-editing contract.
    pub(crate) const TEXT_BUILTIN: &'static str = "text-builtin-only";
    /// The text source reads its contents from a file.
    pub(crate) const TEXT_FILE: &'static str = "text-file-backed";
    /// OBS reported no duration, so a seek has no range.
    pub(crate) const SEEK_DURATION: &'static str = "seek-duration";
    /// The seek position is outside the duration OBS just reported.
    pub(crate) const SEEK_OUTSIDE: &'static str = "seek-outside";
    /// OBS reported a mute or volume that is not a finite gain.
    pub(crate) const INVALID_VOLUME: &'static str = "invalid-audio-volume";
    /// Studio mode changed between the click and the scene change.
    pub(crate) const SCENE_MODE: &'static str = "scene-mode-changed";
    /// GetInputMute failed for one named input.
    pub(crate) const INPUT_MUTE: &'static str = "input-mute";
    /// GetInputVolume failed for one named input.
    pub(crate) const INPUT_VOLUME: &'static str = "input-volume";
    /// GetSceneItemEnabled failed for one named item.
    pub(crate) const ITEM_VISIBILITY: &'static str = "item-visibility";
    /// A named container or input failed, and the sentence is its name plus the cause.
    pub(crate) const NAMED: &'static str = "named-failure";
    /// The request gate hit its deadline before OBS answered.
    pub(crate) const GATE_TIMEOUT: &'static str = "gate-timeout";
    /// The caller's check failed, so the request was not sent.
    pub(crate) const STALE: &'static str = "request-stale";
    /// This connection's admission was retired before the request finished.
    pub(crate) const CONNECTION_RETIRED: &'static str = "connection-retired";

    /// One failed request. `source` is the cause chain, already boxed.
    pub(crate) fn new(
        request: &'static str,
        kind: ObsErrorKind,
        notice: &'static str,
        subject: Option<Arc<str>>,
        source: Option<Arc<dyn Error + Send + Sync>>,
    ) -> Self {
        Self {
            request,
            kind,
            notice,
            subject,
            source,
        }
    }

    /// The cause chain, outermost first, without the subject name.
    pub(crate) fn cause(&self) -> String {
        self.source
            .as_ref()
            .map(|source| error_chain(source.as_ref()))
            .unwrap_or_default()
    }
}

impl fmt::Display for ObsRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.subject, &self.source) {
            (Some(subject), Some(source)) => {
                write!(formatter, "{subject}: {}", error_chain(source.as_ref()))
            }
            (None, Some(source)) => formatter.write_str(&error_chain(source.as_ref())),
            (Some(subject), None) => formatter.write_str(subject),
            (None, None) => formatter.write_str(self.request),
        }
    }
}

impl Error for ObsRequestError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_ref().map(|source| source.as_ref() as _)
    }
}

/// Outermost message first, then each [`Error::source`], so the root cause
/// is in the string even when an upstream `Display` hides it.
pub(crate) fn error_chain(error: &(dyn Error + 'static)) -> String {
    let mut parts = Vec::new();
    push_unique(&mut parts, error.to_string());
    let mut current = error;
    while let Some(next) = current.source() {
        push_unique(&mut parts, next.to_string());
        current = next;
    }
    parts.join(": ")
}

fn push_unique(parts: &mut Vec<String>, text: String) {
    if !text.is_empty() && parts.last().is_none_or(|last| last != &text) {
        parts.push(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Leaf;

    impl fmt::Display for Leaf {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("root cause")
        }
    }

    impl Error for Leaf {}

    #[derive(Debug)]
    struct Wrap(Leaf);

    impl fmt::Display for Wrap {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("outer")
        }
    }

    impl Error for Wrap {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn display_includes_the_root_cause_not_only_the_outer_message() {
        let error = ObsRequestError::new(
            "GetSceneList",
            ObsErrorKind::Protocol,
            "",
            None,
            Some(Arc::new(Wrap(Leaf))),
        );
        let text = error.to_string();
        assert!(text.contains("root cause"), "{text}");
        assert!(text.contains("outer"), "{text}");
    }
}
