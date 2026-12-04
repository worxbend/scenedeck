//! How a boundary names the dependencies it refuses.

/// How a boundary names a dependency it refuses.
///
/// Path variants see a `self::` or `super::` path resolved to the `crate::`
/// path it names, so a relative path matches the same rules.
#[derive(Clone, Copy)]
pub(in crate::architecture_tests) enum Forbidden<'a> {
    /// The path starts with this `::` prefix. A trailing `::` is ignored.
    PathPrefix(&'a str),
    /// The path starts with `prefix` but with none of `allowed`, the
    /// subtrees spared inside it. An `allowed` entry outside `prefix` spares
    /// nothing. A trailing `::` on any of them is ignored.
    PathPrefixExcept {
        prefix: &'a str,
        allowed: &'a [&'a str],
    },
    /// Any segment of the path is exactly this name.
    AnySegment(&'a str),
    /// The path ends with these `::` segments, however it is qualified.
    PathSuffix(&'a str),
    /// A method call `receiver.name(..)` with exactly this method name,
    /// whatever the receiver's type. Paths never match.
    MethodCall(&'a str),
    /// A method call `receiver.name(..)` with exactly this method name and
    /// exactly `args` arguments, whatever the receiver's type. Paths never
    /// match, and neither do macro tokens whose arguments are not Rust
    /// expressions.
    MethodCallWithArgs { name: &'a str, args: usize },
    /// A string literal whose value this predicate accepts. Paths never match.
    Literal(fn(&str) -> bool),
    /// `term` anywhere inside the arguments of a macro whose name, the last
    /// segment of its path, is one of `macros`. Elsewhere it matches
    /// nothing, and so does an `InMacro` term.
    InMacro {
        macros: &'a [&'a str],
        term: &'a Forbidden<'a>,
    },
}

impl<'a> Forbidden<'a> {
    /// This rule as it applies inside the macros named by `enclosing`,
    /// outermost first: an `InMacro` rule becomes its term inside a named
    /// macro and drops out elsewhere; any other rule applies everywhere.
    pub(super) fn at_site(self, enclosing: &[String]) -> Option<Forbidden<'a>> {
        match self {
            Self::InMacro { macros, term } => enclosing
                .iter()
                .any(|name| macros.contains(&name.as_str()))
                .then_some(*term),
            rule => Some(rule),
        }
    }

    pub(super) fn matches(self, segments: &[String]) -> bool {
        match self {
            Self::PathPrefix(prefix) => starts_with(segments, prefix),
            Self::PathPrefixExcept { prefix, allowed } => {
                starts_with(segments, prefix)
                    && !allowed.iter().any(|allowed| starts_with(segments, allowed))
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
            Self::MethodCall(_)
            | Self::MethodCallWithArgs { .. }
            | Self::Literal(_)
            | Self::InMacro { .. } => false,
        }
    }

    /// Whether a call of `method` with `args` arguments matches; `None`
    /// when the arguments could not be counted.
    pub(super) fn matches_method(self, method: &str, args: Option<usize>) -> bool {
        match self {
            Self::MethodCall(name) => name == method,
            Self::MethodCallWithArgs {
                name,
                args: expected,
            } => name == method && args == Some(expected),
            _ => false,
        }
    }

    pub(super) fn matches_literal(self, value: &str) -> bool {
        matches!(self, Self::Literal(accepts) if accepts(value))
    }
}

fn starts_with(segments: &[String], prefix: &str) -> bool {
    let prefix: Vec<_> = prefix.trim_end_matches("::").split("::").collect();
    segments
        .iter()
        .map(String::as_str)
        .take(prefix.len())
        .eq(prefix)
}
