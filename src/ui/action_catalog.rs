//! One observed-state catalog for operator actions and application navigation.

use std::time::Instant;

use crate::controller::state::{AppState, Page};
use crate::domain::kernel::identity::ObsUuid;
use crate::domain::workspace::operator_action::{ActionTarget, OperatorAction};
use crate::domain::workspace::resolution::{ResolutionContext, ResolvedAction};
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::LocalizedLabel;
use crate::ui::navigation::NavigationContext;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CatalogAction {
    Page(Page),
    Bookmarks,
    Reports,
    Operator(OperatorAction),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub action: CatalogAction,
    pub label: String,
    pub keywords: String,
    pub available: bool,
}

impl Entry {
    pub fn matches(&self, query: &str) -> bool {
        let haystack = format!("{} {}", self.label, self.keywords).to_lowercase();
        query
            .split_whitespace()
            .all(|word| haystack.contains(&word.to_lowercase()))
    }
}

/// Actual current state, independent of the pin's requested direction.
pub(super) fn observed_label(
    state: &AppState,
    action: &OperatorAction,
    now: Instant,
) -> Option<String> {
    action
        .observe(&state.resolution_context(now))
        .map(|observed| observed.label())
}

pub(super) fn entries(state: &AppState, now: Instant) -> Vec<Entry> {
    let context = state.resolution_context(now);
    let mut entries = navigation_entries();
    let mut add = |action: OperatorAction, keywords: String| {
        let display_name = action.target().map_or("", |target| target.name.as_str());
        entries.push(Entry {
            label: action_label(&context, &action, display_name),
            keywords,
            available: action.resolve(&context).is_some(),
            action: CatalogAction::Operator(action),
        });
    };
    for scene in context.scenes {
        if !context.is_live_switchable(&scene.id) {
            continue;
        }
        add(
            OperatorAction::Scene {
                target: ActionTarget {
                    name: scene.id.to_string(),
                    uuid: scene.uuid.clone().and_then(ObsUuid::new),
                },
            },
            (state.registry.scenes.get(scene.id.as_str()))
                .map(|metadata| metadata.tags.join(" "))
                .unwrap_or_default(),
        );
    }
    add(OperatorAction::SaveReplay, String::new());
    for target in context.inputs.iter().map(|input| &input.target) {
        add(
            OperatorAction::OpenSource {
                target: target.clone(),
            },
            String::new(),
        );
        if let Some(muted) = context.observed_mute(target) {
            add(
                OperatorAction::SetMuted {
                    target: target.clone(),
                    muted: !muted,
                },
                String::new(),
            );
        }
        let Some(observed) = context.observation(target) else {
            continue;
        };
        if observed.media_status().is_some() {
            add(
                OperatorAction::RestartMedia {
                    target: target.clone(),
                },
                String::new(),
            );
        }
        for filter in observed.observed_filters() {
            add(
                OperatorAction::SetFilterEnabled {
                    target: target.clone(),
                    filter: filter.name.clone(),
                    enabled: !filter.enabled,
                },
                String::new(),
            );
        }
    }
    entries
}

/// The pages and dialogs the palette opens, available offline too.
fn navigation_entries() -> Vec<Entry> {
    let pages = Page::ALL.into_iter().map(|page| {
        let label = fl!(LANGUAGE_LOADER, "palette-open-page", page = page.title());
        (CatalogAction::Page(page), label)
    });
    let dialogs = [
        (
            CatalogAction::Bookmarks,
            fl!(LANGUAGE_LOADER, "bookmarks-title"),
        ),
        (
            CatalogAction::Reports,
            fl!(LANGUAGE_LOADER, "reports-title"),
        ),
    ];
    pages
        .chain(dialogs)
        .map(|(action, label)| Entry {
            action,
            label,
            keywords: String::new(),
            available: true,
        })
        .collect()
}

/// Configure explicit states even when the input/filter already has that state.
pub(super) fn binding_entries(state: &AppState, now: Instant) -> Vec<Entry> {
    let context = state.resolution_context(now);
    let mut choices: Vec<_> = entries(state, now)
        .into_iter()
        .filter(|entry| matches!(entry.action, CatalogAction::Operator(_)))
        .collect();
    for entry in choices.clone() {
        let toggle = match &entry.action {
            CatalogAction::Operator(OperatorAction::SetMuted { target, .. }) => {
                Some(OperatorAction::ToggleMuted {
                    target: target.clone(),
                })
            }
            CatalogAction::Operator(OperatorAction::SetFilterEnabled {
                target, filter, ..
            }) => Some(OperatorAction::ToggleFilter {
                target: target.clone(),
                filter: filter.clone(),
            }),
            _ => None,
        };
        if let Some(toggle) = toggle {
            choices.push(operator_entry(&context, &toggle));
        }
        let opposite = match entry.action {
            CatalogAction::Operator(OperatorAction::SetMuted { target, muted }) => {
                Some(OperatorAction::SetMuted {
                    target,
                    muted: !muted,
                })
            }
            CatalogAction::Operator(OperatorAction::SetFilterEnabled {
                target,
                filter,
                enabled,
            }) => Some(OperatorAction::SetFilterEnabled {
                target,
                filter,
                enabled: !enabled,
            }),
            _ => None,
        };
        if let Some(action) = opposite {
            choices.push(operator_entry(&context, &action));
        }
    }
    choices
}

