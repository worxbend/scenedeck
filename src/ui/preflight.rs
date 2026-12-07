//! Read-only readiness review. Expectations are independent of the active collection.
mod editor;
#[cfg(test)]
pub(crate) mod tests;

use super::navigation::NavigationContext;
use crate::fl;
use crate::{
    controller::{command::AppCommand, state::AppState},
    domain::{
        connection::{endpoint::ObsEndpoint, id::ConnectionId, status::ObsStatus},
        diagnostics::preflight::{
            CheckStatus, DiskSample, PreflightPlan, PreflightReview, PreflightSnapshot,
            SessionFreshness,
        },
        outputs::output::{OutputKind, OutputRunState},
    },
    infra::i18n::LANGUAGE_LOADER,
    presentation::LocalizedLabel,
};
use adw::prelude::*;
use gtk4::{Box as GtkBox, Button, CheckButton, Label, Orientation};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Eq)]
struct Owner {
    connection: ConnectionId,
    endpoint: ObsEndpoint,
}
impl Owner {
    fn current(state: &AppState) -> Option<Self> {
        // The connected endpoint is an endpoint key. Text that is not one
        // cannot own a plan, so the review stays closed.
        let endpoint = state.scope.connected_endpoint()?.parse().ok()?;
        Some(Self {
            connection: state.connected_connection_id.clone()?,
            endpoint,
        })
    }
    fn matches(&self, state: &AppState) -> bool {
        matches!(state.obs_status, ObsStatus::Connected { .. })
            && Self::current(state).as_ref() == Some(self)
    }
    fn plan(&self, state: &AppState) -> PreflightPlan {
        state
            .config
            .preflight_plan(&self.connection, &self.endpoint)
            .cloned()
            .unwrap_or_default()
    }
}
fn text(value: &str) -> Label {
    Label::builder()
        .label(value)
        .use_markup(false)
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .width_chars(1)
        .xalign(0.0)
        .build()
}
fn wrapped_button(caption: &str) -> Button {
    let button = Button::new();
    button.set_child(Some(&text(caption)));
    button.update_property(&[gtk4::accessible::Property::Label(caption)]);
    button
}
fn status(status: CheckStatus) -> String {
    match status {
        CheckStatus::Passed => fl!(LANGUAGE_LOADER, "preflight-passed"),
        CheckStatus::Failed => fl!(LANGUAGE_LOADER, "preflight-failed"),
        CheckStatus::Unknown => fl!(LANGUAGE_LOADER, "preflight-unknown"),
        CheckStatus::Skipped => fl!(LANGUAGE_LOADER, "preflight-skipped"),
    }
}

fn snapshot(state: &AppState, connected: bool, now: Instant) -> PreflightSnapshot<'_> {
    let session = match (connected, state.workspace.can_control(now)) {
        (false, _) => SessionFreshness::Offline,
        (true, false) => SessionFreshness::Stale,
        (true, true) => SessionFreshness::Current,
    };
    PreflightSnapshot {
        session,
        collection: state.scope.current_collection(),
        scenes: state
            .workspace
            .snapshot
            .as_ref()
            .map_or(&[], |snapshot| &snapshot.scenes),
        inputs: state
            .workspace
            .input_catalog
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .map(Vec::as_slice),
        audio: &state.workspace.audio,
        levels: &state.audio_levels,
        disk: state
            .obs_stats
            .as_ref()
            .and_then(|stats| stats.free_disk_mib)
            .zip(state.obs_stats_observed_at)
            .map(|(free_mib, observed_at)| DiskSample {
                free_mib,
                observed_at,
            }),
    }
}

/// Rebuild the manual rows when the review was opened for another plan or read.
fn sync_manual_rows(
    run: &Rc<RefCell<Option<Run>>>,
    plan: &PreflightPlan,
    epoch: u64,
    now: Instant,
    manual: &GtkBox,
    owner: &Option<Owner>,
    nav: &NavigationContext,
) {
    let restarted = {
        let mut slot = run.borrow_mut();
        if let Some(existing) = slot.as_ref() {
            let review = Rc::clone(&existing.review);
            let restarted = review.borrow_mut().reset_unless(plan, epoch, now);
            restarted.then_some(review)
        } else {
            let review = Rc::new(RefCell::new(PreflightReview::new(plan.clone(), epoch, now)));
            *slot = Some(Run {
                review: Rc::clone(&review),
            });
            Some(review)
        }
    };
    let Some(review) = restarted else {
        return;
    };
    super::clear_children(manual);
    for (index, item) in plan.manual_items.iter().enumerate() {
        let check = CheckButton::new();
        check.set_child(Some(&text(item)));
        check.set_widget_name(&format!("preflight-manual-{index}"));
        manual.append(&check);
        let review = Rc::downgrade(&review);
        let owner = owner.clone();
        let nav = nav.clone();
        check.connect_toggled(move |check| {
            let state = nav.state.borrow();
            let Some(owner) = owner.as_ref().filter(|owner| owner.matches(&state)) else {
                return;
            };
            let plan = owner.plan(&state);
            if let Some(review) = review.upgrade() {
                let mut review = review.borrow_mut();
                if review.is_for(&plan, state.workspace.epoch.get()) {
                    review.confirm(index, check.is_active());
                }
            }
        });
    }
}

