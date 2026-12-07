//! The Fluent catalogs compiled into the binary and the loader that formats
//! their messages.
//!
//! Each catalog is parsed the first time a lookup reaches it, so startup
//! parses only the catalogs the selected locales use.

use std::borrow::Cow;
use std::collections::HashMap;
use std::iter;
use std::sync::{Arc, Mutex, OnceLock};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use super::negotiate;
use crate::infra::sync::lock_or_recover;

/// One `.ftl` catalog: its locale tag and its text.
pub(super) struct CatalogSource {
    pub(super) locale: &'static str,
    pub(super) text: &'static str,
}

/// The catalog every lookup falls back to. It defines every message.
static FALLBACK_CATALOG: CatalogSource = CatalogSource {
    locale: "en",
    text: include_str!("../../../i18n/en/scenedeck.ftl"),
};

/// Every shipped translation, in locale-tag order. A new `i18n/<locale>/`
/// directory goes here too; a test compares this list with the directory.
static TRANSLATION_CATALOGS: [CatalogSource; 7] = [
    CatalogSource {
        locale: "de",
        text: include_str!("../../../i18n/de/scenedeck.ftl"),
    },
    CatalogSource {
        locale: "de-CH",
        text: include_str!("../../../i18n/de-CH/scenedeck.ftl"),
    },
    CatalogSource {
        locale: "es",
        text: include_str!("../../../i18n/es/scenedeck.ftl"),
    },
    CatalogSource {
        locale: "it",
        text: include_str!("../../../i18n/it/scenedeck.ftl"),
    },
    CatalogSource {
        locale: "pl",
        text: include_str!("../../../i18n/pl/scenedeck.ftl"),
    },
    CatalogSource {
        locale: "pt-PT",
        text: include_str!("../../../i18n/pt-PT/scenedeck.ftl"),
    },
    CatalogSource {
        locale: "uk",
        text: include_str!("../../../i18n/uk/scenedeck.ftl"),
    },
];

/// The fallback catalog first, then every translation.
pub(super) fn catalog_sources() -> impl Iterator<Item = &'static CatalogSource> {
    iter::once(&FALLBACK_CATALOG).chain(&TRANSLATION_CATALOGS)
}

type Bundle = FluentBundle<FluentResource>;

/// Formats messages from the selected catalogs, falling back from the most
/// preferred locale to the next, and last to English.
pub(crate) struct Loader {
    /// The fallback catalog first, as [`catalog_sources`] lists them.
    catalogs: Vec<Catalog>,
    /// Indices into `catalogs`, most preferred first. Lookups clone the
    /// `Arc` and format without holding the lock.
    selected: Mutex<Arc<[usize]>>,
    /// Argument-free messages for the current selection. [`Loader::select`]
    /// clears it while holding `selected`, so a lookup that starts after
    /// `select` returns cannot reuse the previous locale.
    argument_free: Mutex<HashMap<String, String>>,
}

impl Loader {
    /// A loader with only the fallback catalog selected.
    pub(super) fn new() -> Self {
        let catalogs: Vec<Catalog> = catalog_sources().filter_map(Catalog::new).collect();
        let loader = Self {
            catalogs,
            selected: Mutex::new(Arc::from([])),
            argument_free: Mutex::new(HashMap::new()),
        };
        loader.select(&[]);
        loader
    }

    /// Select the catalogs that best match `requested`, most preferred
    /// first. The fallback catalog is always among them.
    pub(super) fn select(&self, requested: &[LanguageIdentifier]) {
        let chosen = negotiate::negotiate(requested, &self.catalogs, self.catalogs.first());
        let indices: Arc<[usize]> = chosen
            .into_iter()
            .filter_map(|catalog| {
                self.catalogs
                    .iter()
                    .position(|candidate| std::ptr::eq(candidate, catalog))
            })
            .collect();
        let mut selected = lock_or_recover(&self.selected);
        *selected = indices;
        lock_or_recover(&self.argument_free).clear();
    }

    /// The message `id`, formatted without arguments.
    pub(crate) fn get(&self, id: &str) -> String {
        self.format(id, None)
    }

