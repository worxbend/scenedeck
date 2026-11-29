//! One observed-state catalog for operator actions and application navigation.

use crate::controller::state::{AppState, Page, RegistryStatus};
use crate::domain::capabilities::ObsCapability;
use crate::domain::connection::status::ObsStatus;
use crate::domain::kernel::identity::{self, InputName, ObsUuid, SceneName};
use crate::domain::workspace::operator_action::{ActionTarget, OperatorAction};
use crate::domain::{
    audio::command::AudioCommand,
    control::ControlAction,
    outputs::command::OutputCommand,
    program::command::ProgramCommand,
    workspace::command::{MediaAction, SourceCommand},
};
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::LocalizedLabel;
use crate::ui::navigation::NavigationContext;
use i18n_embed_fl::fl;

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

fn inputs(state: &AppState) -> Vec<ActionTarget> {
    state
        .workspace
        .input_catalog
        .as_ref()
        .and_then(|result| result.as_ref().ok())
        .map(|inventory| inventory.iter().map(|input| input.target.clone()).collect())
        .unwrap_or_default()
}

fn observed_input<'a>(
    state: &'a AppState,
    target: &ActionTarget,
) -> Option<&'a crate::domain::workspace::operator_input::InputObservation> {
    state
        .workspace
        .operator_inputs
        .iter()
        .find(|input| target.matches(&input.target.name, input.target.uuid.as_deref()))
}

fn observed_mute(state: &AppState, target: &ActionTarget) -> Option<bool> {
    state
        .workspace
        .audio
        .iter()
        .find(|audio| target.matches(&audio.id, audio.uuid.as_deref()))
        .map(|audio| audio.muted)
}

/// Actual current state, independent of the pin's requested direction.
pub(super) fn observed_label(state: &AppState, action: &OperatorAction) -> Option<String> {
    if !matches!(state.obs_status, ObsStatus::Connected { .. })
        || !state.workspace.can_control()
        || state.workflow_scope().collection.is_empty()
        || state.show_registry.status != RegistryStatus::Ready
    {
        return None;
    }
    match action {
        OperatorAction::SaveReplay => Some(if state.workspace.snapshot.as_ref()?.replay_active? {
            fl!(LANGUAGE_LOADER, "output-state-active")
        } else {
            fl!(LANGUAGE_LOADER, "output-state-inactive")
        }),
        OperatorAction::Scene { target } => {
            let scene = identity::resolve(&state.scene_inventory.scenes, target).unique()?;
            let studio = &state.workspace.snapshot.as_ref()?.studio;
            Some(if studio.program.as_deref() == Some(&scene.id) {
                fl!(LANGUAGE_LOADER, "scene-card-program-label")
            } else if studio.preview.as_deref() == Some(&scene.id) {
                fl!(LANGUAGE_LOADER, "scene-card-preview-label")
            } else {
                fl!(LANGUAGE_LOADER, "quick-ready")
            })
        }
        source_action => observed_source_label(state, source_action),
    }
}

fn observed_source_label(state: &AppState, action: &OperatorAction) -> Option<String> {
    let inventory = state.workspace.input_catalog.as_ref()?.as_ref().ok()?;
    let input =
        crate::domain::workspace::operator_input::resolve_input(inventory, action.target()?)?;
    match action {
        OperatorAction::OpenSource { .. } => Some(fl!(LANGUAGE_LOADER, "quick-ready")),
        OperatorAction::SetMuted { .. } | OperatorAction::ToggleMuted { .. } => {
            Some(if observed_mute(state, &input.target)? {
                fl!(LANGUAGE_LOADER, "quick-muted")
            } else {
                fl!(LANGUAGE_LOADER, "quick-unmuted")
            })
        }
        OperatorAction::RestartMedia { .. } => Some(
            observed_input(state, &input.target)?
                .media
                .as_ref()?
                .as_ref()
                .ok()?
                .state
                .label(),
        ),
        OperatorAction::SetFilterEnabled { filter, .. }
        | OperatorAction::ToggleFilter { filter, .. } => {
            let enabled = observed_input(state, &input.target)?
                .filters
                .as_ref()?
                .as_ref()
                .ok()?
                .iter()
                .find(|value| &value.name == filter)?
                .enabled;
            Some(if enabled {
                fl!(LANGUAGE_LOADER, "quick-filter-enabled")
            } else {
                fl!(LANGUAGE_LOADER, "quick-filter-disabled")
            })
        }
        OperatorAction::Scene { .. } | OperatorAction::SaveReplay => None,
    }
}

