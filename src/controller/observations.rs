//! Merge transport echoes over reads started before them, including bootstrap.
use crate::domain::outputs::output::OutputKind;
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use std::collections::BTreeMap;

use super::event::AppEvent;
use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::input::{AudioInput, InputGain, InputPatch};
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::revision::Revision;

const MAX_ECHO_INPUTS: usize = 4096;

#[derive(Debug, Clone, Default)]
struct InputEcho {
    muted: Option<(Revision, bool)>,
    volume: Option<(Revision, InputGain)>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Observations {
    inputs: BTreeMap<InputName, InputEcho>,
    discarded_before: Revision,
    program: Option<(Revision, SceneName)>,
    stream_revision: Revision,
    record_revision: Revision,
}

impl Observations {
    pub(crate) fn merge_workspace_audio(
        &self,
        observed: &mut crate::domain::workspace::request::WorkspaceObservation,
    ) {
        let revision = observed.audio_revision;
        if revision < self.discarded_before {
            observed.audio.clear();
            if let Some(detail) = &mut observed.detail {
                detail.muted = None;
                detail.volume_db = None;
            }
            observed.warnings.push(
                crate::domain::workspace::source::InventoryReadWarning::ReadFailed {
                    detail: fl!(LANGUAGE_LOADER, "controller-audio-changed"),
                },
            );
            return;
        }
        self.merge(revision, &mut observed.audio);
        if let Some(detail) = &mut observed.detail {
            if let Some(echo) = self.inputs.get(&detail.input) {
                if let Some((_, muted)) = echo.muted.filter(|(at, _)| *at > revision) {
                    if detail.muted.is_some() {
                        detail.apply_patch(InputPatch::mute(muted));
                    }
                }
                if let Some((_, gain)) = echo.volume.filter(|(at, _)| *at > revision) {
                    if detail.volume_db.is_some() {
                        detail.apply_patch(InputPatch::gain(gain.mul, gain.db));
                    }
                }
            }
        }
    }

    pub(crate) fn reconcile(
        &mut self,
        revision: Revision,
        mut event: AppEvent,
    ) -> Option<AppEvent> {
        match &mut event {
            AppEvent::OutputStatusUpdated(OutputKind::Stream, _, _) => {
                if revision < self.stream_revision {
                    return None;
                }
                self.stream_revision = revision;
            }
            AppEvent::OutputStatusUpdated(OutputKind::Record, _, _) => {
                if revision < self.record_revision {
                    return None;
                }
                self.record_revision = revision;
            }
            AppEvent::CurrentSceneChanged(scene) => self.program = Some((revision, scene.clone())),
            AppEvent::SceneInventoryUpdated(inventory) => {
                if let Some((echo_revision, scene)) = &self.program {
                    if *echo_revision > revision {
                        inventory.current_id = Some(scene.clone());
                    }
                }
            }
            AppEvent::InputMuteChanged { input, muted } => {
                self.admit(input, revision).muted = Some((revision, *muted));
            }
            AppEvent::InputVolumeChanged {
                input,
                volume_mul,
                volume_db,
            } => {
                self.admit(input, revision).volume = Some((
                    revision,
                    InputGain {
                        mul: LinearGain::new(*volume_mul),
                        db: Decibels::new(*volume_db),
                    },
                ));
            }
            AppEvent::ActiveAudioObserved {
                result: Ok(inputs), ..
            }
            | AppEvent::MixerAudioInputsUpdated { inputs, .. } => {
                if revision < self.discarded_before {
                    // Never publish an old success if an adversarial input burst
                    // exceeded the bounded echo journal's coverage.
                    return Some(match event {
                        AppEvent::ActiveAudioObserved { scene, .. } => {
                            AppEvent::ActiveAudioObserved {
                                scene,
                                result: Err(fl!(LANGUAGE_LOADER, "controller-audio-changed")),
                            }
                        }
                        AppEvent::MixerAudioInputsUpdated { request, .. } => {
                            AppEvent::MixerAudioInputsFailed {
                                request,
                                message: fl!(LANGUAGE_LOADER, "controller-audio-changed"),
                            }
                        }
                        _ => unreachable!(),
                    });
                }
                self.merge(revision, inputs);
            }
            _ => {}
        }
        Some(event)
    }

    fn admit(&mut self, input: &InputName, revision: Revision) -> &mut InputEcho {
        if self.inputs.len() == MAX_ECHO_INPUTS && !self.inputs.contains_key(input) {
            self.inputs.clear();
            self.discarded_before = revision;
        }
        self.inputs.entry(input.clone()).or_default()
    }

    fn merge(&self, revision: Revision, inputs: &mut [AudioInput]) {
        for input in inputs {
            let Some(echo) = self.inputs.get(&input.id) else {
                continue;
            };
            if let Some((echo_revision, muted)) = echo.muted {
                if echo_revision > revision {
                    input.apply_patch(InputPatch::mute(muted));
                }
            }
            if let Some((echo_revision, gain)) = echo.volume {
                if echo_revision > revision {
                    input.apply_patch(InputPatch::gain(gain.mul, gain.db));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::test_support::audio::observed_input;

    #[test]
    fn echo_budget_exhaustion_fails_old_observations_instead_of_publishing_partial_merge() {
        let mut observations = Observations::default();
        for input in 0..=MAX_ECHO_INPUTS {
            observations.reconcile(
                Revision::new(input as u64 + 2),
                AppEvent::InputMuteChanged {
                    input: format!("Mic{input}").into(),
                    muted: true,
                },
            );
        }
        assert!(observations.inputs.len() <= MAX_ECHO_INPUTS);
        let old = observations.reconcile(
            Revision::new(1),
            AppEvent::ActiveAudioObserved {
                scene: Some("A".into()),
                result: Ok(vec![observed_input("Mic0", false, 0.5, -6.0)]),
            },
        );
        assert!(matches!(
            old,
            Some(AppEvent::ActiveAudioObserved { result: Err(_), .. })
        ));
    }

    #[test]
    fn later_read_is_not_overwritten_by_an_echo_that_predates_its_start() {
        let mut observations = Observations::default();
        observations.reconcile(
            Revision::new(1),
            AppEvent::InputMuteChanged {
                input: "Mic".into(),
                muted: true,
            },
        );
        let later = observations.reconcile(
            Revision::new(2),
            AppEvent::ActiveAudioObserved {
                scene: Some("A".into()),
                result: Ok(vec![observed_input("Mic", false, 0.5, -6.0)]),
            },
        );
        assert!(
            matches!(later, Some(AppEvent::ActiveAudioObserved { result: Ok(inputs), .. }) if !inputs[0].muted)
        );
    }
}