pub(crate) fn button(nav: NavigationContext) -> Button {
    let button = wrapped_button(&fl!(LANGUAGE_LOADER, "preflight-title"));
    button.set_widget_name("preflight-open");
    button.set_halign(gtk4::Align::Start);
    button.connect_clicked(move |button| {
        if let Some(parent) = button.root().and_downcast::<gtk4::Window>() {
            show(&parent, &nav, None);
        }
    });
    button
}

struct Run {
    review: Rc<RefCell<PreflightReview>>,
}

struct StartReview {
    nav: NavigationContext,
    owner: Owner,
    kind: OutputKind,
    continue_once: RefCell<Option<Box<dyn FnOnce()>>>,
}
impl StartReview {
    fn valid(&self) -> bool {
        if !self.nav.is_current() {
            return false;
        }
        let state = self.nav.state.borrow();
        let output = match self.kind {
            OutputKind::Stream => &state.stream_status,
            OutputKind::Record => &state.record_status,
        };
        self.owner.matches(&state) && !output.active && output.state == OutputRunState::Inactive
    }
}

/// Intercept only explicitly opted-in starts; reviewing never queues an output.
pub(crate) fn review_before_start(
    parent: &Button,
    nav: &NavigationContext,
    kind: OutputKind,
    proceed: impl FnOnce() + 'static,
) -> bool {
    let owner = Owner::current(&nav.state.borrow());
    let Some(owner) = owner.filter(|owner| {
        owner.matches(&nav.state.borrow()) && owner.plan(&nav.state.borrow()).review_before_output
    }) else {
        return false;
    };
    if let Some(parent) = parent.root().and_downcast::<gtk4::Window>() {
        show(
            &parent,
            nav,
            Some(Rc::new(StartReview {
                nav: nav.scoped(),
                owner,
                kind,
                continue_once: RefCell::new(Some(Box::new(proceed))),
            })),
        );
    }
    true
}

