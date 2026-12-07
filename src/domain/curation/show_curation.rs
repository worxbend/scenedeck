//! Show curation and the snapshot Doctor and the graph page read.
//!
//! Storage owns the serialized registry. [`ShowCuration`] is the scene
//! aggregate: entries, order, role-key rules, retained scenes, views and input
//! icons. Bindings, pins, audio alerts and presets stay on the storage DTO.
//! [`SceneRegistrySnapshot`] is the read-only slice of roles and graph policy.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::domain::kernel::identity::{ObsUuid, SceneName, SceneRef};
use crate::domain::program::policy::GraphDependencyPolicy;
use crate::domain::program::role::SceneRole;
use crate::domain::program::scene::SceneInventory;

/// Local metadata assigned to an OBS scene.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct SceneMetadata {
    /// Scene role used by Live, Doctor, and graph validation.
    pub(crate) role: SceneRole,
    /// Free-form labels reserved for user workflows and future filters.
    pub(crate) tags: Vec<String>,
    /// Protected scenes are expected to be building blocks, not live switches.
    pub(crate) protected: bool,
}

/// Immutable registry snapshot used by application services.
///
/// Scenes iterate in scene-id order, so every consumer sees the same order on
/// every launch.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub(crate) struct SceneRegistrySnapshot {
    scenes: BTreeMap<SceneName, SceneMetadata>,
    graph_policy: GraphDependencyPolicy,
}

impl SceneRegistrySnapshot {
    /// Create an immutable registry snapshot from typed metadata and policy.
    pub(crate) fn new(
        scenes: BTreeMap<SceneName, SceneMetadata>,
        graph_policy: GraphDependencyPolicy,
    ) -> Self {
        Self {
            scenes,
            graph_policy,
        }
    }

    /// Metadata for a scene id, if it has a registry entry.
    fn scene_metadata(&self, scene: &str) -> Option<&SceneMetadata> {
        self.scenes.get(scene)
    }

    /// Role for a scene id, if it has a registry entry.
    pub(crate) fn scene_role(&self, scene: &str) -> Option<SceneRole> {
        self.scene_metadata(scene).map(|metadata| metadata.role)
    }

    /// Whether the registry contains metadata for `scene`.
    pub(crate) fn contains_scene(&self, scene: &str) -> bool {
        self.scenes.contains_key(scene)
    }

    /// Iterate all registered scenes and their metadata in scene-name order.
    pub(crate) fn scenes(&self) -> impl Iterator<Item = (&SceneName, &SceneMetadata)> {
        self.scenes.iter()
    }

    /// Curated scene names the OBS inventory does not list, in scene-name order.
    ///
    /// A missing scene is metadata whose scene is gone. Retained identities
    /// stay in storage; this snapshot does not carry them.
    pub(crate) fn missing_scenes<'a>(&'a self, inventory: &SceneInventory) -> Vec<&'a SceneName> {
        self.scenes
            .keys()
            .filter(|name| !inventory.scenes.iter().any(|scene| &scene.id == *name))
            .collect()
    }

    /// Graph dependency policy associated with this snapshot.
    pub(crate) const fn graph_policy(&self) -> &GraphDependencyPolicy {
        &self.graph_policy
    }
}

/// Why a registry value cannot become [`ShowCuration`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CurationDefect {
    /// `scene_order` names the same scene twice.
    DuplicateOrder { scene: String },
    /// Two scene identities share a name.
    DuplicateScene { scene: String },
    /// The accent is not six hex digits.
    Accent { scene: String, value: String },
}

/// RGB channels of a `#RRGGBB` accent. Anything else is absent.
///
/// A leading `#` is optional. The scene keeps the original spelling so a file
/// can round-trip.
pub(crate) fn accent_channels(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}

/// One scene's curation. A bad accent never gets in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SceneCuration {
    role: Option<SceneRole>,
    tags: Vec<String>,
    favorite: bool,
    protected: bool,
    accent: Option<String>,
    icon: Option<String>,
}

/// Fields for [`SceneCuration::try_new`] before the accent check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SceneCurationParts {
    pub(crate) role: Option<SceneRole>,
    pub(crate) tags: Vec<String>,
    pub(crate) favorite: bool,
    pub(crate) protected: bool,
    pub(crate) accent: Option<String>,
    pub(crate) icon: Option<String>,
}

impl SceneCuration {
    pub(crate) fn try_new(scene: &str, parts: SceneCurationParts) -> Result<Self, CurationDefect> {
        if let Some(value) = &parts.accent {
            if accent_channels(value).is_none() {
                return Err(CurationDefect::Accent {
                    scene: scene.to_owned(),
                    value: value.clone(),
                });
            }
        }
        Ok(Self {
            role: parts.role,
            tags: parts.tags,
            favorite: parts.favorite,
            protected: parts.protected,
            accent: parts.accent,
            icon: parts.icon,
        })
    }

