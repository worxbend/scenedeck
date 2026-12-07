//! Operator actions resolved against the operating view's current observations.
//!
//! A pin, a shortcut or a palette entry stores an intention. Each time it is
//! offered or run, the intention is checked again against identity,
//! capability, scope readiness and freshness, and its target's current state
//! is read back regardless of the direction the action asks for.

use std::collections::HashMap;

use crate::domain::audio::{command::AudioCommand, input::AudioInput};
use crate::domain::connection::capabilities::{ObsCapabilities, ObsCapability};
use crate::domain::control::ControlAction;
use crate::domain::kernel::identity::{self, ActionTarget, InputName, SceneName};
use crate::domain::outputs::command::OutputCommand;
use crate::domain::program::{command::ProgramCommand, role::SceneRole, scene::Scene};
use crate::domain::workspace::command::{MediaAction, SourceCommand};
use crate::domain::workspace::operator_action::OperatorAction;
use crate::domain::workspace::operator_input::{resolve_input, InputIdentity, InputObservation};
use crate::domain::workspace::source::{ControlSnapshot, FilterName, MediaState};

/// How far the operating view is bound: first to a scene collection of the
/// connected session, then to the show curation for that collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Readiness {
    /// OBS is not connected, or no scene collection scopes the workflow yet.
    Loading,
    /// A connected session names its scene collection; the show curation for
    /// it has not loaded.
    CollectionReady,
    /// The show curation for the connected collection has loaded too.
    Ready,
}

impl Readiness {
    /// A connected session names its scene collection, whether or not the
    /// show curation has loaded.
    pub(crate) fn has_collection(self) -> bool {
        self != Self::Loading
    }
}

/// What the operating view knows now, as domain values.
pub(crate) struct ResolutionContext<'a> {
    pub(crate) readiness: Readiness,
    /// The operating view's observation is fresh, with no read or write
    /// outstanding.
    pub(crate) observation_current: bool,
    /// Whether a scene switch stages to Preview, while the scene-control
    /// observation can be trusted.
    pub(crate) studio_mode: Option<bool>,
    pub(crate) capabilities: ObsCapabilities,
    pub(crate) scenes: &'a [Scene],
    /// The curated role of each scene, by current scene name.
    pub(crate) scene_roles: HashMap<&'a str, SceneRole>,
    pub(crate) snapshot: Option<&'a ControlSnapshot>,
    /// The complete input inventory; empty while it is unread or failed.
    pub(crate) inputs: &'a [InputIdentity],
    pub(crate) audio: &'a [AudioInput],
    /// The targeted media and filter reads.
    pub(crate) observations: &'a [InputObservation],
}

impl<'a> ResolutionContext<'a> {
    /// Whether the scene called `scene` is curated for live switching.
    pub(crate) fn is_live_switchable(&self, scene: &str) -> bool {
        self.scene_roles
            .get(scene)
            .is_some_and(|role| role.is_live_switchable())
    }

    /// The observed mute of the input `target` names.
    pub(crate) fn observed_mute(&self, target: &ActionTarget) -> Option<bool> {
        self.audio
            .iter()
            .find(|audio| target.matches(&audio.id, audio.uuid.as_deref()))
            .map(|audio| audio.muted)
    }

    /// The targeted media and filter reads of the input `target` names.
    pub(crate) fn observation(&self, target: &ActionTarget) -> Option<&'a InputObservation> {
        self.observations
            .iter()
            .find(|input| target.matches(&input.target.name, input.target.uuid.as_deref()))
    }
}

/// What an admitted operator action does now.
#[derive(Debug, PartialEq)]
pub(crate) enum ResolvedAction {
    /// Send this control to OBS.
    Control(ControlAction),
    /// Show this input on the Sources page.
    OpenSource(InputName),
}

/// What an action's target is doing now, whatever the action asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ObservedActionState {
    ReplayActive,
    ReplayInactive,
    OnProgram,
    OnPreview,
    /// The target resolves and reports no state of its own.
    Ready,
    Muted,
    Unmuted,
    Media(MediaState),
    FilterEnabled,
    FilterDisabled,
}

