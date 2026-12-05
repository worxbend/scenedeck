//! Advanced audio for the inspected source: monitoring, sync offset, balance
//! and track routing. Edits stay local drafts until the operator applies them.

use std::{cell::RefCell, rc::Rc};

use crate::fl;
use adw::prelude::*;
use gtk4::{Box as GtkBox, Button, CheckButton, SpinButton};

use super::{
    add_numeric_apply, bind_numeric_draft, column, expand, mark_mutation, row, string_selector,
    text, LocalState,
};
use crate::domain::connection::capabilities::{ObsCapabilities, ObsCapability};
use crate::domain::{
    audio::command::AudioCommand,
    audio::settings::{AudioBalance, AudioMonitoring, AudioSyncOffset, AudioTracks},
    control::ControlAction,
    workspace::source::SourceDetail,
};
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::{navigation::NavigationContext, workspace};

pub(super) fn build(
    parent: &GtkBox,
    detail: &SourceDetail,
    nav: &NavigationContext,
    local: &Rc<RefCell<LocalState>>,
    capabilities: ObsCapabilities,
) {
    let Some(audio) = &detail.audio else {
        return;
    };
    let supports = |capability| capabilities.contains(capability);
    let content = column(6);
    content.append(&text(&fl!(LANGUAGE_LOADER, "control-monitor-host")));
    let choices = [
        fl!(LANGUAGE_LOADER, "control-monitor-off"),
        fl!(LANGUAGE_LOADER, "control-monitor-only"),
        fl!(LANGUAGE_LOADER, "control-monitor-output"),
    ];
    let selected = match audio.monitor {
        AudioMonitoring::Off => 0,
        AudioMonitoring::MonitorOnly => 1,
        AudioMonitoring::MonitorAndOutput => 2,
    };
    let selector = string_selector(&choices, Some(selected));
    selector.set_widget_name(&format!("control-focus-monitor-{}", detail.input));
    selector.set_sensitive(supports(ObsCapability::SetInputAudioMonitorType));
    mark_mutation(&selector, supports(ObsCapability::SetInputAudioMonitorType));
    let input = detail.input.clone();
    let nav_monitor = nav.clone();
    let monitor_local = local.clone();
    selector.connect_selected_notify(move |selector| {
        if monitor_local.borrow().syncing {
            return;
        }
        let monitor = match selector.selected() {
            0 => AudioMonitoring::Off,
            1 => AudioMonitoring::MonitorOnly,
            _ => AudioMonitoring::MonitorAndOutput,
        };
        workspace::act(
            &nav_monitor,
            AudioCommand::Monitoring {
                input: input.clone(),
                monitor,
            }
            .into(),
        );
    });
    content.append(&selector);
    let sync = SpinButton::with_range(
        AudioSyncOffset::MIN_MS as f64,
        AudioSyncOffset::MAX_MS as f64,
        1.0,
    );
    bind_numeric_draft(
        &sync,
        local,
        &detail.input,
        "sync",
        i64::from(audio.sync_offset_ms) as f64,
    );
    add_numeric_apply(
        &content,
        &fl!(LANGUAGE_LOADER, "control-audio-sync"),
        &sync,
        nav,
        supports(ObsCapability::SetInputAudioSyncOffset),
        {
            let input = detail.input.clone();
            move |value| {
                ControlAction::Audio(AudioCommand::SyncOffset {
                    input: input.clone(),
                    offset: AudioSyncOffset::clamped(value as i64),
                })
            }
        },
    );
    let balance = SpinButton::with_range(AudioBalance::MIN.into(), AudioBalance::MAX.into(), 0.01);
    balance.set_digits(2);
    bind_numeric_draft(
        &balance,
        local,
        &detail.input,
        "balance",
        f64::from(f32::from(audio.balance)),
    );
    add_numeric_apply(
        &content,
        &fl!(LANGUAGE_LOADER, "control-audio-balance"),
        &balance,
        nav,
        supports(ObsCapability::SetInputAudioBalance),
        {
            let input = detail.input.clone();
            move |value| {
                ControlAction::Audio(AudioCommand::Balance {
                    input: input.clone(),
                    balance: AudioBalance::clamped(value as f32),
                })
            }
        },
    );
    let tracks = row();
    let draft_tracks = local.borrow_mut().tracks_draft(&detail.input, audio.tracks);
    let checks: Vec<CheckButton> = draft_tracks
        .iter()
        .enumerate()
        .map(|(index, active)| {
            let check = CheckButton::builder()
                .label((index + 1).to_string())
                .active(*active)
                .build();
            check.update_property(&[gtk4::accessible::Property::Label(&fl!(
                LANGUAGE_LOADER,
                "control-audio-track",
                track = (index + 1).to_string()
            ))]);
            check.set_widget_name(&format!("control-focus-track-{}-{index}", detail.input));
            let track_local = local.clone();
            let input = detail.input.clone();
            let track_nav = nav.clone();
            check.connect_toggled(move |check| {
                if track_local.borrow().syncing || !track_nav.is_current() {
                    return;
                }
                let observed = track_nav
                    .state
                    .borrow()
                    .workspace
                    .detail
                    .as_ref()
                    .filter(|detail| detail.input == *input)
                    .and_then(|detail| detail.audio.as_ref())
                    .map(|audio| audio.tracks.enabled());
                let Some(observed) = observed else { return };
                track_local
                    .borrow_mut()
                    .track_drafts
                    .entry(input.clone())
                    .or_insert(observed)[index] = check.is_active();
            });
            tracks.append(&check);
            check
        })
        .collect();
    content.append(&text(&fl!(LANGUAGE_LOADER, "control-audio-tracks")));
    content.append(&tracks);
    let apply = Button::with_label(&fl!(LANGUAGE_LOADER, "control-apply"));
    apply.set_widget_name(&format!("control-focus-tracks-apply-{}", detail.input));
    apply.set_sensitive(supports(ObsCapability::SetInputAudioTracks));
    mark_mutation(&apply, supports(ObsCapability::SetInputAudioTracks));
    let input = detail.input.clone();
    let nav = nav.clone();
    apply.connect_clicked(move |_| {
        workspace::act(
            &nav,
            AudioCommand::Tracks {
                input: input.clone(),
                tracks: AudioTracks::from(std::array::from_fn(|index| checks[index].is_active())),
            }
            .into(),
        )
    });
    content.append(&apply);
    expand(
        parent,
        &fl!(LANGUAGE_LOADER, "control-advanced-audio"),
        &content,
        false,
    );
}
