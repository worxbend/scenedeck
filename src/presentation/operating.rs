//! Labels for the Operating workspace context: inventory read warnings, media
//! playback states and the observed states of operator actions.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::control::resolution::ObservedActionState;
use crate::domain::workspace::source::{InventoryReadWarning, MediaState};
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for InventoryReadWarning {
    fn label(&self) -> String {
        match self {
            Self::IdentityLookup { detail } => {
                fl!(
                    LANGUAGE_LOADER,
                    "workspace-warning-identity",
                    detail = detail.as_str()
                )
            }
            Self::InventoryTruncated => fl!(LANGUAGE_LOADER, "workspace-warning-truncated"),
            Self::ContainerUnavailable { path, detail } => fl!(
                LANGUAGE_LOADER,
                "workspace-warning-container",
                path = path.as_str(),
                detail = detail.as_str()
            ),
            Self::VisibilityUnavailable {
                owner,
                item,
                detail,
            } => fl!(
                LANGUAGE_LOADER,
                "workspace-warning-visibility",
                owner = owner.as_str(),
                item = item.as_str(),
                detail = detail.as_str()
            ),
            Self::RecursionStopped { path } => {
                fl!(
                    LANGUAGE_LOADER,
                    "workspace-warning-recursion",
                    path = path.as_str()
                )
            }
            Self::UsagePartial { scenes, items } => fl!(
                LANGUAGE_LOADER,
                "workspace-warning-usage-partial",
                scenes = *scenes,
                items = *items
            ),
            Self::Omitted(count) => {
                let count = *count as i64;
                fl!(LANGUAGE_LOADER, "workspace-warning-omitted", count = count)
            }
            Self::ReadFailed { detail } => detail.clone(),
            Self::InvalidItemId { owner, item, id } => fl!(
                LANGUAGE_LOADER,
                "obs-error-invalid-scene-item",
                owner = owner.as_str(),
                item = item.as_str(),
                id = *id
            ),
        }
    }
}

impl LocalizedLabel for MediaState {
    fn label(&self) -> String {
        match self {
            Self::None => fl!(LANGUAGE_LOADER, "media-state-none"),
            Self::Playing => fl!(LANGUAGE_LOADER, "media-state-playing"),
            Self::Opening => fl!(LANGUAGE_LOADER, "media-state-opening"),
            Self::Buffering => fl!(LANGUAGE_LOADER, "media-state-buffering"),
            Self::Paused => fl!(LANGUAGE_LOADER, "media-state-paused"),
            Self::Stopped => fl!(LANGUAGE_LOADER, "media-state-stopped"),
            Self::Ended => fl!(LANGUAGE_LOADER, "media-state-ended"),
            Self::Error => fl!(LANGUAGE_LOADER, "media-state-error"),
            Self::Unknown => fl!(LANGUAGE_LOADER, "media-state-unknown"),
        }
    }
}

impl LocalizedLabel for ObservedActionState {
    fn label(&self) -> String {
        match self {
            Self::ReplayActive => fl!(LANGUAGE_LOADER, "output-state-active"),
            Self::ReplayInactive => fl!(LANGUAGE_LOADER, "output-state-inactive"),
            Self::OnProgram => fl!(LANGUAGE_LOADER, "scene-card-program-label"),
            Self::OnPreview => fl!(LANGUAGE_LOADER, "scene-card-preview-label"),
            Self::Ready => fl!(LANGUAGE_LOADER, "quick-ready"),
            Self::Muted => fl!(LANGUAGE_LOADER, "quick-muted"),
            Self::Unmuted => fl!(LANGUAGE_LOADER, "quick-unmuted"),
            Self::Media(state) => state.label(),
            Self::FilterEnabled => fl!(LANGUAGE_LOADER, "quick-filter-enabled"),
            Self::FilterDisabled => fl!(LANGUAGE_LOADER, "quick-filter-disabled"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_warning_labels_keep_obs_detail_and_plural_counts() {
        let visibility = InventoryReadWarning::VisibilityUnavailable {
            owner: "Main".into(),
            item: "Mic".into(),
            detail: "702".into(),
        }
        .label();
        for part in ["Main", "Mic", "702"] {
            assert!(visibility.contains(part), "{visibility}");
        }
        assert!(InventoryReadWarning::Omitted(1).label().contains('1'));
        assert!(InventoryReadWarning::Omitted(8).label().contains('8'));
        assert_eq!(
            InventoryReadWarning::ReadFailed {
                detail: "raw".into()
            }
            .label(),
            "raw"
        );
    }
}
