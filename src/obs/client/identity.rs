//! The one target uuid a control may name, parsed once.
//!
//! OBS hands that uuid over as an input id. Scene and source commands reuse
//! the same value. A value that does not parse sends nothing.

use obws::requests::inputs::InputId;
use obws::requests::scenes::SceneId;
use obws::requests::sources::SourceId;

use crate::infra::error::AppError;

use super::super::error::protocol;

/// The caller's target uuid, or `None` when the command names its target.
pub(in crate::obs) fn target_identity<'a>(
    target_uuid: Option<&'a str>,
) -> Result<Option<InputId<'a>>, AppError> {
    target_uuid
        .map(|value| value.parse().map(InputId::Uuid))
        .transpose()
        .map_err(|error| protocol("identity", error))
}

/// Input id: the parsed target uuid, otherwise `name`.
pub(in crate::obs) fn input_id<'a>(target: Option<InputId<'_>>, name: &'a str) -> InputId<'a> {
    match target.and_then(|id| id.as_uuid()) {
        Some(uuid) => InputId::Uuid(uuid),
        None => InputId::Name(name),
    }
}

/// Scene id: the parsed target uuid, otherwise `name`.
pub(in crate::obs) fn scene_id<'a>(target: Option<InputId<'_>>, name: &'a str) -> SceneId<'a> {
    match target.and_then(|id| id.as_uuid()) {
        Some(uuid) => SceneId::Uuid(uuid),
        None => SceneId::Name(name),
    }
}

/// Source id: the parsed target uuid, otherwise `name`.
pub(in crate::obs) fn source_id<'a>(target: Option<InputId<'_>>, name: &'a str) -> SourceId<'a> {
    match target.and_then(|id| id.as_uuid()) {
        Some(uuid) => SourceId::Uuid(uuid),
        None => SourceId::Name(name),
    }
}
