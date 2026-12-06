//! Fail-closed audio observations: definite non-audio inputs are omitted;
//! unavailable properties or membership fail the snapshot, never fake emptiness.

use std::collections::HashSet;

use obws::requests::{inputs::InputId, scenes::SceneId};
use obws::responses::scene_items::SourceType;

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::input::{AudioInput, AudioSourceScope};
use crate::domain::kernel::identity::{ObsUuid, SceneName};
use crate::infra::error::{AppError, ObsRequestError};

use super::bounded::{collect_bounded_ordered, MAX_CONCURRENT_OBS_REQUESTS};
use super::client::ObsClient;
use super::error::{
    from_gate, from_gate_about, is_definite_non_audio, item_visibility, protocol, refused,
    refused_about,
};
use super::requests::GateError;
use super::sources::{ScanBudget, MAX_INSPECTED_ITEMS};

/// Allow-list for scene audio. Empty keeps every enabled input.
pub(crate) struct SceneAudioFilter<'a> {
    names: HashSet<&'a str>,
}

impl<'a> SceneAudioFilter<'a> {
    pub(crate) fn new(names: &'a [String]) -> Self {
        Self {
            names: names.iter().map(String::as_str).collect(),
        }
    }

    fn allows(&self, name: &str) -> bool {
        self.names.is_empty() || self.names.contains(name)
    }
}

/// One scene or group still to list while collecting scene audio.
struct SceneAudioVisit {
    owner: SceneName,
    group: bool,
    path: Vec<SceneName>,
    scope: AudioSourceScope,
}

impl SceneAudioVisit {
    fn root(scene: SceneName) -> Self {
        Self {
            owner: scene.clone(),
            group: false,
            path: vec![scene],
            scope: AudioSourceScope::ActiveScene,
        }
    }

    fn child(path: &[SceneName], name: String, group: bool) -> Self {
        let owner = SceneName::from(name);
        let mut path = path.to_vec();
        path.push(owner.clone());
        Self {
            owner,
            group,
            path,
            scope: if group {
                AudioSourceScope::Group
            } else {
                AudioSourceScope::NestedScene
            },
        }
    }
}

impl ObsClient {
    /// One complete identity read, shared by audio and targeted operator reads.
    pub(crate) async fn get_input_catalog(
        &self,
    ) -> Result<Vec<crate::domain::workspace::operator_input::InputIdentity>, AppError> {
        use crate::domain::{
            kernel::identity::{ActionTarget, ObsUuid},
            workspace::operator_input::InputIdentity,
        };
        let inputs = self
            .request(self.inner.inputs().list(None))
            .await
            .map_err(|error| from_gate("GetInputList", error))?;
        if inputs.len() > MAX_INSPECTED_ITEMS {
            return Err(refused(ObsRequestError::INPUT_BUDGET));
        }
        Ok(inputs
            .into_iter()
            .map(|input| InputIdentity {
                target: ActionTarget {
                    uuid: ObsUuid::parse(input.id.uuid.to_string()),
                    name: input.id.name,
                },
                kind: input.kind,
            })
            .collect())
    }

    pub(crate) async fn get_audio_for_catalog(
        &self,
        inventory: &[crate::domain::workspace::operator_input::InputIdentity],
    ) -> Result<Vec<AudioInput>, AppError> {
        let sources = inventory
            .iter()
            .map(|input| AudioInputSource {
                uuid: input.target.uuid.clone(),
                name: input.target.name.clone(),
                scope: AudioSourceScope::Global,
                parent_scene_path: Vec::new(),
            })
            .collect();
        self.get_audio_inputs_by_name(sources).await
    }

