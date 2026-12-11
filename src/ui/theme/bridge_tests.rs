//! The libadwaita bridge in the base stylesheet, its loop guard, and the
//! toplevel root class.

use super::color_loops::find_color_loop;
use super::{ThemeManager, ThemeVariant, BASE_CSS, ROOT_CSS_CLASS};
use crate::ui::test_support::contrast_ratio;

const EXAMPLES: [&str; 3] = [
    include_str!("../../../examples/themes/my-custom-theme.css"),
    include_str!("../../../examples/themes/high-contrast-custom.css"),
    include_str!("../../../examples/themes/streaming-red.css"),
];

/// libadwaita colors that stock widgets read for accents, fills and surfaces.
const BRIDGED: &[(&str, &str)] = &[
    ("accent_bg_color", "scenedeck_accent"),
    ("accent_fg_color", "scenedeck_accent_fg"),
    ("accent_color", "scenedeck_focus"),
    ("destructive_bg_color", "scenedeck_error"),
    ("window_bg_color", "scenedeck_window"),
    ("window_fg_color", "scenedeck_fg"),
    ("view_bg_color", "scenedeck_surface"),
    ("headerbar_bg_color", "scenedeck_header"),
    ("sidebar_bg_color", "scenedeck_sidebar"),
    ("sidebar_fg_color", "scenedeck_fg"),
    ("card_bg_color", "scenedeck_card"),
    ("card_fg_color", "scenedeck_fg"),
    ("dialog_bg_color", "scenedeck_card"),
    ("popover_bg_color", "scenedeck_card"),
];

fn every_family_variant() -> impl Iterator<Item = (&'static str, ThemeVariant, &'static str)> {
    ThemeManager::built_in_themes().iter().flat_map(|theme| {
        [ThemeVariant::Light, ThemeVariant::Dark]
            .into_iter()
            .map(|variant| (theme.id, variant, theme.css_for(variant)))
    })
}

#[test]
fn the_base_maps_libadwaita_colors_onto_the_palette() {
    for (libadwaita, palette) in BRIDGED {
        let line = format!("@define-color {libadwaita} @{palette};");
        assert!(BASE_CSS.contains(&line), "base CSS lacks `{line}`");
    }
}

/// Stock surfaces libadwaita paints from literal colors, which the named-color
/// bridge cannot reach.
#[test]
fn the_base_themes_stock_parts_the_bridge_does_not_reach() {
    for rule in [
        "switch:checked > slider {\n    background-color: @scenedeck_accent_fg;",
        "tooltip.background {\n    background-color: @scenedeck_header;",
        "scale:focus-visible > trough > slider,",
        "window.messagedialog.scenedeck-root,\nwindow.dialog.message.scenedeck-root {\n    background-color: @scenedeck_card;",
    ] {
        assert!(BASE_CSS.contains(rule), "base CSS lacks `{rule}`");
    }
}

/// Where card equals window, a boxed list has no visible edge of its own.
#[test]
fn families_with_card_equal_to_window_outline_boxed_lists() {
    for (id, variant, family) in every_family_variant() {
        if palette_color(family, "scenedeck_card") == palette_color(family, "scenedeck_window") {
            assert!(
                family.contains("list.boxed-list { box-shadow: 0 0 0 1px @scenedeck_border; }"),
                "{id} {variant:?} must outline boxed lists"
            );
        }
    }
}

/// Checked boxes, radios and switch tracks fill with the accent; WCAG 1.4.11
/// asks 3:1 against the window and page surfaces they sit on.
#[test]
fn accent_fills_stand_out_from_window_and_surface() {
    for (id, variant, family) in every_family_variant() {
        let accent = palette_color(family, "scenedeck_accent");
        for background in ["scenedeck_window", "scenedeck_surface"] {
            let ratio = contrast_ratio(accent, palette_color(family, background));
            assert!(
                ratio >= 3.0,
                "{id} {variant:?} accent on {background} contrast {ratio:.2}"
            );
        }
    }
}

/// A palette default that pointed back at a bridged libadwaita name would
/// loop, and GTK renders a loop as plain white or black without a warning.
#[test]
fn no_built_in_stylesheet_or_example_forms_a_color_loop() {
    assert_eq!(find_color_loop(&[BASE_CSS]), None, "base CSS alone");
    for (id, variant, family) in every_family_variant() {
        assert_eq!(
            find_color_loop(&[BASE_CSS, family]),
            None,
            "{id} {variant:?}"
        );
        for example in EXAMPLES {
            assert_eq!(
                find_color_loop(&[BASE_CSS, family, example]),
                None,
                "{id} {variant:?} with an example theme"
            );
        }
    }
}