#[derive(Debug, PartialEq)]
enum Resolved {
    Control(ControlAction),
    OpenSource(InputName),
}

/// Re-evaluate identity, capability, scope readiness and freshness together.
fn resolve(state: &AppState, action: &OperatorAction) -> Option<Resolved> {
    resolve_with_inputs(state, action, &inputs(state))
}

fn resolve_with_inputs(
    state: &AppState,
    action: &OperatorAction,
    targets: &[ActionTarget],
) -> Option<Resolved> {
    if !matches!(state.obs_status, ObsStatus::Connected { .. })
        || state.workflow_scope().collection.is_empty()
    {
        return None;
    }
    let supports = |capability| state.capabilities.contains(capability);
    if let OperatorAction::Scene { target } = action {
        if state.show_registry.status != RegistryStatus::Ready {
            return None;
        }
        let scene = identity::resolve(&state.scene_inventory.scenes, target).unique()?;
        if !state
            .registry
            .scenes
            .get(scene.id.as_str())?
            .role?
            .is_live_switchable()
        {
            return None;
        }
        let action = state.workspace.scene_action(&scene.id)?;
        let capability = match action {
            ControlAction::Program(ProgramCommand::ActivateScene {
                studio_enabled: true,
                ..
            }) => ObsCapability::SetCurrentPreviewScene,
            _ => ObsCapability::SetCurrentProgramScene,
        };
        return supports(capability).then_some(Resolved::Control(action));
    }
    if !state.workspace.can_control() {
        return None;
    }
    if *action == OperatorAction::SaveReplay {
        return (state.workspace.snapshot.as_ref()?.replay_active == Some(true)
            && supports(ObsCapability::SaveReplayBuffer))
        .then_some(Resolved::Control(ControlAction::Output(
            OutputCommand::SaveReplay,
        )));
    }
    let input = identity::resolve(targets, action.target()?).unique()?;
    let name = InputName::from(input.name.as_str());
    if matches!(action, OperatorAction::OpenSource { .. }) {
        return Some(Resolved::OpenSource(name));
    }
    let observed = observed_input(state, input);
    let control = match action {
        OperatorAction::SetMuted { muted, .. } if supports(ObsCapability::SetInputMute) => {
            observed_mute(state, input)?;
            ControlAction::Audio(AudioCommand::Mute {
                input: name,
                muted: *muted,
            })
        }
        OperatorAction::ToggleMuted { .. } if supports(ObsCapability::SetInputMute) => {
            ControlAction::Audio(AudioCommand::Mute {
                input: name,
                muted: !observed_mute(state, input)?,
            })
        }
        OperatorAction::ToggleFilter { filter, .. }
            if supports(ObsCapability::SetSourceFilterEnabled) =>
        {
            ControlAction::Source(SourceCommand::SetFilterEnabled {
                input: name,
                filter: filter.clone(),
                enabled: !observed?
                    .filters
                    .as_ref()?
                    .as_ref()
                    .ok()?
                    .iter()
                    .find(|observed| observed.name == *filter)?
                    .enabled,
            })
        }
        OperatorAction::RestartMedia { .. } if supports(ObsCapability::TriggerMediaInputAction) => {
            observed?.media.as_ref()?.as_ref().ok()?;
            ControlAction::Source(SourceCommand::Media {
                input: name,
                action: MediaAction::Restart,
            })
        }
        OperatorAction::SetFilterEnabled {
            filter, enabled, ..
        } if supports(ObsCapability::SetSourceFilterEnabled) => {
            observed?
                .filters
                .as_ref()?
                .as_ref()
                .ok()?
                .iter()
                .find(|observed| observed.name == *filter)?;
            ControlAction::Source(SourceCommand::SetFilterEnabled {
                input: name,
                filter: filter.clone(),
                enabled: *enabled,
            })
        }
        _ => return None,
    };
    Some(Resolved::Control(control))
}