/// Resolve the current display name while retaining the saved identity/intent.
pub(super) fn binding_entry(state: &AppState, action: &OperatorAction, now: Instant) -> Entry {
    operator_entry(&state.resolution_context(now), action)
}

fn operator_entry(context: &ResolutionContext<'_>, action: &OperatorAction) -> Entry {
    Entry {
        action: CatalogAction::Operator(action.clone()),
        label: action_label(context, action, &current_display_name(context, action)),
        keywords: String::new(),
        available: action.resolve(context).is_some(),
    }
}

/// The name OBS reports now for the action's target, or the saved name while
/// the target does not resolve to exactly one object.
fn current_display_name(context: &ResolutionContext<'_>, action: &OperatorAction) -> String {
    let Some(target) = action.target() else {
        return String::new();
    };
    let names: Vec<&str> = if matches!(action, OperatorAction::Scene { .. }) {
        (context.scenes.iter())
            .filter(|scene| target.matches(&scene.id, scene.uuid.as_deref()))
            .map(|scene| scene.id.as_str())
            .collect()
    } else {
        (context.inputs.iter().map(|input| &input.target))
            .filter(|input| target.matches(&input.name, input.uuid.as_deref()))
            .map(|input| input.name.as_str())
            .collect()
    };
    match names.as_slice() {
        [name] => (*name).to_owned(),
        _ => target.name.clone(),
    }
}

/// One wording for the palette and the binding editor. `display_name` names
/// the action's target; saving the replay has none and ignores it.
fn action_label(
    context: &ResolutionContext<'_>,
    action: &OperatorAction,
    display_name: &str,
) -> String {
    match action {
        OperatorAction::Scene { .. } if context.studio_mode == Some(true) => {
            fl!(LANGUAGE_LOADER, "palette-stage-scene", name = display_name)
        }
        OperatorAction::Scene { .. } => {
            fl!(LANGUAGE_LOADER, "palette-switch-scene", name = display_name)
        }
        OperatorAction::OpenSource { .. } => {
            fl!(LANGUAGE_LOADER, "palette-open-source", name = display_name)
        }
        OperatorAction::SetMuted { muted: false, .. } => {
            fl!(LANGUAGE_LOADER, "palette-unmute", name = display_name)
        }
        OperatorAction::SetMuted { muted: true, .. } => {
            fl!(LANGUAGE_LOADER, "audio-source-mute", source = display_name)
        }
        OperatorAction::ToggleMuted { .. } => {
            fl!(LANGUAGE_LOADER, "quick-toggle-mute", name = display_name)
        }
        OperatorAction::ToggleFilter { filter, .. } => fl!(
            LANGUAGE_LOADER,
            "quick-toggle-filter",
            name = display_name,
            filter = filter.as_str()
        ),
        OperatorAction::SaveReplay => fl!(LANGUAGE_LOADER, "control-replay-save"),
        OperatorAction::RestartMedia { .. } => {
            fl!(LANGUAGE_LOADER, "palette-restart", name = display_name)
        }
        OperatorAction::SetFilterEnabled {
            filter,
            enabled: true,
            ..
        } => fl!(
            LANGUAGE_LOADER,
            "palette-enable-filter",
            name = display_name,
            filter = filter.as_str()
        ),
        OperatorAction::SetFilterEnabled {
            filter,
            enabled: false,
            ..
        } => fl!(
            LANGUAGE_LOADER,
            "palette-disable-filter",
            name = display_name,
            filter = filter.as_str()
        ),
    }
}

/// Return whether an action was admitted, never whether OBS completed it.
pub(super) fn execute(nav: &NavigationContext, action: &CatalogAction) -> bool {
    match action {
        CatalogAction::Page(page) => {
            nav.switch_to_page(*page);
            true
        }
        CatalogAction::Bookmarks => show_dialog(nav, super::bookmarks::show),
        CatalogAction::Reports => show_dialog(nav, super::session_reports::show),
        CatalogAction::Operator(action) => execute_operator(nav, action),
    }
}

fn show_dialog(nav: &NavigationContext, show: fn(&gtk4::Window, &NavigationContext)) -> bool {
    let Some(parent) = nav.parent_window() else {
        return false;
    };
    show(&parent, nav);
    true
}

fn execute_operator(nav: &NavigationContext, action: &OperatorAction) -> bool {
    if !nav.is_current() || !nav.registry_is_current() {
        return false;
    }
    let resolved = nav.read(|state| action.resolve(&state.resolution_context(Instant::now())));
    match resolved {
        Some(ResolvedAction::Control(control)) => {
            let uuid = action
                .target()
                .and_then(|target| target.uuid.clone())
                .map(String::from);
            crate::ui::workspace::act_identified(nav, control, uuid);
        }
        Some(ResolvedAction::OpenSource(input)) => {
            nav.switch_to_page(Page::Sources);
            crate::ui::workspace::inspect_input(nav, Some(input));
        }
        None => return false,
    }
    true
}

#[cfg(test)]
pub(super) mod tests;
