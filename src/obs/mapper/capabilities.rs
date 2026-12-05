//! Translates the requests OBS advertises into domain capabilities.

use std::collections::HashSet;

use crate::domain::connection::capabilities::{ObsCapabilities, ObsCapability};

/// Keep the advertised requests a control depends on; drop the rest.
pub(super) fn map_capabilities(available_requests: &[String]) -> ObsCapabilities {
    let advertised: HashSet<&str> = available_requests.iter().map(String::as_str).collect();
    ObsCapability::ALL
        .iter()
        .copied()
        .filter(|capability| advertised.contains(request_type(*capability)))
        .collect()
}

/// The obs-websocket `requestType` behind each capability.
fn request_type(capability: ObsCapability) -> &'static str {
    match capability {
        ObsCapability::StartStream => "StartStream",
        ObsCapability::StopStream => "StopStream",
        ObsCapability::StartRecord => "StartRecord",
        ObsCapability::StopRecord => "StopRecord",
        ObsCapability::PauseRecord => "PauseRecord",
        ObsCapability::ResumeRecord => "ResumeRecord",
        ObsCapability::SplitRecordFile => "SplitRecordFile",
        ObsCapability::CreateRecordChapter => "CreateRecordChapter",
        ObsCapability::StartReplayBuffer => "StartReplayBuffer",
        ObsCapability::StopReplayBuffer => "StopReplayBuffer",
        ObsCapability::SaveReplayBuffer => "SaveReplayBuffer",
        ObsCapability::StartVirtualCam => "StartVirtualCam",
        ObsCapability::StopVirtualCam => "StopVirtualCam",
        ObsCapability::SetCurrentProgramScene => "SetCurrentProgramScene",
        ObsCapability::SetCurrentPreviewScene => "SetCurrentPreviewScene",
        ObsCapability::SetStudioModeEnabled => "SetStudioModeEnabled",
        ObsCapability::SetCurrentSceneTransition => "SetCurrentSceneTransition",
        ObsCapability::SetCurrentSceneTransitionDuration => "SetCurrentSceneTransitionDuration",
        ObsCapability::TriggerStudioModeTransition => "TriggerStudioModeTransition",
        ObsCapability::GetSceneCollectionList => "GetSceneCollectionList",
        ObsCapability::GetSourceScreenshot => "GetSourceScreenshot",
        ObsCapability::SetSceneItemEnabled => "SetSceneItemEnabled",
        ObsCapability::SetSourceFilterEnabled => "SetSourceFilterEnabled",
        ObsCapability::GetInputList => "GetInputList",
        ObsCapability::GetInputMute => "GetInputMute",
        ObsCapability::GetInputVolume => "GetInputVolume",
        ObsCapability::SetInputMute => "SetInputMute",
        ObsCapability::SetInputVolume => "SetInputVolume",
        ObsCapability::SetInputSettings => "SetInputSettings",
        ObsCapability::SetInputAudioMonitorType => "SetInputAudioMonitorType",
        ObsCapability::SetInputAudioSyncOffset => "SetInputAudioSyncOffset",
        ObsCapability::SetInputAudioBalance => "SetInputAudioBalance",
        ObsCapability::SetInputAudioTracks => "SetInputAudioTracks",
        ObsCapability::TriggerMediaInputAction => "TriggerMediaInputAction",
        ObsCapability::SetMediaInputCursor => "SetMediaInputCursor",
    }
}

#[cfg(test)]
mod tests {
    use super::{map_capabilities, request_type};
    use crate::domain::connection::capabilities::{ObsCapabilities, ObsCapability};

    #[test]
    fn each_advertised_request_maps_to_its_own_capability() {
        for &capability in ObsCapability::ALL {
            let requests = ["GetVersion".to_owned(), request_type(capability).to_owned()];
            assert_eq!(
                map_capabilities(&requests),
                [capability].into_iter().collect(),
                "{capability:?}"
            );
        }
    }

    #[test]
    fn requests_no_control_checks_are_dropped() {
        let requests = ["GetVersion", "GetStats", "setinputmute", ""].map(str::to_owned);
        assert_eq!(map_capabilities(&requests), ObsCapabilities::default());
    }
}