    pub(crate) fn role(&self) -> Option<SceneRole> {
        self.role
    }

    pub(crate) fn tags(&self) -> &[String] {
        &self.tags
    }

    pub(crate) fn favorite(&self) -> bool {
        self.favorite
    }

    pub(crate) fn protected(&self) -> bool {
        self.protected
    }

    pub(crate) fn accent(&self) -> Option<&str> {
        self.accent.as_deref()
    }

    pub(crate) fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }
}

/// A scene entry plus the uuid text from the file, even when it is empty or nil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredScene {
    uuid_text: Option<String>,
    curation: Option<SceneCuration>,
}

impl StoredScene {
    pub(crate) fn uuid_text(&self) -> Option<&str> {
        self.uuid_text.as_deref()
    }

    pub(crate) fn curation(&self) -> Option<&SceneCuration> {
        self.curation.as_ref()
    }
}

/// Role-key rules as stored. Unknown keys stay here and stay out of the policy.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct CurationRules {
    pub(crate) primary_can_depend_on: Vec<String>,
    pub(crate) module_can_depend_on: Vec<String>,
    pub(crate) forbidden_edges: Vec<[String; 2]>,
}

/// The current scene view, or one saved deck.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct SceneView {
    pub(crate) query: String,
    pub(crate) favorites_only: bool,
}

/// Curation withheld until its identity is unambiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RetainedCuration {
    pub(crate) name: String,
    pub(crate) uuid: Option<String>,
    pub(crate) entry: Option<SceneCuration>,
    pub(crate) order: Option<usize>,
}

/// Icon key for one audio input. Unknown keys stay stored.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct InputIcon {
    pub(crate) icon: Option<String>,
}

/// One scene identity before [`ShowCuration::try_new`] checks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SceneDraft {
    pub(crate) name: String,
    pub(crate) uuid_text: Option<String>,
    pub(crate) curation: Option<SceneCurationParts>,
}

/// A retained scene before its accent is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RetainedDraft {
    pub(crate) name: String,
    pub(crate) uuid: Option<String>,
    pub(crate) entry: Option<SceneCurationParts>,
    pub(crate) order: Option<usize>,
}

/// Everything [`ShowCuration::try_new`] needs. Empty parts are an empty show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ShowCurationParts {
    pub(crate) scenes: Vec<SceneDraft>,
    pub(crate) order: Vec<String>,
    pub(crate) rules: CurationRules,
    pub(crate) retained: Vec<RetainedDraft>,
    pub(crate) view: SceneView,
    pub(crate) decks: BTreeMap<String, SceneView>,
    pub(crate) inputs: HashMap<String, InputIcon>,
}

/// Scene curation for one show.
///
/// Entries are keyed by [`SceneRef`]. Two entries cannot share a name, and
/// `order` names each scene once. Role on an entry is already a [`SceneRole`].
/// The rule lists stay strings so an unknown key survives the round-trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShowCuration {
    scenes: HashMap<SceneRef, StoredScene>,
    order: Vec<String>,
    rules: CurationRules,
    retained: Vec<RetainedCuration>,
    view: SceneView,
    decks: BTreeMap<String, SceneView>,
    inputs: HashMap<String, InputIcon>,
}

impl ShowCuration {
    pub(crate) fn try_new(parts: ShowCurationParts) -> Result<Self, CurationDefect> {
        unique_order(&parts.order)?;
        Ok(Self {
            scenes: index_scenes(parts.scenes)?,
            order: parts.order,
            rules: parts.rules,
            retained: retain(parts.retained)?,
            view: parts.view,
            decks: parts.decks,
            inputs: parts.inputs,
        })
    }

    #[cfg(test)]
    pub(crate) fn scene(&self, scene: &SceneRef) -> Option<&StoredScene> {
        self.scenes.get(scene)
    }

    pub(crate) fn scenes(&self) -> impl Iterator<Item = (&SceneRef, &StoredScene)> {
        self.scenes.iter()
    }

    pub(crate) fn order(&self) -> &[String] {
        &self.order
    }

    pub(crate) fn rules(&self) -> &CurationRules {
        &self.rules
    }

    pub(crate) fn retained(&self) -> &[RetainedCuration] {
        &self.retained
    }

    pub(crate) fn view(&self) -> &SceneView {
        &self.view
    }

    pub(crate) fn decks(&self) -> &BTreeMap<String, SceneView> {
        &self.decks
    }

