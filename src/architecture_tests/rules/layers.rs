//! Which modules each layer may import: one table, one test.
//!
//! Every top-level module is a layer with one row in [`LAYER_RULES`]. A row
//! lists everything the layer may name besides itself; every other layer,
//! and GTK unless the row allows it, is refused. A new top-level module
//! fails [`every_top_level_module_has_one_layer_row`] until it gets a row,
//! and the row's existence refuses it to every layer that does not list it.

use std::collections::BTreeSet;

use crate::architecture_tests::scanner::{
    source_files, source_violations_in, violations, Forbidden,
};

const GTK: &[Forbidden] = &[
    Forbidden::PathPrefix("gtk4"),
    Forbidden::PathPrefix("adw"),
    Forbidden::PathPrefix("glib"),
    Forbidden::PathPrefix("gio"),
];

/// One layer and everything it may import.
struct LayerRule {
    /// The layer's module, such as `crate::domain`.
    layer: &'static str,
    /// Other layers, or modules inside one such as `crate::infra::i18n`,
    /// that this layer may name.
    may_import: &'static [&'static str],
    /// GTK objects are main-thread only and need a display, so only the
    /// layers that build widgets may name the GTK crates.
    may_use_gtk: bool,
    /// What to do instead of the refused import.
    remedy: &'static str,
}

const LAYER_RULES: &[LayerRule] = &[
    // The composition root wires every layer together.
    LayerRule {
        layer: "crate::app",
        may_import: &[
            "crate::app_info",
            "crate::controller",
            "crate::domain",
            "crate::infra",
            "crate::obs",
            "crate::presentation",
            "crate::services",
            "crate::storage",
            "crate::ui",
        ],
        may_use_gtk: true,
        remedy: "The composition root may name every layer; list a new one in its row",
    },
    // Build metadata, such as the application id, is a leaf.
    LayerRule {
        layer: "crate::app_info",
        may_import: &[],
        may_use_gtk: false,
        remedy: "Keep build metadata free of application modules",
    },
    // Orchestration runs on Tokio and the blocking pool, so a GTK handle
    // here is a threading bug waiting for a caller. Results cross back as
    // `AppEvent`.
    LayerRule {
        layer: "crate::controller",
        may_import: &[
            "crate::domain",
            "crate::infra",
            "crate::obs",
            "crate::presentation",
            "crate::services",
            "crate::storage",
        ],
        may_use_gtk: false,
        remedy: "Send an `AppEvent` and let the GTK thread apply it",
    },
    // The domain is innermost: every layer may use its types and it uses
    // none of theirs, so a rule about scenes or audio is tested by calling
    // it. Protocol types stay out too; only src/obs/ names `obws`.
    LayerRule {
        layer: "crate::domain",
        may_import: &["crate::infra::error", "crate::infra::clock"],
        may_use_gtk: false,
        remedy: "Move the shared concept into the domain, or pass the value in",
    },
    // Infrastructure is a leaf every layer may use. When `i18n::init` took
    // `domain::appearance::Language`, domain and infra imported each other.
    LayerRule {
        layer: "crate::infra",
        may_import: &[],
        may_use_gtk: false,
        remedy: "Take a plain value as a parameter and let the caller convert its own type",
    },
    // The OBS adapter translates the protocol into domain types. Reaching up
    // would let the protocol layer decide application policy, and no fake
    // OBS could stand in for it without dragging that policy along.
    LayerRule {
        layer: "crate::obs",
        may_import: &["crate::domain", "crate::infra"],
        may_use_gtk: false,
        remedy: "Map to a domain type and let the controller decide what to do with it",
    },
    // Localized labels sit above the domain and below everything that shows
    // them: the controller logs them, so they cannot live in src/ui/, and
    // the domain must not depend on the active locale. `infra::error` lets
    // a label word an `AppError`.
    LayerRule {
        layer: "crate::presentation",
        may_import: &["crate::domain", "crate::infra::i18n", "crate::infra::error"],
        may_use_gtk: false,
        remedy: "Translate the domain value; let the caller decide where the text goes",
    },
    // Services are pure decisions over domain snapshots. One that reads
    // storage, calls OBS or touches the UI becomes a second orchestrator.
    LayerRule {
        layer: "crate::services",
        may_import: &["crate::domain", "crate::infra"],
        may_use_gtk: false,
        remedy: "Have the caller fetch the data and pass the snapshot in",
    },
    // Storage owns the serde shapes and the file layout and converts to
    // domain snapshots at the boundary. An import back up would make the
    // file format depend on runtime orchestration.
    LayerRule {
        layer: "crate::storage",
        may_import: &["crate::app_info", "crate::domain", "crate::infra"],
        may_use_gtk: false,
        remedy: "Take the value as a parameter instead of reaching for its owner",
    },
    // The UI reaches OBS only by dispatching an `AppCommand`; it never names
    // the adapter or the composition root that builds it.
    LayerRule {
        layer: "crate::ui",
        may_import: &[
            "crate::app_info",
            "crate::controller",
            "crate::domain",
            "crate::infra",
            "crate::presentation",
            "crate::services",
            "crate::storage",
        ],
        may_use_gtk: true,
        remedy: "Dispatch an `AppCommand` through `NavigationContext` instead",
    },
];

