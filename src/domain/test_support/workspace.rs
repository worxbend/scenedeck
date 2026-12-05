//! Operating-view values that tests write as literals.

use crate::domain::workspace::source::SceneItemId;

pub(crate) fn scene_item_id(raw: i64) -> SceneItemId {
    SceneItemId::parse(raw).expect("test scene item ids are zero or more")
}