    /// Enabled scene audio plus global devices. Unlike full source inspection,
    /// disabled ancestors prune traversal; unknown membership fails closed.
    pub(crate) async fn get_scene_audio_inputs(
        &self,
        scene_name: &SceneName,
        filter: &SceneAudioFilter<'_>,
    ) -> Result<Vec<AudioInput>, AppError> {
        let mut seen_inputs = HashSet::new();
        let mut sources = Vec::new();
        for name in self.get_global_audio_input_names().await? {
            if seen_inputs.insert(name.clone()) {
                sources.push(AudioInputSource {
                    uuid: None,
                    name,
                    scope: AudioSourceScope::Global,
                    parent_scene_path: Vec::new(),
                });
            }
        }
        let mut visited = HashSet::new();
        let mut pending = vec![SceneAudioVisit::root(scene_name.clone())];
        let mut budget = ScanBudget::new(MAX_INSPECTED_ITEMS);
        while let Some(SceneAudioVisit {
            owner,
            group,
            path,
            scope,
        }) = pending.pop()
        {
            if !visited.insert((owner.clone(), group)) {
                continue;
            }
            let items = self.list_container(&owner, group).await?;
            budget.inspect(items.len())?;
            let items = collect_bounded_ordered(items, MAX_CONCURRENT_OBS_REQUESTS, |item| async {
                let enabled = self
                    .request(
                        self.inner
                            .scene_items()
                            .enabled(SceneId::Name(&owner), item.id),
                    )
                    .await
                    .map_err(|error| item_visibility(&owner, &item.source_name, error))?;
                Ok::<_, AppError>((item, enabled))
            })
            .await?;
            for (item, enabled) in items {
                if !enabled {
                    continue;
                }
                match item.source_type {
                    SourceType::Input => {
                        if !filter.allows(&item.source_name) {
                            continue;
                        }
                        if seen_inputs.insert(item.source_name.clone()) {
                            sources.push(AudioInputSource {
                                uuid: None,
                                name: item.source_name,
                                scope,
                                parent_scene_path: path.clone(),
                            });
                        }
                    }
                    SourceType::Scene => {
                        let group = item.is_group.unwrap_or(false);
                        pending.push(SceneAudioVisit::child(&path, item.source_name, group));
                    }
                    _ => {}
                }
            }
        }
        self.get_audio_inputs_by_name(sources).await
    }

    async fn get_global_audio_input_names(&self) -> Result<Vec<String>, AppError> {
        let specials = self
            .request(self.inner.inputs().specials())
            .await
            .map_err(|error| from_gate("GetSpecialInputs", error))?;
        Ok([
            specials.desktop1,
            specials.desktop2,
            specials.mic1,
            specials.mic2,
            specials.mic3,
            specials.mic4,
        ]
        .into_iter()
        .flatten()
        .collect())
    }

    async fn get_audio_inputs_by_name(
        &self,
        sources: Vec<AudioInputSource>,
    ) -> Result<Vec<AudioInput>, AppError> {
        if sources.len() > MAX_INSPECTED_ITEMS {
            return Err(refused(ObsRequestError::AUDIO_BUDGET));
        }
        let inputs =
            collect_bounded_ordered(sources, MAX_CONCURRENT_OBS_REQUESTS, |source| async move {
                let input = source
                    .uuid
                    .as_deref()
                    .map(|uuid| uuid.parse().map(InputId::Uuid))
                    .transpose()
                    .map_err(|error| protocol("identity", error))?
                    .unwrap_or(InputId::Name(&source.name));
                let muted = match self.request(self.inner.inputs().muted(input)).await {
                    Ok(muted) => muted,
                    Err(GateError::Upstream(ref error)) if is_definite_non_audio(error) => {
                        return Ok(None)
                    }
                    Err(error) => return Err(from_gate_about("GetInputMute", &source.name, error)),
                };
                let volume = self
                    .request(self.inner.inputs().volume(input))
                    .await
                    .map_err(|error| from_gate_about("GetInputVolume", &source.name, error))?;
                if !volume.mul.is_finite() || volume.mul < 0.0 || !volume.db.is_finite() {
                    return Err(refused_about(ObsRequestError::INVALID_VOLUME, &source.name));
                }
                Ok(Some(
                    AudioInput::new(
                        source.name.into(),
                        muted,
                        LinearGain::new(f64::from(volume.mul)),
                        Decibels::new(f64::from(volume.db)),
                    )
                    .with_source_context(source.scope, source.parent_scene_path)
                    .with_identity(source.uuid),
                ))
            })
            .await?;
        Ok(inputs.into_iter().flatten().collect())
    }
}

struct AudioInputSource {
    name: String,
    uuid: Option<ObsUuid>,
    scope: AudioSourceScope,
    parent_scene_path: Vec<SceneName>,
}

#[cfg(test)]
mod tests;
