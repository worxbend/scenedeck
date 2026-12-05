use super::*;

#[test]
#[ignore = "requires a native GTK display"]
fn native_popout_window_does_not_own_its_strong_window_slot() {
    crate::ui::native_test!(|| {
        let (nav, stack, _runtime, _events) = crate::ui::test_support::navigation();
        let weak_state = Rc::downgrade(&nav.state);
        nav.state.borrow_mut().workspace.log(
            crate::domain::reporting::activity::ActivityOrigin::Observed,
            "Stats lifetime fixture".into(),
            0,
        );
        let window_slot = Rc::new(RefCell::new(None));
        let refresh_slot = Rc::new(RefCell::new(None));
        let button = build_popout_button(&nav, &window_slot, &refresh_slot);
        for _ in 0..3 {
            button.emit_clicked();
            let window = window_slot.borrow().as_ref().unwrap().clone();
            let weak_window = window.downgrade();
            let weak_content = window.content().unwrap().downgrade();
            refresh_slot.borrow().as_ref().unwrap()();
            button.emit_clicked();
            assert_eq!(window_slot.borrow().as_ref(), Some(&window));
            window.close();
            assert!(window_slot.borrow().is_none());
            assert!(refresh_slot.borrow().is_none());
            drop(window);
            crate::ui::test_support::pump(std::time::Duration::from_millis(50));
            assert!(
                weak_window.upgrade().is_none(),
                "closed Stats window retained"
            );
            assert!(
                weak_content.upgrade().is_none(),
                "Stats activity/chart callbacks retained content"
            );
        }
        // Also cover destruction without a close-request, with the
        // embedded page's slot/button released afterwards.
        button.emit_clicked();
        let window = window_slot.borrow().as_ref().unwrap().clone();
        let weak_window = window.downgrade();
        let weak_slot = Rc::downgrade(&window_slot);
        window.destroy();
        drop(window);
        drop(button);
        drop(window_slot);
        drop(refresh_slot);
        drop((nav, stack));
        crate::ui::test_support::pump(std::time::Duration::from_millis(50));
        assert!(weak_slot.upgrade().is_none());
        assert!(weak_window.upgrade().is_none());
        assert!(
            weak_state.upgrade().is_none(),
            "Stats callbacks retained navigation after teardown"
        );
    });
}

#[test]
#[ignore = "requires a disposable GTK display"]
fn native_popout_application_removal_releases_refresh_subscription() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let app = adw::Application::builder()
            .application_id("io.github.worxbend.scenedeck.StatsRemovalFixture")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gio::Cancellable>).unwrap();
        let window_slot = Rc::new(RefCell::new(None));
        let refresh_slot = Rc::new(RefCell::new(None));
        let button = build_popout_button(&nav, &window_slot, &refresh_slot);
        let host = adw::ApplicationWindow::builder()
            .application(&app)
            .content(&button)
            .build();
        host.present();
        button.emit_clicked();
        let popout = window_slot.borrow().as_ref().unwrap().clone();
        assert!(refresh_slot.borrow().is_some());
        app.remove_window(&popout);
        assert!(window_slot.borrow().is_none());
        assert!(
            refresh_slot.borrow().is_none(),
            "removed Stats still subscribed to application telemetry"
        );
        let weak_content = popout.content().unwrap().downgrade();
        popout.destroy();
        drop(popout);
        assert!(weak_content.upgrade().is_none());
        host.close();
    });
}

fn stats_sample(configured_fps: Option<f64>) -> crate::domain::diagnostics::observation::ObsStats {
    crate::domain::diagnostics::observation::ObsStats {
        configured_fps,
        active_fps: 120.0,
        free_disk_mib: None,
        cpu_usage_percent: 1.0,
        memory_usage_mb: 100.0,
        average_frame_render_time_ms: 1.0,
        render_skipped_frames: 0,
        render_total_frames: 100,
        output_skipped_frames: 0,
        output_total_frames: 100,
    }
}

