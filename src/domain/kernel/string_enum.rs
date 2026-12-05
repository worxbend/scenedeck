//! Closed sets of states persisted as one word.

use std::fmt;

/// A spelling that names no variant of a strict closed set.
///
/// Strict sets are the ones where an unknown word must not be guessed at,
/// such as a scene role in a hand-edited registry: the caller decides
/// whether to skip the value or fail the read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownSpelling {
    set: &'static str,
    spelling: String,
}

impl UnknownSpelling {
    /// `spelling` read where a `set` was expected.
    pub(crate) fn new(set: &'static str, spelling: &str) -> Self {
        Self {
            set,
            spelling: spelling.to_owned(),
        }
    }
}

impl fmt::Display for UnknownSpelling {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown {} `{}`", self.set, self.spelling)
    }
}

impl std::error::Error for UnknownSpelling {}

/// Declare an enum whose variants persist as fixed words, from one table of
/// variant and spelling pairs.
///
/// Every spelling table comes from that one list. Written out by hand, the
/// `ALL` list, the `as_str` match, the `FromStr` match and the serde impls
/// drift apart: a variant missing from one of them writes a word it cannot
/// read back, and the setting quietly resets on the next load.
///
/// The enum gets `Debug`, `Clone`, `Copy`, `PartialEq` and `Eq`, plus:
/// - `ALL`, every variant in declaration order. Pickers and summaries list
///   variants in this order, so reordering the table reorders the UI;
/// - `as_str`, the persisted spelling, and `Display`, which writes it;
/// - `FromStr` and serde `Serialize`/`Deserialize` through the same spellings.
///
/// Two forms decide what an unknown word reads as:
///
/// - `enum Name default Variant { .. }` is lenient. Parsing never fails: an
///   unknown word reads as `Variant`, which is also `Default`. Settings use
///   this form, so a value from a newer build or a hand edit cannot fail the
///   whole config load and lose every other setting with it. A variant may
///   accept older spellings after its own, as `Plain => "plain" | "none"`;
///   it always writes the first.
/// - `enum Name { .. }` is strict. `FromStr` fails with [`UnknownSpelling`],
///   and serde rejects the word with its usual unknown-variant error.
macro_rules! string_enum {
    (
        @table
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($(#[$variant_meta:meta])* $variant:ident => $spelling:literal),+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant),+
        }

        impl $name {
            /// Every variant, in declaration order.
            #[allow(
                dead_code,
                reason = "generated for every closed set; not every set lists its variants"
            )]
            $vis const ALL: [Self; [$(stringify!($variant)),+].len()] = [$(Self::$variant),+];

            /// The persisted spelling.
            $vis const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $spelling),+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_str(self.as_str())
            }
        }
    };

    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident default $fallback:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $spelling:literal $(| $alias:literal)*
            ),+ $(,)?
        }
    ) => {
        $crate::domain::kernel::string_enum::string_enum! {
            @table
            $(#[$meta])*
            $vis enum $name {
                $($(#[$variant_meta])* $variant => $spelling),+
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$fallback
            }
        }

        impl std::str::FromStr for $name {
            /// Parsing never fails: an unknown spelling reads as the default.
            type Err = std::convert::Infallible;

            fn from_str(spelling: &str) -> Result<Self, Self::Err> {
                Ok(match spelling {
                    $($spelling $(| $alias)* => Self::$variant,)+
                    _ => Self::$fallback,
                })
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                let spelling = String::deserialize(deserializer)?;
                match spelling.parse() {
                    Ok(parsed) => Ok(parsed),
                    // `FromStr::Err` is `Infallible`, so this arm cannot be
                    // reached; matching on the empty type proves it.
                    Err(never) => match never {},
                }
            }
        }
    };

    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $spelling:literal $(| $alias:literal)*
            ),+ $(,)?
        }
    ) => {
        $crate::domain::kernel::string_enum::string_enum! {
            @table
            $(#[$meta])*
            $vis enum $name {
                $($(#[$variant_meta])* $variant => $spelling),+
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::domain::kernel::string_enum::UnknownSpelling;

            fn from_str(spelling: &str) -> Result<Self, Self::Err> {
                match spelling {
                    $($spelling $(| $alias)* => Ok(Self::$variant),)+
                    _ => Err($crate::domain::kernel::string_enum::UnknownSpelling::new(
                        stringify!($name),
                        spelling,
                    )),
                }
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                const SPELLINGS: &[&str] = &[$($spelling),+];
                let spelling = String::deserialize(deserializer)?;
                spelling
                    .parse()
                    .map_err(|_| serde::de::Error::unknown_variant(&spelling, SPELLINGS))
            }
        }
    };
}

pub(crate) use string_enum;

#[cfg(test)]
mod tests {
    use super::UnknownSpelling;

    string_enum! {
        enum Lenient default Middle {
            First => "first" | "one",
            Middle => "middle",
            Last => "last",
        }
    }

    string_enum! {
        enum Strict {
            Only => "only" | "sole",
            Other => "other",
        }
    }

    #[test]
    fn all_lists_every_variant_in_declaration_order() {
        assert_eq!(
            Lenient::ALL,
            [Lenient::First, Lenient::Middle, Lenient::Last]
        );
        assert_eq!(Strict::ALL, [Strict::Only, Strict::Other]);
    }

    #[test]
    fn every_variant_writes_and_reads_back_its_spelling() {
        for variant in Lenient::ALL {
            let json = serde_json::to_string(&variant).expect("serialize");
            assert_eq!(json, format!("\"{variant}\""));
            assert_eq!(serde_json::from_str::<Lenient>(&json).ok(), Some(variant));
        }
        for variant in Strict::ALL {
            assert_eq!(variant.as_str().parse(), Ok(variant));
        }
    }

    #[test]
    fn an_alias_reads_as_its_variant_and_writes_the_first_spelling() {
        assert_eq!("one".parse(), Ok(Lenient::First));
        assert_eq!(Lenient::First.as_str(), "first");
        assert_eq!("sole".parse(), Ok(Strict::Only));
    }

    #[test]
    fn a_lenient_set_reads_an_unknown_spelling_as_its_default() {
        assert_eq!(Lenient::default(), Lenient::Middle);
        assert_eq!("future".parse(), Ok(Lenient::Middle));
        assert_eq!(
            serde_json::from_str::<Lenient>("\"future\"").ok(),
            Some(Lenient::Middle)
        );
    }

    #[test]
    fn a_strict_set_rejects_an_unknown_spelling() {
        assert_eq!(
            "future".parse::<Strict>(),
            Err(UnknownSpelling::new("Strict", "future"))
        );
        assert_eq!(
            UnknownSpelling::new("Strict", "future").to_string(),
            "unknown Strict `future`"
        );
        let error = serde_json::from_str::<Strict>("\"future\"").expect_err("strict");
        assert!(
            error
                .to_string()
                .starts_with("unknown variant `future`, expected `only` or `other`"),
            "{error}"
        );
    }
}
