//! Scene inventory and the current scene transition.

use obws::responses::scenes::Scenes;
use obws::responses::transitions::CurrentSceneTransition;

use crate::domain::kernel::identity::ObsUuid;
use crate::domain::program::scene::{Scene, SceneInventory};
use crate::domain::program::studio::{CurrentTransition, TransitionDuration};

/// Convert the `GetSceneList` response into a domain `SceneInventory`.
///
/// OBS returns scenes in reverse order (highest index = first in the UI switcher),
/// so we reverse the list here to match the user's scene switcher order.
pub(in crate::obs) fn map_scenes(resp: Scenes) -> SceneInventory {
    let current_id = resp.current_program_scene.map(|s| s.name.into());

    let scenes = resp
        .scenes
        .iter()
        .rev()
        .map(|s| Scene {
            uuid: ObsUuid::parse(s.id.uuid.to_string()),
            id: s.id.name.as_str().into(),
        })
        .collect();

    SceneInventory {
        scenes,
        current_id,
        previous_id: None,
    }
}

/// Convert the `GetCurrentSceneTransition` response. A fixed transition has
/// no duration to edit, and a duration outside the range SceneDeck can set
/// reads as the nearest one it can.
pub(in crate::obs) fn map_current_transition(
    transition: CurrentSceneTransition,
) -> CurrentTransition {
    let duration = transition
        .duration
        .filter(|_| !transition.fixed)
        .and_then(|duration| i64::try_from(duration.whole_milliseconds()).ok())
        .map(TransitionDuration::clamped);
    CurrentTransition {
        name: transition.id.name.into(),
        duration,
    }
}