#[test]
fn configured_target_comes_from_latest_sample_not_the_history_ceiling() {
    let mut state = crate::controller::test_support::state::app_state();
    assert_eq!(fps_target(&state), None);
    for target in [
        Some(30.0),
        Some(59.94),
        Some(60.0),
        Some(120.0),
        Some(144.0),
        None,
        Some(0.0),
        Some(f64::NAN),
    ] {
        state
            .stats_history
            .push_at(1_000, stats_sample(target), None, None);
        let expected = target.filter(|target| target.is_finite() && *target > 0.0);
        assert_eq!(fps_target(&state), expected);
    }
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_stats_fixture_exposes_congestion_and_configured_fps_health() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let gauges = build_gauges(&nav);
        assert!(gauges.all.iter().all(|gauge| gauge
            .widget()
            .tooltip_text()
            .unwrap()
            .contains(&fl!(LANGUAGE_LOADER, "output-state-unknown"))));
        let stream = crate::domain::diagnostics::observation::StreamHealth {
            active: true,
            reconnecting: false,
            congestion: 0.8,
            skipped_frames: 0,
            total_frames: 100,
            bytes: 1000,
        };
        nav.state.borrow_mut().stats_history.push_at(
            1_000,
            stats_sample(Some(120.0)),
            None,
            Some(stream),
        );
        for gauge in &gauges.all {
            gauge.redraw();
        }
        assert!(gauges.all[0]
            .widget()
            .tooltip_text()
            .unwrap()
            .contains("120"));
        assert!(gauges.all[0]
            .widget()
            .tooltip_text()
            .unwrap()
            .contains(&fl!(LANGUAGE_LOADER, "edge-status-ok-label")));
        let congestion = gauges.all[3].widget();
        assert!(congestion
            .tooltip_text()
            .unwrap()
            .contains(&fl!(LANGUAGE_LOADER, "stats-gauge-congestion")));
        assert!(congestion.tooltip_text().unwrap().contains("80%"));
        assert!(congestion
            .tooltip_text()
            .unwrap()
            .contains(&fl!(LANGUAGE_LOADER, "diag-label-error")));
        for property in [
            gtk4::AccessibleProperty::Label,
            gtk4::AccessibleProperty::Description,
            gtk4::AccessibleProperty::ValueNow,
            gtk4::AccessibleProperty::ValueText,
        ] {
            assert!(gtk4::test_accessible_has_property(congestion, property));
        }
        nav.state.borrow_mut().stats_history.push_at(
            2_000,
            stats_sample(None),
            None,
            Some(crate::domain::diagnostics::observation::StreamHealth {
                congestion: 0.1,
                ..stream
            }),
        );
        for gauge in &gauges.all {
            gauge.redraw();
        }
        assert!(gauges.all[0]
            .widget()
            .tooltip_text()
            .unwrap()
            .contains(&fl!(LANGUAGE_LOADER, "output-state-unknown")));
        assert!(gauges.all[3]
            .widget()
            .tooltip_text()
            .unwrap()
            .contains("10%"));
    });
}

#[test]
fn configured_fps_health_is_independent_of_rounded_chart_scale() {
    assert_eq!(chart::nice_upper_bound(60.01, FPS_BASELINE), 100.0);
    assert_eq!(fps_severity(60.01, Some(60.0)), HealthSeverity::Good);
}

#[test]
fn frames_are_formatted_with_their_share_of_the_total() {
    assert_eq!(format_frames(5, 1_000, 0.005), "5 of 1000 (0.50%)");
}

/// The widgets a responsive section holds, in order, unwrapped from their
/// flow-box children.
fn section_items(section: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut items = Vec::new();
    let mut child = section.first_child();
    while let Some(current) = child {
        if let Some(item) = current
            .downcast_ref::<FlowBoxChild>()
            .and_then(FlowBoxChild::child)
        {
            items.push(item);
        }
        child = current.next_sibling();
    }
    items
}

/// The section of `page` carrying `css_class`, as a flow box.
fn section(page: &GtkBox, css_class: &str) -> FlowBox {
    crate::ui::test_support::find_where(page.upcast_ref(), |widget| widget.has_css_class(css_class))
        .and_downcast::<FlowBox>()
        .unwrap_or_else(|| panic!("no {css_class} section"))
}

