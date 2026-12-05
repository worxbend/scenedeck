//! The OBS requests SceneDeck checks before it offers a control.
//!
//! A connected OBS advertises every request it accepts. The OBS adapter
//! translates that list into [`ObsCapabilities`] once per session and drops
//! the requests no control depends on, so the rest of the app asks a closed
//! question instead of matching protocol strings.

/// Declares [`ObsCapability`] and its `ALL` list from one variant list, so a
/// new capability cannot be left out of `ALL`.
macro_rules! obs_capabilities {
    ($($capability:ident),+ $(,)?) => {
        /// One OBS request a control needs before it is enabled.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum ObsCapability {
            $($capability),+
        }

        impl ObsCapability {
            /// Every capability, in declaration order.
            pub(crate) const ALL: &'static [Self] = &[$(Self::$capability),+];
        }
    };
}

obs_capabilities! {
    StartStream,
    StopStream,
    StartRecord,
    StopRecord,
    PauseRecord,
    ResumeRecord,
    SplitRecordFile,
    CreateRecordChapter,
    StartReplayBuffer,
    StopReplayBuffer,
    SaveReplayBuffer,
    StartVirtualCam,
    StopVirtualCam,
    SetCurrentProgramScene,
    SetCurrentPreviewScene,
    SetStudioModeEnabled,
    SetCurrentSceneTransition,
    SetCurrentSceneTransitionDuration,
    TriggerStudioModeTransition,
    GetSceneCollectionList,
    GetSourceScreenshot,
    SetSceneItemEnabled,
    SetSourceFilterEnabled,
    GetInputList,
    GetInputMute,
    GetInputVolume,
    SetInputMute,
    SetInputVolume,
    SetInputSettings,
    SetInputAudioMonitorType,
    SetInputAudioSyncOffset,
    SetInputAudioBalance,
    SetInputAudioTracks,
    TriggerMediaInputAction,
    SetMediaInputCursor,
}

// `ObsCapabilities` stores one bit per capability.
const _: () = assert!(ObsCapability::ALL.len() <= u64::BITS as usize);

impl ObsCapability {
    const fn bit(self) -> u64 {
        1 << self as u32
    }
}

/// The capabilities a connected OBS advertised; empty while disconnected.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ObsCapabilities(u64);

impl ObsCapabilities {
    /// Whether OBS accepts the request behind `capability`.
    pub(crate) fn contains(self, capability: ObsCapability) -> bool {
        self.0 & capability.bit() != 0
    }

    /// Whether OBS accepts every request in `capabilities`.
    pub(crate) fn contains_all(self, capabilities: &[ObsCapability]) -> bool {
        capabilities
            .iter()
            .all(|capability| self.contains(*capability))
    }
}

impl Extend<ObsCapability> for ObsCapabilities {
    fn extend<I: IntoIterator<Item = ObsCapability>>(&mut self, capabilities: I) {
        for capability in capabilities {
            self.0 |= capability.bit();
        }
    }
}

impl FromIterator<ObsCapability> for ObsCapabilities {
    fn from_iter<I: IntoIterator<Item = ObsCapability>>(capabilities: I) -> Self {
        let mut set = Self::default();
        set.extend(capabilities);
        set
    }
}

#[cfg(test)]
mod tests {
    use super::{ObsCapabilities, ObsCapability};

    #[test]
    fn a_set_holds_exactly_the_capabilities_added_to_it() {
        for (index, &added) in ObsCapability::ALL.iter().enumerate() {
            let set: ObsCapabilities = [added].into_iter().collect();
            let held: Vec<_> = ObsCapability::ALL
                .iter()
                .copied()
                .filter(|capability| set.contains(*capability))
                .collect();
            assert_eq!(held, [added], "capability {index} shares a bit");
        }
    }

    #[test]
    fn contains_all_needs_every_listed_capability() {
        let mut set = ObsCapabilities::default();
        let needed = [ObsCapability::SetInputMute, ObsCapability::SetInputVolume];
        assert!(set.contains_all(&[]));
        assert!(!set.contains_all(&needed));
        set.extend([ObsCapability::SetInputMute]);
        assert!(!set.contains_all(&needed));
        set.extend([ObsCapability::SetInputVolume]);
        assert!(set.contains_all(&needed));
    }
}