    /// The message `id`, formatted with `args` already converted to Fluent
    /// values. `fl!` expands to this: the fixed value type lets each
    /// argument convert with `.into()`.
    pub(crate) fn get_fluent_args<'args>(
        &self,
        id: &str,
        args: HashMap<&'args str, FluentValue<'args>>,
    ) -> String {
        self.get_args(id, args)
    }

    /// The message `id`, formatted with `args`.
    pub(crate) fn get_args<'args, K, V>(&self, id: &str, args: HashMap<K, V>) -> String
    where
        K: Into<Cow<'args, str>>,
        V: Into<FluentValue<'args>>,
    {
        let args = (!args.is_empty()).then(|| args.into_iter().collect::<FluentArgs<'_>>());
        self.format(id, args.as_ref())
    }

    /// The selected locales, most preferred first.
    #[cfg(test)]
    pub(crate) fn current_languages(&self) -> Vec<LanguageIdentifier> {
        let selection = self.selection();
        let languages = self
            .catalogs_in(&selection)
            .map(|catalog| catalog.language.clone())
            .collect();
        languages
    }

    /// The most preferred selected locale.
    #[cfg(test)]
    pub(crate) fn current_language(&self) -> LanguageIdentifier {
        self.current_languages()
            .into_iter()
            .next()
            .expect("the fallback catalog is always selected")
    }

    /// The first selected catalog that defines `id` formats it. An id no
    /// catalog defines renders a marker naming it, so the gap is visible in
    /// the UI and in the log.
    fn format(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        let selection = if args.is_none() {
            let selected = lock_or_recover(&self.selected);
            if let Some(cached) = lock_or_recover(&self.argument_free).get(id).cloned() {
                return cached;
            }
            let selection = Arc::clone(&selected);
            drop(selected);
            selection
        } else {
            self.selection()
        };
        let text = self
            .catalogs_in(&selection)
            .find_map(|catalog| catalog.format(id, args));
        let Some(text) = text else {
            tracing::error!(id, "no catalog defines this message");
            return format!("No localization for id: \"{id}\"");
        };
        if args.is_none() {
            let selected = lock_or_recover(&self.selected);
            if Arc::ptr_eq(&selection, &selected) {
                lock_or_recover(&self.argument_free).insert(id.to_owned(), text.clone());
            }
        }
        text
    }

    /// The selection at this moment. A concurrent [`Loader::select`]
    /// replaces it without disturbing a lookup already running.
    fn selection(&self) -> Arc<[usize]> {
        Arc::clone(&lock_or_recover(&self.selected))
    }

    fn catalogs_in<'a>(&'a self, selection: &'a [usize]) -> impl Iterator<Item = &'a Catalog> {
        selection
            .iter()
            .filter_map(|&index| self.catalogs.get(index))
    }
}

/// One catalog and its bundle, parsed on first use.
struct Catalog {
    language: LanguageIdentifier,
    text: &'static str,
    bundle: OnceLock<Bundle>,
}

impl Catalog {
    fn new(source: &'static CatalogSource) -> Option<Self> {
        let language = source
            .locale
            .parse()
            .inspect_err(|err| {
                tracing::error!(%err, locale = source.locale, "catalog locale is not a language tag");
            })
            .ok()?;
        Some(Self {
            language,
            text: source.text,
            bundle: OnceLock::new(),
        })
    }

    /// `id` formatted from this catalog, or `None` when it has no value
    /// here. A formatting error is logged and the partial text returned,
    /// because a message with one bad placeable still reads better than
    /// another locale's text.
    fn format(&self, id: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        let bundle = self.bundle();
        let pattern = bundle.get_message(id)?.value()?;
        let mut errors = Vec::new();
        let text = bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned();
        if !errors.is_empty() {
            tracing::error!(language = %self.language, id, ?errors, "failed to format a message");
        }
        Some(text)
    }

    fn bundle(&self) -> &Bundle {
        self.bundle
            .get_or_init(|| parse_bundle(&self.language, self.text))
    }
}

impl AsRef<LanguageIdentifier> for Catalog {
    fn as_ref(&self) -> &LanguageIdentifier {
        &self.language
    }
}

impl PartialEq for Catalog {
    fn eq(&self, other: &Self) -> bool {
        self.language == other.language
    }
}

/// Parse `text` into a bundle for `language`. Parse and add-resource errors
/// are logged and the entries that parsed are kept, so one broken entry
/// does not blank a whole translation; the locale test fails on any error.
fn parse_bundle(language: &LanguageIdentifier, text: &str) -> Bundle {
    // fluent-rs keeps a trailing CR in multiline values (fluent-rs#213).
    let resource =
        FluentResource::try_new(text.replace("\r\n", "\n")).unwrap_or_else(|(resource, errors)| {
            tracing::error!(%language, ?errors, "catalog has Fluent syntax errors");
            resource
        });
    let mut bundle = FluentBundle::new_concurrent(vec![language.clone()]);
    // Fluent wraps arguments in bidi isolation marks by default; GTK labels
    // and tests expect plain text.
    bundle.set_use_isolating(false);
    if let Err(errors) = bundle.add_resource(resource) {
        tracing::error!(%language, ?errors, "catalog has conflicting entries");
    }
    bundle
}
