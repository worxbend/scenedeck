//! Names an operator types for local notes and saved values.
//!
//! Each context names its own policy. Bookmarks forgive surrounding
//! whitespace and store the trimmed text; preset names round-trip exactly, so
//! the same visible name always addresses the same preset.

/// How one context admits an operator-typed label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LabelPolicy {
    /// Surrounding whitespace is dropped; the label must keep visible text.
    Trimmed { max_chars: usize },
    /// The label is kept as typed, so surrounding whitespace is refused.
    Exact { max_chars: usize },
}

impl LabelPolicy {
    /// Longest label the policy admits, in characters, before trimming.
    pub(crate) const fn max_chars(self) -> usize {
        match self {
            Self::Trimmed { max_chars } | Self::Exact { max_chars } => max_chars,
        }
    }

    /// The label to store for `text`, or `None` when the policy refuses it.
    pub(crate) fn admit(self, text: &str) -> Option<&str> {
        let fits = text.chars().count() <= self.max_chars() && !text.chars().any(char::is_control);
        let label = match self {
            Self::Trimmed { .. } => text.trim(),
            Self::Exact { .. } if text.trim() == text => text,
            Self::Exact { .. } => return None,
        };
        (fits && !label.is_empty()).then_some(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRIMMED: LabelPolicy = LabelPolicy::Trimmed { max_chars: 4 };
    const EXACT: LabelPolicy = LabelPolicy::Exact { max_chars: 4 };

    #[test]
    fn trimmed_labels_store_the_visible_text() {
        assert_eq!(TRIMMED.admit(" ab "), Some("ab"));
        assert_eq!(TRIMMED.admit("abcd"), Some("abcd"));
        for refused in ["", "   ", "abcde", " abcd", "a\nb", "a\tb"] {
            assert_eq!(TRIMMED.admit(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn exact_labels_refuse_surrounding_whitespace() {
        assert_eq!(EXACT.admit("a b"), Some("a b"));
        assert_eq!(EXACT.admit("äöüß"), Some("äöüß"));
        for refused in ["", " ", " ab", "ab ", "abcde", "a\u{7}b"] {
            assert_eq!(EXACT.admit(refused), None, "{refused:?}");
        }
    }
}
