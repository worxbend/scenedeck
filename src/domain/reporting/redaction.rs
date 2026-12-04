//! Writing `[redacted]` over identifying values that free text quotes.

/// Written over an identifying value the operator chose not to share.
pub(super) const REDACTED: &str = "[redacted]";

/// Where a quoted identifier counts as a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Matching {
    /// Every occurrence, even inside a longer word. Fits identifiers too
    /// specific to collide with ordinary text, such as file paths.
    Anywhere,
    /// Only occurrences that are not part of a longer word, so a host named
    /// `host` is scrubbed from `host restarted` but not from `ghost`. Fits
    /// short hosts and connection names, which are often ordinary words.
    WholeToken,
}

/// Replaces a fixed set of identifiers wherever free text quotes them.
pub(super) struct Scrubber {
    /// Longest first, so an identifier that contains another is replaced
    /// whole. Never empty: an empty identifier would match everywhere.
    identifiers: Vec<String>,
    matching: Matching,
}

impl Scrubber {
    pub(super) fn new(identifiers: impl IntoIterator<Item = String>, matching: Matching) -> Self {
        let mut identifiers: Vec<String> = identifiers
            .into_iter()
            .filter(|identifier| !identifier.is_empty())
            .collect();
        identifiers.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        identifiers.dedup();
        Self {
            identifiers,
            matching,
        }
    }

    pub(super) fn scrub(&self, text: &mut String) {
        for identifier in &self.identifiers {
            if !text.contains(identifier.as_str()) {
                continue;
            }
            *text = match self.matching {
                Matching::Anywhere => text.replace(identifier.as_str(), REDACTED),
                Matching::WholeToken => replace_whole_tokens(text, identifier),
            };
        }
    }
}

/// Characters that continue a word, host name label or connection name, so
/// a match next to one is only part of a longer token. A dot is not one:
/// `host.` ends a sentence as often as it starts a longer domain name, and
/// leaving the host in place is the worse mistake.
fn continues_token(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

fn replace_whole_tokens(text: &str, identifier: &str) -> String {
    let mut scrubbed = String::with_capacity(text.len());
    let mut copied = 0;
    let mut search_from = 0;
    while let Some(offset) = text[search_from..].find(identifier) {
        let start = search_from + offset;
        let end = start + identifier.len();
        if is_whole_token(text, start, end) {
            scrubbed.push_str(&text[copied..start]);
            scrubbed.push_str(REDACTED);
            copied = end;
            search_from = end;
        } else {
            // A rejected match can overlap a whole one that starts inside it.
            search_from = start + text[start..].chars().next().map_or(1, char::len_utf8);
        }
    }
    scrubbed.push_str(&text[copied..]);
    scrubbed
}

/// Whether `text[start..end]` is not part of a longer token. An identifier
/// edge that is itself punctuation, such as the bracket of `[::1]`, needs no
/// boundary beyond it.
fn is_whole_token(text: &str, start: usize, end: usize) -> bool {
    let matched = &text[start..end];
    let open_start = matched.chars().next().is_some_and(continues_token)
        && text[..start]
            .chars()
            .next_back()
            .is_some_and(continues_token);
    let open_end = matched.chars().next_back().is_some_and(continues_token)
        && text[end..].chars().next().is_some_and(continues_token);
    !open_start && !open_end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrubbed(identifiers: &[&str], matching: Matching, text: &str) -> String {
        let scrubber = Scrubber::new(identifiers.iter().map(|id| (*id).to_owned()), matching);
        let mut text = text.to_owned();
        scrubber.scrub(&mut text);
        text
    }

    #[test]
    fn whole_tokens_are_replaced_at_text_edges_and_beside_punctuation() {
        assert_eq!(
            scrubbed(&["obs"], Matching::WholeToken, "obs: (obs), obs. obs"),
            "[redacted]: ([redacted]), [redacted]. [redacted]"
        );
    }

    #[test]
    fn a_token_inside_a_longer_word_or_name_is_kept() {
        let text = "mobs obsessed obs_2 obs-studio Ωobs";
        assert_eq!(scrubbed(&["obs"], Matching::WholeToken, text), text);
    }

    #[test]
    fn a_rejected_match_does_not_hide_an_overlapping_whole_token() {
        assert_eq!(
            scrubbed(&["a.a"], Matching::WholeToken, "xa.a.a"),
            "xa.[redacted]"
        );
    }

    #[test]
    fn the_longest_identifier_is_replaced_before_one_it_contains() {
        assert_eq!(
            scrubbed(
                &["obs", "obs:4455"],
                Matching::WholeToken,
                "obs:4455 and obs"
            ),
            "[redacted] and [redacted]"
        );
    }

    #[test]
    fn anywhere_matching_replaces_inside_longer_text() {
        assert_eq!(
            scrubbed(&["/a/b.mkv"], Matching::Anywhere, "x/a/b.mkv_old"),
            "x[redacted]_old"
        );
    }

    #[test]
    fn an_empty_identifier_never_rewrites_text() {
        assert_eq!(scrubbed(&[""], Matching::WholeToken, "a b"), "a b");
        assert_eq!(scrubbed(&[""], Matching::Anywhere, "a b"), "a b");
    }
}