/// Text of the first label under `widget` carrying `css_class`.
fn label_text(widget: &gtk4::Widget, css_class: &str) -> String {
    crate::ui::test_support::find_where(widget, |widget| widget.has_css_class(css_class))
        .and_downcast::<Label>()
        .unwrap_or_else(|| panic!("no {css_class} label"))
        .text()
        .into()
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_stats_page_keeps_its_sections_in_order() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let (page, _) = build_content(&nav, None);
        // Each top-level child as its widget type and its own stats-* class.
        let mut outline = Vec::new();
        let mut child = page.first_child();
        while let Some(current) = child {
            let class = current
                .css_classes()
                .into_iter()
                .find(|class| class.starts_with("stats-"))
                .map(String::from);
            outline.push((current.type_().name().to_owned(), class));
            child = current.next_sibling();
        }
        let entry = |kind: &str, class: Option<&str>| (kind.to_owned(), class.map(String::from));
        assert_eq!(
            outline,
            [
                entry("GtkBox", None),
                entry("GtkFlowBox", None),
                entry("GtkFlowBox", Some("stats-gauge-row")),
                entry("GtkFlowBox", Some("stats-chart-grid")),
                entry("GtkFlowBox", Some("stats-card-row")),
                entry("GtkBox", None),
            ],
            "header, tools, gauges, charts, cards, activity"
        );
        let title = page
            .first_child()
            .unwrap()
            .first_child()
            .and_downcast::<Label>()
            .unwrap();
        assert_eq!(title.text(), fl!(LANGUAGE_LOADER, "stats-page-title"));
        let activity = page.last_child().unwrap();
        let heading = activity.first_child().and_downcast::<Label>().unwrap();
        assert_eq!(heading.text(), fl!(LANGUAGE_LOADER, "stats-activity-title"));
        assert!(heading.has_css_class("heading"));
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_stats_gauges_name_fps_frame_time_dropped_and_congestion() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let (page, _) = build_content(&nav, None);
        let gauges = section(&page, "stats-gauge-row");
        assert_eq!(gauges.max_children_per_line(), 4);
        let captions: Vec<String> = section_items(gauges.upcast_ref())
            .iter()
            .map(|gauge| {
                assert!(gauge.has_css_class("scenedeck-gauge"));
                assert!(gtk4::test_accessible_has_property(
                    gauge,
                    gtk4::AccessibleProperty::Label
                ));
                let tooltip = gauge.tooltip_text().unwrap();
                let (caption, _) = tooltip.split_once(": ").unwrap();
                caption.to_owned()
            })
            .collect();
        assert_eq!(
            captions,
            [
                fl!(LANGUAGE_LOADER, "stats-gauge-fps"),
                fl!(LANGUAGE_LOADER, "stats-gauge-frame-time"),
                fl!(LANGUAGE_LOADER, "stats-gauge-dropped"),
                fl!(LANGUAGE_LOADER, "stats-gauge-congestion"),
            ]
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_stats_charts_title_fps_frame_time_and_skipped_frames() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let (page, _) = build_content(&nav, None);
        let charts = section(&page, "stats-chart-grid");
        assert_eq!(charts.max_children_per_line(), 2);
        let titles: Vec<String> = section_items(charts.upcast_ref())
            .iter()
            .map(|frame| {
                assert!(frame.has_css_class("stats-chart-frame"));
                let chart = frame.last_child().unwrap();
                assert!(chart.has_css_class("scenedeck-chart"));
                assert!(gtk4::test_accessible_has_property(
                    &chart,
                    gtk4::AccessibleProperty::Label
                ));
                label_text(frame, "stats-chart-title")
            })
            .collect();
        assert_eq!(
            titles,
            [
                fl!(LANGUAGE_LOADER, "stats-chart-fps"),
                fl!(LANGUAGE_LOADER, "stats-chart-frame-time"),
                fl!(LANGUAGE_LOADER, "stats-chart-output-skipped"),
                fl!(LANGUAGE_LOADER, "stats-chart-render-skipped"),
            ]
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_stats_cards_caption_eight_counters_with_placeholders() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let (page, _) = build_content(&nav, None);
        let cards = section(&page, "stats-card-row");
        assert_eq!(cards.max_children_per_line(), 2);
        let placeholder = fl!(LANGUAGE_LOADER, "stats-value-placeholder");
        let captions: Vec<String> = section_items(cards.upcast_ref())
            .iter()
            .map(|card| {
                assert!(card.has_css_class("stats-card"));
                assert_eq!(label_text(card, "stats-card-value"), placeholder);
                label_text(card, "stats-card-caption")
            })
            .collect();
        assert_eq!(
            captions,
            [
                fl!(LANGUAGE_LOADER, "stats-card-render-frames"),
                fl!(LANGUAGE_LOADER, "stats-card-output-frames"),
                fl!(LANGUAGE_LOADER, "stats-card-stream-frames"),
                fl!(LANGUAGE_LOADER, "stats-card-frame-time"),
                fl!(LANGUAGE_LOADER, "stats-card-cpu"),
                fl!(LANGUAGE_LOADER, "stats-card-memory"),
                fl!(LANGUAGE_LOADER, "stats-card-bitrate"),
                fl!(LANGUAGE_LOADER, "stats-recording-disk"),
            ]
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_only_the_embedded_stats_page_offers_a_popout_button() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let tooltip = fl!(LANGUAGE_LOADER, "stats-popout-button");
        let is_popout_button = |widget: &gtk4::Widget| {
            widget.is::<Button>() && widget.tooltip_text().as_deref() == Some(tooltip.as_str())
        };
        let (embedded, _, _) = build(nav.clone());
        assert!(crate::ui::test_support::find_where(&embedded, is_popout_button).is_some());
        let (detached, _) = build_content(&nav, None);
        assert!(
            crate::ui::test_support::find_where(detached.upcast_ref(), is_popout_button).is_none()
        );
    });
}