pub(super) fn entries(state: &AppState) -> Vec<Entry> {
    let targets = inputs(state);
    let mut entries: Vec<_> = Page::ALL
        .into_iter()
        .map(|page| Entry {
            action: CatalogAction::Page(page),
            label: fl!(LANGUAGE_LOADER, "palette-open-page", page = page.title()),
            keywords: String::new(),
            available: true,
        })
        .collect();
    entries.push(Entry {
        action: CatalogAction::Bookmarks,
        label: fl!(LANGUAGE_LOADER, "bookmarks-title"),
        keywords: String::new(),
        available: true,
    });
    entries.push(Entry {
        action: CatalogAction::Reports,
        label: fl!(LANGUAGE_LOADER, "reports-title"),
        keywords: String::new(),
        available: true,
    });
    let mut add = |action: OperatorAction, keywords: String| {
        let display_name = action.target().map_or("", |target| target.name.as_str());
        let label = action_label(state, &action, display_name);
        let available = resolve_with_inputs(state, &action, &targets).is_some();
        entries.push(Entry {
            action: CatalogAction::Operator(action),
            label,
            keywords,
            available,
        });
    };
    for scene in &state.scene_inventory.scenes {
        let metadata = state.registry.scenes.get(scene.id.as_str());
        if !metadata
            .and_then(|m| m.role)
            .is_some_and(|role| role.is_live_switchable())
        {
            continue;
        }
        add(
            OperatorAction::Scene {
                target: ActionTarget {
                    name: scene.id.to_string(),
                    uuid: scene.uuid.clone().and_then(ObsUuid::new),
                },
            },
            metadata.map(|m| m.tags.join(" ")).unwrap_or_default(),
        );
    }
    add(OperatorAction::SaveReplay, String::new());
    for target in &targets {
        add(
            OperatorAction::OpenSource {
                target: target.clone(),
            },
            String::new(),
        );
        if let Some(muted) = observed_mute(state, target) {
            add(
                OperatorAction::SetMuted {
                    target: target.clone(),
                    muted: !muted,
                },
                String::new(),
            );
        }
        let Some(observed) = observed_input(state, target) else {
            continue;
        };
        if observed.media.as_ref().is_some_and(Result::is_ok) {
            add(
                OperatorAction::RestartMedia {
                    target: target.clone(),
                },
                String::new(),
            );
        }
        for filter in observed
            .filters
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .into_iter()
            .flatten()
        {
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

/// Configure explicit states even when the input/filter already has that state.
pub(super) fn binding_entries(state: &AppState) -> Vec<Entry> {
    let mut choices: Vec<_> = entries(state)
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
            choices.push(binding_entry(state, &toggle));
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
            choices.push(binding_entry(state, &action));
        }
    }
    choices
}

/// Resolve the current display name while retaining the saved identity/intent.
pub(super) fn binding_entry(state: &AppState, action: &OperatorAction) -> Entry {
    Entry {
        action: CatalogAction::Operator(action.clone()),
        label: action_label(state, action, &current_display_name(state, action)),
        keywords: String::new(),
        available: resolve(state, action).is_some(),
    }
}

/// The name OBS reports now for the action's target, or the saved name while
/// the target does not resolve to exactly one object.
fn current_display_name(state: &AppState, action: &OperatorAction) -> String {
    let Some(target) = action.target() else {
        return String::new();
    };
    let names: Vec<String> = if matches!(action, OperatorAction::Scene { .. }) {
        state
            .scene_inventory
            .scenes
            .iter()
            .filter(|scene| target.matches(&scene.id, scene.uuid.as_deref()))
            .map(|scene| scene.id.to_string())
            .collect()
    } else {
        inputs(state)
            .into_iter()
            .filter(|input| target.matches(&input.name, input.uuid.as_deref()))
            .map(|input| input.name)
            .collect()
    };
    match names.as_slice() {
        [name] => name.clone(),
        _ => target.name.clone(),
    }
}

/// One wording for the palette and the binding editor. `display_name` names
/// the action's target; saving the replay has none and ignores it.
fn action_label(state: &AppState, action: &OperatorAction, display_name: &str) -> String {
    match action {
        OperatorAction::Scene { .. } => {
            let stages = matches!(
                state.workspace.scene_action(&SceneName::from(display_name)),
                Some(ControlAction::Program(ProgramCommand::ActivateScene {
                    studio_enabled: true,
                    ..
                }))
            );
            if stages {
                fl!(LANGUAGE_LOADER, "palette-stage-scene", name = display_name)
            } else {
                fl!(LANGUAGE_LOADER, "palette-switch-scene", name = display_name)
            }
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
    let resolved = resolve(&nav.state.borrow(), action);
    match resolved {
        Some(Resolved::Control(control)) => {
            let uuid = action
                .target()
                .and_then(|target| target.uuid.clone())
                .map(String::from);
            crate::ui::workspace::act_identified(nav, control, uuid);
        }
        Some(Resolved::OpenSource(input)) => {
            nav.switch_to_page(Page::Sources);
            crate::ui::workspace::inspect_input(nav, Some(input));
        }
        None => return false,
    }
    true
}

#[cfg(test)]
pub(super) mod tests;
