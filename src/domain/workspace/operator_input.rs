//! Input identities and targeted observations shared by operator controls.

use crate::domain::{
    kernel::identity::{resolve, ActionTarget, ObsIdentified, ObsUuid},
    workspace::operator_action::OperatorAction,
    workspace::source::{FilterName, MediaStatus, SourceFilter},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputIdentity {
    pub(crate) target: ActionTarget,
    pub(crate) kind: String,
}

impl ObsIdentified for InputIdentity {
    fn obs_name(&self) -> &str {
        self.target.obs_name()
    }

    fn obs_uuid(&self) -> Option<&ObsUuid> {
        self.target.obs_uuid()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputRead {
    pub(crate) target: ActionTarget,
    pub(crate) media: bool,
    pub(crate) filters: bool,
}

impl InputRead {
    pub(crate) fn for_action(action: &OperatorAction) -> Option<Self> {
        match action {
            OperatorAction::RestartMedia { target } => Some(Self {
                target: target.clone(),
                media: true,
                filters: false,
            }),
            OperatorAction::SetFilterEnabled { target, .. }
            | OperatorAction::ToggleFilter { target, .. } => Some(Self {
                target: target.clone(),
                media: false,
                filters: true,
            }),
            OperatorAction::Scene { .. }
            | OperatorAction::OpenSource { .. }
            | OperatorAction::SetMuted { .. }
            | OperatorAction::ToggleMuted { .. }
            | OperatorAction::SaveReplay => None,
        }
    }

    /// Multiple actions against one identity share their property reads.
    pub(crate) fn merge_into(&self, reads: &mut Vec<Self>) {
        if let Some(existing) = reads.iter_mut().find(|read| {
            self.target
                .matches(&read.target.name, read.target.uuid.as_deref())
        }) {
            existing.media |= self.media;
            existing.filters |= self.filters;
        } else {
            reads.push(self.clone());
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InputObservation {
    pub(crate) target: ActionTarget,
    /// None means not requested; an error never means healthy/inactive.
    pub(crate) media: Option<Result<MediaStatus, String>>,
    pub(crate) filters: Option<Result<Vec<SourceFilter>, String>>,
}

impl InputObservation {
    /// The media status, when it was requested and the read succeeded.
    pub(crate) fn media_status(&self) -> Option<&MediaStatus> {
        self.media.as_ref()?.as_ref().ok()
    }

    /// The filters, empty unless they were requested and the read succeeded.
    pub(crate) fn observed_filters(&self) -> &[SourceFilter] {
        match &self.filters {
            Some(Ok(filters)) => filters,
            Some(Err(_)) | None => &[],
        }
    }

    /// The observed filter called `name`.
    pub(crate) fn filter(&self, name: &FilterName) -> Option<&SourceFilter> {
        self.observed_filters()
            .iter()
            .find(|filter| filter.name == *name)
    }
}

/// Resolve only an unambiguous identity, never a known UUID by cached name.
pub(crate) fn resolve_input<'a>(
    inventory: &'a [InputIdentity],
    target: &ActionTarget,
) -> Option<&'a InputIdentity> {
    resolve(inventory, target).unique()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::kernel::identity::ObsUuid;
    #[test]
    fn reads_merge_by_identity_but_never_fall_back_to_a_reused_name() {
        let target = ActionTarget {
            name: "Old".into(),
            uuid: ObsUuid::parse("one"),
        };
        let mut reads = vec![InputRead {
            target: target.clone(),
            media: true,
            filters: false,
        }];
        InputRead {
            target: ActionTarget {
                name: "Renamed".into(),
                uuid: ObsUuid::parse("one"),
            },
            media: false,
            filters: true,
        }
        .merge_into(&mut reads);
        assert_eq!(reads.len(), 1);
        assert!(reads[0].media && reads[0].filters);
        let mut inventory = vec![InputIdentity {
            target: ActionTarget {
                name: "Renamed".into(),
                uuid: ObsUuid::parse("one"),
            },
            kind: "media".into(),
        }];
        assert_eq!(
            resolve_input(&inventory, &target).unwrap().target.name,
            "Renamed"
        );
        inventory[0].target = ActionTarget {
            name: "Old".into(),
            uuid: ObsUuid::parse("two"),
        };
        assert!(resolve_input(&inventory, &target).is_none());
        inventory[0].target = target.clone();
        inventory.push(inventory[0].clone());
        assert!(resolve_input(&inventory, &target).is_none());
    }
}