impl LayerRule {
    /// The layer's module name under `src/`, such as `domain`.
    fn name(&self) -> &'static str {
        self.layer
            .strip_prefix("crate::")
            .expect("a layer is a crate module")
    }

    /// Every path this layer may not name.
    fn forbidden(&self) -> Vec<Forbidden<'static>> {
        let mut forbidden: Vec<_> = LAYER_RULES
            .iter()
            .filter(|other| other.layer != self.layer)
            .map(|other| Forbidden::PathPrefixExcept {
                prefix: other.layer,
                allowed: self.may_import,
            })
            .collect();
        if !self.may_use_gtk {
            forbidden.extend_from_slice(GTK);
        }
        forbidden
    }

    /// Production lines in this layer that name a refused path. A layer is
    /// `name.rs` and the `name/` directory beside it; `Path::starts_with`
    /// matches whole components, so each needs its own scope.
    fn offenders(&self) -> Vec<String> {
        let forbidden = self.forbidden();
        let mut offenders = violations(self.name(), &forbidden, &[]);
        offenders.extend(violations(&format!("{}.rs", self.name()), &forbidden, &[]));
        offenders
    }
}

/// Each layer names only the layers its row lists.
///
/// One table holds every edge, so the rules and ADR 0001's dependency table
/// can be compared row by row, and removing an edge fails here and nowhere
/// else.
#[test]
fn layers_import_only_what_their_row_allows() {
    let offences: Vec<_> = LAYER_RULES
        .iter()
        .filter_map(|rule| {
            let offenders = rule.offenders();
            (!offenders.is_empty()).then(|| {
                format!(
                    "src/{}/ may import only {:?}{}. {}:\n{}",
                    rule.name(),
                    rule.may_import,
                    if rule.may_use_gtk { " and GTK" } else { "" },
                    rule.remedy,
                    offenders.join("\n")
                )
            })
        })
        .collect();

    assert!(offences.is_empty(), "{}", offences.join("\n\n"));
}

#[test]
fn every_top_level_module_has_one_layer_row() {
    let modules: BTreeSet<String> = source_files()
        .iter()
        .filter_map(|path| path.components().next())
        .map(|first| {
            let first = first.as_os_str().to_string_lossy();
            first.strip_suffix(".rs").unwrap_or(&first).to_owned()
        })
        .filter(|module| !matches!(module.as_str(), "lib" | "main"))
        .collect();
    let rows: Vec<_> = LAYER_RULES
        .iter()
        .map(|rule| rule.name().to_owned())
        .collect();
    let unique_rows: BTreeSet<_> = rows.iter().cloned().collect();

    assert_eq!(
        rows.len(),
        unique_rows.len(),
        "a layer has two rows: {rows:?}"
    );
    assert_eq!(
        unique_rows, modules,
        "LAYER_RULES must hold one row per top-level module under src/"
    );
}

#[test]
fn every_allowed_import_lies_in_another_layer() {
    for rule in LAYER_RULES {
        for allowed in rule.may_import {
            let owner = LAYER_RULES.iter().find(|other| {
                allowed == &other.layer || allowed.starts_with(&format!("{}::", other.layer))
            });
            assert!(
                owner.is_some_and(|owner| owner.layer != rule.layer),
                "{} lists {allowed}, which is not inside another layer",
                rule.layer
            );
        }
    }
}

/// A row spares the layers and modules it lists and refuses every other
/// layer and, without `may_use_gtk`, GTK. The row is made up, so removing
/// an edge from [`LAYER_RULES`] fails only the table test.
#[test]
fn a_row_spares_what_it_lists_and_refuses_the_rest() {
    let row = LayerRule {
        layer: "crate::presentation",
        may_import: &["crate::domain", "crate::infra::i18n"],
        may_use_gtk: false,
        remedy: "",
    };
    let forbidden = row.forbidden();
    let file = std::path::Path::new("presentation/audio.rs");
    for source in [
        "use crate::infra::i18n::LANGUAGE_LOADER;",
        "use crate::domain::audio::Level;",
        "use super::program::scene_label;",
        "use crate::presentation::program::scene_label;",
    ] {
        assert!(
            source_violations_in(file, source, &forbidden).is_empty(),
            "the row should allow {source}"
        );
    }
    for source in [
        "use crate::infra::error::AppError;",
        "use crate::storage::config::Config;",
        "use super::super::ui::window::Window;",
        "fn label(_: &gtk4::Label) {}",
        "fn label(_: &adw::Toast) {}",
    ] {
        assert!(
            !source_violations_in(file, source, &forbidden).is_empty(),
            "the row should refuse {source}"
        );
    }
}
