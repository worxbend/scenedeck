//! How a boundary names the dependencies it refuses.

/// How a boundary names a dependency it refuses.
#[derive(Clone, Copy)]
pub(in crate::architecture_tests) enum Forbidden<'a> {
    /// The path starts with this `::` prefix. A trailing `::` is ignored.
    PathPrefix(&'a str),
    /// Any segment of the path is exactly this name.
    AnySegment(&'a str),
    /// The path ends with these `::` segments, however it is qualified.
    PathSuffix(&'a str),
    /// A string literal whose value this predicate accepts. Paths never match.
    Literal(fn(&str) -> bool),
}

impl Forbidden<'_> {
    pub(super) fn matches(self, segments: &[String]) -> bool {
        match self {
            Self::PathPrefix(prefix) => {
                let prefix: Vec<_> = prefix.trim_end_matches("::").split("::").collect();
                segments
                    .iter()
                    .map(String::as_str)
                    .take(prefix.len())
                    .eq(prefix)
            }
            Self::AnySegment(name) => segments.iter().any(|segment| segment == name),
            Self::PathSuffix(suffix) => {
                let suffix: Vec<_> = suffix.split("::").collect();
                segments.len() >= suffix.len()
                    && segments[segments.len() - suffix.len()..]
                        .iter()
                        .map(String::as_str)
                        .eq(suffix)
            }
            Self::Literal(_) => false,
        }
    }

    pub(super) fn matches_literal(self, value: &str) -> bool {
        matches!(self, Self::Literal(accepts) if accepts(value))
    }
}