#[test]
fn a_palette_color_defined_from_a_bridged_name_is_a_loop() {
    let family = ThemeManager::find_theme("nord").css_for(ThemeVariant::Dark);
    let custom = "/* @define-color ignored @ignored; */\n\
                  @define-color scenedeck_header mix(@headerbar_bg_color, #b51e35, 0.12);";
    assert_eq!(
        find_color_loop(&[BASE_CSS, family, custom]),
        Some(vec![
            "headerbar_bg_color".to_owned(),
            "scenedeck_header".to_owned(),
            "headerbar_bg_color".to_owned(),
        ])
    );
    let self_reference = "@define-color scenedeck_card shade(@scenedeck_card, 1.1);";
    assert!(find_color_loop(&[BASE_CSS, family, self_reference]).is_some());
    // Referring to another palette color the family defines is fine.
    let tint = "@define-color scenedeck_header mix(@scenedeck_surface, #b51e35, 0.12);";
    assert_eq!(find_color_loop(&[BASE_CSS, family, tint]), None);
}

#[test]
fn a_long_color_chain_is_walked_without_recursion() {
    let chain: String = (0..20_000)
        .map(|index| format!("@define-color c{index} @c{};\n", index + 1))
        .collect();
    assert_eq!(find_color_loop(&[&chain]), None);
    let closed = format!("{chain}@define-color c20000 @c0;");
    let names = find_color_loop(&[&closed]).expect("closed chain");
    assert_eq!(names.first(), names.last());
    assert_eq!(names.len(), 20_002);
}

/// GTK before 4.16 rejects custom properties and modern color functions, and
/// `install_css_provider` then drops the whole stylesheet.
#[test]
fn built_in_stylesheets_keep_to_gtk_4_10_color_syntax() {
    let sheets = std::iter::once(("base app CSS", BASE_CSS))
        .chain(every_family_variant().map(|(id, _, css)| (id, css)));
    for (name, css) in sheets {
        let rules = without_comments(css);
        for syntax in ["var(", "color-mix(", "oklab(", "oklch(", "--"] {
            assert!(!rules.contains(syntax), "{name} uses `{syntax}`");
        }
    }
}

fn without_comments(css: &str) -> String {
    let mut rules = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        rules.push_str(&rest[..start]);
        let end = rest[start..].find("*/").expect("closed comment");
        rest = &rest[start + end + 2..];
    }
    rules.push_str(rest);
    rules
}

/// Stock check buttons, switches, suggested buttons and window surfaces take
/// the family palette in a window the app did not mark, and every window the
/// app creates carries the root class.
#[test]
#[ignore = "requires a disposable native GTK display"]
fn native_stock_widgets_follow_the_family_palette_in_every_toplevel() {
    crate::ui::native_test!(|| {
        use crate::domain::appearance::{
            preference::ThemePreference,
            theme::{ThemeId, ThemeMode},
        };
        use adw::prelude::*;

        let existing = gtk4::Window::new();
        let preference = |id: &str, variant: ThemeVariant| ThemePreference {
            selected_theme: Some(ThemeId::new(id)),
            mode: match variant {
                ThemeVariant::Light => ThemeMode::Light,
                ThemeVariant::Dark => ThemeMode::Dark,
            },
            motion: crate::domain::appearance::motion::MotionLevel::Off,
            ..Default::default()
        };
        let apply = |id: &str, variant: ThemeVariant| {
            let report = ThemeManager::apply(&preference(id, variant));
            assert!(report.is_ok(), "{id} {variant:?}: {:?}", report.warnings);
        };
        apply("nord", ThemeVariant::Dark);
        assert!(
            existing.has_css_class(ROOT_CSS_CLASS),
            "window open at startup"
        );
        let dialog = adw::MessageDialog::new(Some(&existing), Some("Heading"), None);
        assert!(dialog.has_css_class(ROOT_CSS_CLASS), "message dialog");

        let check = gtk4::CheckButton::builder().active(true).build();
        let switch = gtk4::Switch::builder()
            .active(true)
            .halign(gtk4::Align::Start)
            .build();
        let suggested = gtk4::Button::with_label("Save");
        suggested.add_css_class("suggested-action");
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(24);
        content.set_margin_bottom(48);
        content.set_margin_start(24);
        content.set_margin_end(48);
        content.append(&check);
        content.append(&switch);
        content.append(&suggested);
        let window = adw::Window::builder()
            .default_width(320)
            .default_height(240)
            .content(&content)
            .build();
        assert!(window.has_css_class(ROOT_CSS_CLASS), "secondary window");
        // Prove the bridge alone reaches a window without app-scoped rules.
        window.remove_css_class(ROOT_CSS_CLASS);
        window.present();

        for theme in ThemeManager::built_in_themes() {
            for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
                apply(theme.id, variant);
                let frame = Frame::render(window.upcast_ref());
                let colors = |name: &str| palette_color(theme.css_for(variant), name);
                let accent = colors("scenedeck_accent");
                for (name, widget) in [
                    ("checked check button", check.upcast_ref::<gtk4::Widget>()),
                    ("active switch", switch.upcast_ref()),
                    ("suggested button", suggested.upcast_ref()),
                ] {
                    assert!(
                        frame.contains(widget, accent),
                        "{} {variant:?} {name} must use @scenedeck_accent",
                        theme.id
                    );
                }
                let handle = frame.switch_handle(&switch);
                assert!(
                    close(handle, colors("scenedeck_accent_fg")),
                    "{} {variant:?} checked switch handle {handle:?} must use @scenedeck_accent_fg",
                    theme.id
                );
                let corner = frame.pixel((window.width() - 8) as f32, (window.height() - 8) as f32);
                assert!(
                    close(corner, colors("scenedeck_window")),
                    "{} {variant:?} window background {corner:?}",
                    theme.id
                );
            }
        }
        // Message dialogs keep the bridged dialog surface, not the shell background.
        apply("nord", ThemeVariant::Dark);
        dialog.present();
        let nord = ThemeManager::find_theme("nord").css_for(ThemeVariant::Dark);
        let dialog_frame = Frame::render(dialog.upcast_ref());
        assert!(
            dialog_frame.contains(dialog.upcast_ref(), palette_color(nord, "scenedeck_card")),
            "message dialog background must use @scenedeck_card"
        );
        assert!(
            !dialog_frame.contains(dialog.upcast_ref(), palette_color(nord, "scenedeck_window")),
            "message dialog must not paint the shell @scenedeck_window"
        );
        // A custom palette color defined from a bridged name would loop.
        let report = ThemeManager::apply_with_custom_css(
            &preference("nord", ThemeVariant::Dark),
            super::CustomCssLoad::Loaded {
                path: "/custom/loop.css".into(),
                css: "@define-color scenedeck_header @headerbar_bg_color;".to_owned(),
            },
        );
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.contains("headerbar_bg_color")),
            "{:?}",
            report.warnings
        );
        super::ACTIVE_PROVIDERS.with(|active| {
            assert_eq!(active.borrow().len(), 3, "the looping CSS stays out");
        });
        window.close();
        dialog.close();
        existing.close();
    });
}