fn show(parent: &gtk4::Window, nav: &NavigationContext, start: Option<Rc<StartReview>>) {
    let owner = Owner::current(&nav.state.borrow());
    let dialog = adw::MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .heading(fl!(LANGUAGE_LOADER, "preflight-title"))
        .body(fl!(LANGUAGE_LOADER, "preflight-description"))
        .build();
    dialog.set_widget_name("preflight-review");
    dialog.add_response("close", &fl!(LANGUAGE_LOADER, "preflight-close"));
    dialog.set_close_response("close");
    dialog.set_default_response(Some("close"));
    if let Some(start) = &start {
        dialog.add_response(
            "continue",
            &fl!(
                LANGUAGE_LOADER,
                "preflight-continue",
                output = start.kind.label()
            ),
        );
        dialog.connect_response(None, {
            let start = start.clone();
            move |dialog, response| {
                if response != "continue" || start.valid() {
                    let proceed = start.continue_once.borrow_mut().take();
                    if response == "continue" {
                        dialog.close();
                        proceed.into_iter().for_each(|proceed| proceed());
                    }
                }
            }
        });
    }
    let content = GtkBox::new(Orientation::Vertical, 12);
    if start.is_some() {
        content.append(&text(&fl!(
            LANGUAGE_LOADER,
            "preflight-continue-description"
        )));
    }
    let summary = text("");
    summary.set_widget_name("preflight-summary");
    content.append(&summary);
    let checks = text("");
    checks.set_widget_name("preflight-checks");
    content.append(&checks);
    let manual = GtkBox::new(Orientation::Vertical, 6);
    content.append(&manual);
    let refresh_button = wrapped_button(&fl!(LANGUAGE_LOADER, "preflight-refresh"));
    refresh_button.set_widget_name("preflight-refresh");
    content.append(&refresh_button);
    let reset = wrapped_button(&fl!(LANGUAGE_LOADER, "preflight-reset"));
    reset.set_widget_name("preflight-reset");
    content.append(&reset);
    let configure = wrapped_button(&fl!(LANGUAGE_LOADER, "preflight-configure"));
    configure.set_widget_name("preflight-configure");
    content.append(&configure);
    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .min_content_height(260)
        .max_content_height(420)
        .propagate_natural_height(true)
        .child(&content)
        .build();
    dialog.set_extra_child(Some(&scroll));
    let run: Rc<RefCell<Option<Run>>> = Rc::new(RefCell::new(None));
    let render: Rc<dyn Fn()> = Rc::new({
        let dialog = dialog.downgrade();
        let start = start.clone();
        let configure = configure.downgrade();
        let summary = summary.downgrade();
        let checks = checks.downgrade();
        let manual = manual.downgrade();
        let refresh_button = refresh_button.downgrade();
        let nav = nav.clone();
        let owner = owner.clone();
        let run = run.clone();
        move || {
            let (Some(summary), Some(checks), Some(manual), Some(refresh_button)) = (
                summary.upgrade(),
                checks.upgrade(),
                manual.upgrade(),
                refresh_button.upgrade(),
            ) else {
                return;
            };
            if let (Some(dialog), Some(start)) = (dialog.upgrade(), &start) {
                dialog.set_response_enabled("continue", start.valid());
            }
            let (state, now) = (nav.state.borrow(), Instant::now());
            let connected = owner.as_ref().is_some_and(|owner| owner.matches(&state));
            refresh_button.set_sensitive(connected);
            if let Some(configure) = configure.upgrade() {
                configure.set_sensitive(connected && state.workspace.can_control(now));
            }
            let plan = owner
                .as_ref()
                .map(|owner| owner.plan(&state))
                .unwrap_or_default();
            let epoch = state.workspace.epoch.get();
            sync_manual_rows(&run, &plan, epoch, now, &manual, &owner, &nav);
            manual.set_sensitive(connected);
            let Some(review) = run.borrow().as_ref().map(|run| Rc::clone(&run.review)) else {
                return;
            };
            let mut review = review.borrow_mut();
            let report = review.evaluate(snapshot(&state, connected, now), now);
            summary.set_text(&if review.ready(&report) {
                fl!(LANGUAGE_LOADER, "preflight-ready")
            } else {
                fl!(LANGUAGE_LOADER, "preflight-attention")
            });
            let unknown = fl!(LANGUAGE_LOADER, "preflight-unknown");
            let mut lines = vec![fl!(
                LANGUAGE_LOADER,
                "preflight-collection-result",
                expected = plan.collection_expectation().unwrap_or(&unknown),
                actual = (state.scope.current_collection())
                    .filter(|_| connected)
                    .unwrap_or(&unknown),
                status = status(report.collection)
            )];
            for check in &report.scenes {
                let target = &check.scene;
                let name = if check.status == CheckStatus::Passed {
                    state
                        .workspace
                        .snapshot
                        .as_ref()
                        .and_then(|snapshot| {
                            snapshot
                                .scenes
                                .iter()
                                .find(|scene| target.matches(&scene.id, scene.uuid.as_deref()))
                        })
                        .map(|scene| scene.id.as_str())
                        .unwrap_or(&target.name)
                } else {
                    &target.name
                };
                lines.push(fl!(
                    LANGUAGE_LOADER,
                    "preflight-scene-result",
                    name = name,
                    status = status(check.status)
                ));
            }
            if plan.required_scenes.is_empty() {
                lines.push(fl!(LANGUAGE_LOADER, "preflight-no-scenes"));
            }
            let microphone = report
                .microphone_name
                .as_deref()
                .or_else(|| plan.microphone.target().map(|target| target.name.as_str()))
                .unwrap_or(&unknown);
            lines.push(fl!(
                LANGUAGE_LOADER,
                "preflight-mic-result",
                name = microphone,
                presence = status(report.microphone.present),
                unmuted = status(report.microphone.unmuted),
                signal = status(report.microphone.signal)
            ));
            lines.push(fl!(
                LANGUAGE_LOADER,
                "preflight-disk-result",
                minimum = plan
                    .minimum_disk_mib()
                    .map_or_else(|| "—".into(), |space| space.to_string()),
                status = status(report.disk)
            ));
            if matches!(report.disk, CheckStatus::Passed | CheckStatus::Failed) {
                if let Some(space) = state
                    .obs_stats
                    .as_ref()
                    .and_then(|stats| stats.free_disk_mib)
                {
                    lines.push(fl!(
                        LANGUAGE_LOADER,
                        "preflight-free-space",
                        space = format!("{space:.0}")
                    ));
                }
            }
            checks.set_text(&lines.join("\n\n"));
        }
    });
    reset.connect_clicked({
        let run = run.clone();
        let render = render.clone();
        move |_| {
            run.borrow_mut().take();
            render();
        }
    });
    refresh_button.connect_clicked({
        let owner = owner.clone();
        let nav = nav.clone();
        move |_| {
            if owner
                .as_ref()
                .is_some_and(|owner| owner.matches(&nav.state.borrow()))
            {
                super::workspace::refresh(&nav.scoped());
                nav.dispatch(AppCommand::RefreshStats);
            }
        }
    });
    configure.connect_clicked({
        let nav = nav.clone();
        let owner = owner.clone();
        move |button| {
            if let (Some(parent), Some(owner)) =
                (button.root().and_downcast::<gtk4::Window>(), owner.as_ref())
            {
                editor::show(&parent, &nav, owner);
            }
        }
    });
    render();
    dialog.present();
    glib::timeout_add_local(Duration::from_millis(250), {
        let dialog = dialog.downgrade();
        move || {
            if dialog.upgrade().is_none_or(|dialog| !dialog.is_visible()) {
                return glib::ControlFlow::Break;
            }
            render();
            glib::ControlFlow::Continue
        }
    });
}
