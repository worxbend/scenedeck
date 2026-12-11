use super::navigation::NavigationContext;
use crate::controller::{
    app_controller::AppController, event::AppEvent, test_support::state::app_state,
};
use crate::infra::test_support::isolated::IsolatedTest;
use gtk4::prelude::*;
use std::{cell::RefCell, rc::Rc, sync::mpsc, time::Duration};

/// Native tests need the isolated display and session bus that
/// `tools/test-native.py` sets up; on a live desktop they fail confusingly.
pub(crate) fn require_native_runner() {
    assert!(
        std::env::var_os("SCENEDECK_NATIVE_RUNNER").is_some(),
        "native GTK tests must run via `python3 tools/test-native.py`"
    );
}

/// GTK tests run in separate processes, not separate Rust test threads.
///
/// `test` comes from `native_test!`, which derives the test fn's own path;
/// the parent fails unless the child reports exactly one pass.
pub(crate) fn native_test(test: IsolatedTest, body: impl FnOnce()) {
    require_native_runner();
    if !test.is_child() {
        test.env("GTK_A11Y", "test").run_child();
        return;
    }
    adw::init().expect("native GTK display");
    gtk4::prelude::ObjectExt::set_property(
        &gtk4::Settings::default().unwrap(),
        "gtk-enable-animations",
        false,
    );
    super::register_resources();
    body();
}

pub(crate) fn navigation() -> (
    NavigationContext,
    gtk4::Stack,
    tokio::runtime::Runtime,
    mpsc::Receiver<AppEvent>,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (tx, rx) = mpsc::sync_channel(128);
    let controller = Rc::new(RefCell::new(AppController::new(
        runtime.handle().clone(),
        tx,
    )));
    let state = Rc::new(RefCell::new(app_state()));
    let stack = gtk4::Stack::new();
    (
        NavigationContext::new(state, stack.clone(), controller),
        stack,
        runtime,
        rx,
    )
}

pub(crate) fn pump(duration: Duration) {
    let until = std::time::Instant::now() + duration;
    let context = glib::MainContext::default();
    while std::time::Instant::now() < until {
        while context.pending() {
            context.iteration(false);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Pump until `ready` holds or `timeout` passes; true when ready.
pub(crate) fn pump_until(timeout: Duration, mut ready: impl FnMut() -> bool) -> bool {
    let until = std::time::Instant::now() + timeout;
    while !ready() {
        if std::time::Instant::now() >= until {
            return false;
        }
        pump(Duration::from_millis(10));
    }
    true
}

/// First widget, `root` included, in depth-first pre-order that `matches`.
pub(crate) fn find_where(
    root: &gtk4::Widget,
    matches: impl Fn(&gtk4::Widget) -> bool,
) -> Option<gtk4::Widget> {
    first_match(root, &matches)
}

fn first_match(
    widget: &gtk4::Widget,
    matches: &impl Fn(&gtk4::Widget) -> bool,
) -> Option<gtk4::Widget> {
    if matches(widget) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = first_match(&current, matches) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

pub(crate) fn find_named(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    find_where(root, |widget| widget.widget_name() == name)
}

/// The widget named `name` as a `T`; panics naming what is missing or mistyped.
pub(crate) fn expect_named<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, name: &str) -> T {
    find_named(root, name)
        .unwrap_or_else(|| panic!("missing widget {name}"))
        .downcast::<T>()
        .unwrap_or_else(|widget| panic!("{name} is a {}", widget.type_()))
}

/// WCAG 2.x contrast ratio between two sRGB colors with channels in 0..=1.
pub(crate) fn contrast_ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let a = relative_luminance(a);
    let b = relative_luminance(b);
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

fn relative_luminance(rgb: [f64; 3]) -> f64 {
    0.2126 * linear_channel(rgb[0])
        + 0.7152 * linear_channel(rgb[1])
        + 0.0722 * linear_channel(rgb[2])
}

fn linear_channel(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}