/// A family's literal `@define-color` value, as RGB channels.
fn palette_color(css: &str, name: &str) -> [f64; 3] {
    let prefix = format!("@define-color {name} ");
    let value = css
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix)?.strip_suffix(';'))
        .unwrap_or_else(|| panic!("missing palette color {name}"));
    let rgba = gtk4::gdk::RGBA::parse(value).expect("palette color");
    [rgba.red(), rgba.green(), rgba.blue()].map(f64::from)
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 3.0 / 255.0)
}

/// One rendered frame of a window, read back as RGBA pixels.
struct Frame {
    window: gtk4::Widget,
    pixels: gtk4::glib::Bytes,
    stride: usize,
    scale_x: f64,
    scale_y: f64,
}

impl Frame {
    fn render(window: &gtk4::Widget) -> Self {
        use gtk4::prelude::*;
        let context = gtk4::glib::MainContext::default();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(75);
        while std::time::Instant::now() < until {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let (width, height) = (window.width(), window.height());
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(window)).snapshot(
            &snapshot,
            f64::from(width),
            f64::from(height),
        );
        let node = snapshot.to_node().expect("render node");
        let viewport = gtk4::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
        let texture = window
            .native()
            .and_then(|native| native.renderer())
            .expect("native renderer")
            .render_texture(&node, Some(&viewport));
        let mut downloader = gtk4::gdk::TextureDownloader::new(&texture);
        downloader.set_format(gtk4::gdk::MemoryFormat::R8g8b8a8);
        let (pixels, stride) = downloader.download_bytes();
        Self {
            window: window.clone(),
            pixels,
            stride,
            scale_x: f64::from(texture.width()) / f64::from(width),
            scale_y: f64::from(texture.height()) / f64::from(height),
        }
    }

    fn pixel(&self, x: f32, y: f32) -> [f64; 3] {
        let x = (f64::from(x) * self.scale_x) as usize;
        let y = (f64::from(y) * self.scale_y) as usize;
        let offset = y * self.stride + x * 4;
        [0, 1, 2].map(|channel| f64::from(self.pixels[offset + channel]) / 255.0)
    }

    /// The center of a checked switch's handle, which sits at the track's end.
    fn switch_handle(&self, switch: &gtk4::Switch) -> [f64; 3] {
        use gtk4::prelude::*;
        let bounds = switch.compute_bounds(&self.window).expect("switch bounds");
        let radius = bounds.height() / 2.0;
        self.pixel(bounds.x() + bounds.width() - radius, bounds.y() + radius)
    }

    /// Whether any pixel inside `widget`, within the rendered frame, is `color`.
    /// A window's own bounds include its CSD shadow, outside the frame.
    fn contains(&self, widget: &gtk4::Widget, color: [f64; 3]) -> bool {
        use gtk4::prelude::*;
        let bounds = widget.compute_bounds(&self.window).expect("widget bounds");
        let (width, height) = (self.window.width(), self.window.height());
        let xs = (bounds.x().ceil() as i32).max(0)
            ..((bounds.x() + bounds.width()).floor() as i32).min(width);
        let ys = (bounds.y().ceil() as i32).max(0)
            ..((bounds.y() + bounds.height()).floor() as i32).min(height);
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .any(|(x, y)| close(self.pixel(x as f32, y as f32), color))
    }
}
