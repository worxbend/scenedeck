//! The Live audio list and the Mixer refresh snapshot kept in step.

use super::fixtures::{app_state, input, visible_loaded_input};
use crate::controller::event::AppEvent;
use crate::controller::state::{MixerAudioRefreshState, MixerAudioRefreshTransition};
use crate::domain::revision::Revision;
use crate::domain::workspace::source::SourceDetail;

#[test]
fn repeated_same_scene_requests_reject_old_success_and_failure_without_ending_loading() {
    let mut state = MixerAudioRefreshState::default();
    let first = state.loading("A".into());
    let latest = state.loading("A".into());
    assert!(first.id.get() < latest.id.get());
    assert!(state.success(first.clone(), vec![input("Old")]).is_stale());
    assert!(state.failure(first, "old failure".into()).is_stale());
    assert_eq!(state.requested.as_ref(), Some(&latest));
    assert_eq!(
        state.success(latest, vec![input("New")]),
        MixerAudioRefreshTransition::Success
    );
    assert_eq!(state.loaded.as_ref().unwrap().inputs[0].id, "New");
}

#[test]
fn an_exhausted_active_audio_revision_saturates_and_still_rejects_older_reads() {
    let mut state = app_state();
    state.set_current_program("A".into());
    state.active_audio_revision = Revision::new(u64::MAX);
    state.set_current_program("B".into());
    let loading = || AppEvent::ActiveAudioLoading {
        scene: Some("B".into()),
    };
    assert!(state
        .reconcile_observation(u64::MAX - 1, loading())
        .is_none());
    assert!(state.reconcile_observation(u64::MAX, loading()).is_some());
}

#[test]
fn applying_an_input_change_updates_both_places_the_input_is_held() {
    let mut state = app_state();
    state.audio_inputs = vec![input("Mic"), input("Music")];
    let request = state.set_mixer_audio_loading("Scene A".into());
    state.set_mixer_audio_success(request.clone(), vec![input("Mic"), input("Music")]);

    state.workspace.audio = vec![input("Mic"), input("Music")];
    state.workspace.detail = Some(SourceDetail {
        input: "Mic".into(),
        muted: Some(false),
        volume_db: Some(0.0),
        ..Default::default()
    });

    state.apply_input_mute("Mic", true);
    state.apply_input_volume("Mic", 0.5, -6.0);

    // The Live page's flat list...
    let live = state
        .audio_inputs
        .iter()
        .find(|candidate| candidate.id == "Mic")
        .expect("live input");
    assert!(live.muted);
    assert_eq!(f64::from(live.volume_mul), 0.5);
    assert_eq!(f64::from(live.volume_db), -6.0);

    // ...and the mixer's snapshot of the scene must agree.
    let mixed = visible_loaded_input(&state, "Scene A", "Mic");
    assert!(mixed.muted);
    assert_eq!(f64::from(mixed.volume_mul), 0.5);
    assert_eq!(f64::from(mixed.volume_db), -6.0);

    // The operating list and the open source detail hold the same input.
    let operating = state
        .workspace
        .audio
        .iter()
        .find(|candidate| candidate.id == "Mic")
        .expect("operating input");
    assert!(operating.muted);
    assert_eq!(f64::from(operating.volume_mul), 0.5);
    assert_eq!(f64::from(operating.volume_db), -6.0);
    let detail = state.workspace.detail.as_ref().expect("detail");
    assert_eq!(detail.muted, Some(true));
    assert_eq!(detail.volume_db, Some(-6.0));

    // An input the change did not name is untouched in both.
    assert!(!visible_loaded_input(&state, "Scene A", "Music").muted);
    assert!(!state
        .audio_inputs
        .iter()
        .any(|candidate| candidate.id == "Music" && candidate.muted));
    assert!(!state
        .workspace
        .audio
        .iter()
        .any(|candidate| candidate.id == "Music" && candidate.muted));
}