impl OperatorAction {
    /// Re-evaluate identity, capability, scope readiness and freshness
    /// together; `None` means the action may not run now.
    pub(crate) fn resolve(&self, context: &ResolutionContext<'_>) -> Option<ResolvedAction> {
        Some(self.plan(context)?.build())
    }

    /// Whether [`Self::resolve`] would admit this action, without building it.
    pub(crate) fn available(&self, context: &ResolutionContext<'_>) -> bool {
        self.plan(context).is_some()
    }

    fn plan<'a>(&'a self, context: &ResolutionContext<'a>) -> Option<ActionPlan<'a>> {
        if !context.readiness.has_collection() {
            return None;
        }
        match self {
            Self::Scene { target } => scene_plan(context, target),
            _ if !context.observation_current => None,
            Self::SaveReplay => replay_ready(context).then_some(ActionPlan::SaveReplay),
            source_action => source_plan(context, source_action),
        }
    }

    /// The target's actual current state, independent of the requested
    /// direction; `None` while it cannot be trusted.
    pub(crate) fn observe(&self, context: &ResolutionContext<'_>) -> Option<ObservedActionState> {
        if !(context.readiness == Readiness::Ready && context.observation_current) {
            return None;
        }
        match self {
            Self::SaveReplay => Some(if context.snapshot?.replay_active? {
                ObservedActionState::ReplayActive
            } else {
                ObservedActionState::ReplayInactive
            }),
            Self::Scene { target } => observe_scene(context, target),
            source_action => observe_source(context, source_action),
        }
    }
}

/// Admitted action before any owned name or control is built.
enum ActionPlan<'a> {
    ActivateScene {
        scene: &'a SceneName,
        studio_enabled: bool,
    },
    SaveReplay,
    OpenSource(&'a str),
    Mute {
        name: &'a str,
        muted: bool,
    },
    Filter {
        name: &'a str,
        filter: &'a FilterName,
        enabled: bool,
    },
    RestartMedia(&'a str),
}

impl ActionPlan<'_> {
    fn build(self) -> ResolvedAction {
        match self {
            Self::ActivateScene {
                scene,
                studio_enabled,
            } => ResolvedAction::Control(ControlAction::Program(ProgramCommand::ActivateScene {
                scene: scene.clone(),
                studio_enabled,
            })),
            Self::SaveReplay => {
                ResolvedAction::Control(ControlAction::Output(OutputCommand::SaveReplay))
            }
            Self::OpenSource(name) => ResolvedAction::OpenSource(InputName::from(name)),
            Self::Mute { name, muted } => {
                ResolvedAction::Control(ControlAction::Audio(AudioCommand::Mute {
                    input: InputName::from(name),
                    muted,
                }))
            }
            Self::Filter {
                name,
                filter,
                enabled,
            } => {
                ResolvedAction::Control(set_filter_enabled(InputName::from(name), filter, enabled))
            }
            Self::RestartMedia(name) => {
                ResolvedAction::Control(ControlAction::Source(SourceCommand::Media {
                    input: InputName::from(name),
                    action: MediaAction::Restart,
                }))
            }
        }
    }
}

fn scene_plan<'a>(
    context: &ResolutionContext<'a>,
    target: &ActionTarget,
) -> Option<ActionPlan<'a>> {
    if context.readiness != Readiness::Ready {
        return None;
    }
    let scene = identity::resolve(context.scenes, target).unique()?;
    if !context.is_live_switchable(&scene.id) {
        return None;
    }
    let studio_enabled = context.studio_mode?;
    let capability = if studio_enabled {
        ObsCapability::SetCurrentPreviewScene
    } else {
        ObsCapability::SetCurrentProgramScene
    };
    context
        .capabilities
        .contains(capability)
        .then_some(ActionPlan::ActivateScene {
            scene: &scene.id,
            studio_enabled,
        })
}

fn replay_ready(context: &ResolutionContext<'_>) -> bool {
    context
        .snapshot
        .is_some_and(|snapshot| snapshot.replay_active == Some(true))
        && context
            .capabilities
            .contains(ObsCapability::SaveReplayBuffer)
}

