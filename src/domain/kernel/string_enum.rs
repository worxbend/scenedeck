//! Serde for closed sets of states persisted as one lowercase word.

/// Derive `Serialize`/`Deserialize` for an enum stored as a lowercase string.
///
/// Several settings are closed sets of states that persist as a single word:
/// theme mode, language, motion level, mixer mode, hotkey style, and so on.
/// They all round-trip the same way — write `as_str()`, read it back through
/// `FromStr` — and each was carrying its own copy of two trait impls that
/// differed only in the type name. Eight copies of the same twenty lines is
/// eight chances for one of them to serialize the wrong thing without anyone
/// noticing.
///
/// The type must provide:
/// - `fn as_str(&self) -> &str`, giving the stored spelling, and
/// - `FromStr` with `Err = Infallible`, which is what makes reading total:
///   an unrecognized value falls back to the type's default rather than
///   failing the whole config load and losing every other setting with it.
macro_rules! string_enum_serde {
    ($ty:ty) => {
        impl serde::Serialize for $ty {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                match value.parse() {
                    Ok(parsed) => Ok(parsed),
                    // `FromStr::Err` is `Infallible`, so this arm cannot be
                    // reached; matching on the empty type proves it.
                    Err(never) => match never {},
                }
            }
        }
    };
}

pub(crate) use string_enum_serde;