    pub(crate) fn inputs(&self) -> &HashMap<String, InputIcon> {
        &self.inputs
    }

    /// Typed policy for these rules. Unknown keys are logged and ignored.
    #[cfg(test)]
    pub(crate) fn policy(&self) -> GraphDependencyPolicy {
        Self::graph_policy(
            &self.rules.primary_can_depend_on,
            &self.rules.module_can_depend_on,
            &self.rules.forbidden_edges,
        )
    }

    /// Typed policy for stored role keys.
    ///
    /// Empty allow-lists keep the built-in defaults. Unknown keys are ignored
    /// and logged. The caller keeps the original text.
    pub(crate) fn graph_policy(
        primary_can_depend_on: &[String],
        module_can_depend_on: &[String],
        forbidden_edges: &[[String; 2]],
    ) -> GraphDependencyPolicy {
        let policy = GraphDependencyPolicy::default();
        let policy = replace_allow_list(policy, primary_can_depend_on, |policy, roles| {
            policy.with_primary_can_depend_on(roles)
        });
        let mut policy = replace_allow_list(policy, module_can_depend_on, |policy, roles| {
            policy.with_module_can_depend_on(roles)
        });
        for [from_key, to_key] in forbidden_edges {
            let site = Some((from_key.as_str(), to_key.as_str()));
            let from = parse_role_key(from_key, site);
            let to = from.and_then(|_| parse_role_key(to_key, site));
            if let (Some(from), Some(to)) = (from, to) {
                policy = policy.forbid(from, to);
            }
        }
        policy
    }
}

fn unique_order(order: &[String]) -> Result<(), CurationDefect> {
    let mut seen = HashSet::new();
    for name in order {
        if !seen.insert(name.as_str()) {
            return Err(CurationDefect::DuplicateOrder {
                scene: name.clone(),
            });
        }
    }
    Ok(())
}

fn index_scenes(drafts: Vec<SceneDraft>) -> Result<HashMap<SceneRef, StoredScene>, CurationDefect> {
    let mut scenes: HashMap<SceneRef, StoredScene> = HashMap::with_capacity(drafts.len());
    for draft in drafts {
        if scenes.keys().any(|scene| scene.name == draft.name) {
            return Err(CurationDefect::DuplicateScene { scene: draft.name });
        }
        let SceneDraft {
            name,
            uuid_text,
            curation,
        } = draft;
        let curation = optional_curation(&name, curation)?;
        let scene = SceneRef {
            uuid: uuid_text.as_deref().and_then(ObsUuid::parse),
            name,
        };
        scenes.insert(
            scene,
            StoredScene {
                uuid_text,
                curation,
            },
        );
    }
    Ok(scenes)
}

fn optional_curation(
    scene: &str,
    parts: Option<SceneCurationParts>,
) -> Result<Option<SceneCuration>, CurationDefect> {
    parts
        .map(|parts| SceneCuration::try_new(scene, parts))
        .transpose()
}

fn retain(drafts: Vec<RetainedDraft>) -> Result<Vec<RetainedCuration>, CurationDefect> {
    drafts
        .into_iter()
        .map(|draft| {
            let entry = optional_curation(&draft.name, draft.entry)?;
            Ok(RetainedCuration {
                name: draft.name,
                uuid: draft.uuid,
                entry,
                order: draft.order,
            })
        })
        .collect()
}

/// An empty parse, including a list of only unknown keys, keeps the policy.
fn replace_allow_list(
    policy: GraphDependencyPolicy,
    keys: &[String],
    replace: impl FnOnce(GraphDependencyPolicy, Vec<SceneRole>) -> GraphDependencyPolicy,
) -> GraphDependencyPolicy {
    let parsed = parse_role_list(keys);
    if parsed.is_empty() {
        policy
    } else {
        replace(policy, parsed)
    }
}

fn parse_role_list(keys: &[String]) -> Vec<SceneRole> {
    keys.iter()
        .filter_map(|key| parse_role_key(key, None))
        .collect()
}

/// One parse for every stored role key. An unknown key is logged once and
/// dropped. `pair` keeps the forbidden-edge `from` and `to` fields; a list
/// key is logged as `key`.
fn parse_role_key(key: &str, pair: Option<(&str, &str)>) -> Option<SceneRole> {
    match key.parse::<SceneRole>() {
        Ok(role) => Some(role),
        Err(_) => {
            match pair {
                Some((from, to)) => {
                    tracing::warn!(from, to, "ignoring registry rule with unknown scene role");
                }
                None => {
                    tracing::warn!(key, "ignoring registry rule with unknown scene role");
                }
            }
            None
        }
    }
}