fn source_plan<'a>(
    context: &ResolutionContext<'a>,
    action: &'a OperatorAction,
) -> Option<ActionPlan<'a>> {
    let input = &resolve_input(context.inputs, action.target()?)?.target;
    if matches!(action, OperatorAction::OpenSource { .. }) {
        return Some(ActionPlan::OpenSource(input.name.as_str()));
    }
    source_plan_control(context, action, input)
}

/// The admitted source control. A toggle reads its direction from the
/// observation; an explicit value only needs one. Names stay borrowed.
fn source_plan_control<'a>(
    context: &ResolutionContext<'_>,
    action: &'a OperatorAction,
    input: &'a ActionTarget,
) -> Option<ActionPlan<'a>> {
    let supports = |capability| context.capabilities.contains(capability);
    let filter_enabled =
        |filter: &FilterName| Some(context.observation(input)?.filter(filter)?.enabled);
    let name = input.name.as_str();
    match action {
        OperatorAction::SetMuted { muted, .. } => {
            if !supports(ObsCapability::SetInputMute) {
                return None;
            }
            context.observed_mute(input)?;
            Some(ActionPlan::Mute {
                name,
                muted: *muted,
            })
        }
        OperatorAction::ToggleMuted { .. } => {
            if !supports(ObsCapability::SetInputMute) {
                return None;
            }
            Some(ActionPlan::Mute {
                name,
                muted: !context.observed_mute(input)?,
            })
        }
        OperatorAction::SetFilterEnabled {
            filter, enabled, ..
        } => {
            if !supports(ObsCapability::SetSourceFilterEnabled) {
                return None;
            }
            filter_enabled(filter)?;
            Some(ActionPlan::Filter {
                name,
                filter,
                enabled: *enabled,
            })
        }
        OperatorAction::ToggleFilter { filter, .. } => {
            if !supports(ObsCapability::SetSourceFilterEnabled) {
                return None;
            }
            Some(ActionPlan::Filter {
                name,
                filter,
                enabled: !filter_enabled(filter)?,
            })
        }
        OperatorAction::RestartMedia { .. } => {
            if !supports(ObsCapability::TriggerMediaInputAction) {
                return None;
            }
            context.observation(input)?.media_status()?;
            Some(ActionPlan::RestartMedia(name))
        }
        OperatorAction::Scene { .. }
        | OperatorAction::OpenSource { .. }
        | OperatorAction::SaveReplay => None,
    }
}

fn set_filter_enabled(input: InputName, filter: &FilterName, enabled: bool) -> ControlAction {
    ControlAction::Source(SourceCommand::SetFilterEnabled {
        input,
        filter: filter.clone(),
        enabled,
    })
}

fn observe_scene(
    context: &ResolutionContext<'_>,
    target: &ActionTarget,
) -> Option<ObservedActionState> {
    let scene = identity::resolve(context.scenes, target).unique()?;
    let studio = &context.snapshot?.studio;
    Some(if studio.program.as_ref() == Some(&scene.id) {
        ObservedActionState::OnProgram
    } else if studio.mode.preview() == Some(&scene.id) {
        ObservedActionState::OnPreview
    } else {
        ObservedActionState::Ready
    })
}

fn observe_source(
    context: &ResolutionContext<'_>,
    action: &OperatorAction,
) -> Option<ObservedActionState> {
    let input = &resolve_input(context.inputs, action.target()?)?.target;
    match action {
        OperatorAction::OpenSource { .. } => Some(ObservedActionState::Ready),
        OperatorAction::SetMuted { .. } | OperatorAction::ToggleMuted { .. } => {
            Some(if context.observed_mute(input)? {
                ObservedActionState::Muted
            } else {
                ObservedActionState::Unmuted
            })
        }
        OperatorAction::RestartMedia { .. } => Some(ObservedActionState::Media(
            context.observation(input)?.media_status()?.state,
        )),
        OperatorAction::SetFilterEnabled { filter, .. }
        | OperatorAction::ToggleFilter { filter, .. } => {
            Some(if context.observation(input)?.filter(filter)?.enabled {
                ObservedActionState::FilterEnabled
            } else {
                ObservedActionState::FilterDisabled
            })
        }
        OperatorAction::Scene { .. } | OperatorAction::SaveReplay => None,
    }
}

#[cfg(test)]
mod tests;
