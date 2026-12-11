//! Theme loading for built-in light/dark theme families and user CSS files.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use crate::fl;
use gtk4::{gdk, CssProvider};

use crate::domain::appearance::{
    motion::MotionLevel, preference::ThemePreference, theme::ThemeMode,
};
use crate::infra::i18n::LANGUAGE_LOADER;

const BASE_CSS: &str = include_str!("../../assets/scenedeck.css");

/// The class the base stylesheet scopes app-wide rules to. Every SceneDeck
/// toplevel carries it, dialogs and secondary windows included.
const ROOT_CSS_CLASS: &str = "scenedeck-root";

thread_local! {
    static ACTIVE_PROVIDERS: RefCell<Vec<CssProvider>> = const { RefCell::new(Vec::new()) };
    static ACTIVE_PREFERENCE: RefCell<Option<ThemePreference>> = const { RefCell::new(None) };
    static REQUEST_GENERATION: Cell<u64> = const { Cell::new(0) };
    static DESKTOP_SIGNALS_INSTALLED: Cell<bool> = const { Cell::new(false) };
    static TOPLEVEL_THEMING_INSTALLED: Cell<bool> = const { Cell::new(false) };
    static NATIVE_MOTION_OFF: Cell<bool> = const { Cell::new(false) };
    static UPDATING_NATIVE_MOTION: Cell<bool> = const { Cell::new(false) };
    static NATIVE_COLOR_SCHEME_OVERRIDDEN: Cell<bool> = const { Cell::new(false) };
    static UPDATING_NATIVE_COLOR_SCHEME: Cell<bool> = const { Cell::new(false) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThemeVariant {
    Light,
    Dark,
}

impl ThemeVariant {
    /// User-facing label for status messages.
    pub(crate) fn label(self) -> String {
        match self {
            Self::Light => fl!(LANGUAGE_LOADER, "theme-variant-light"),
            Self::Dark => fl!(LANGUAGE_LOADER, "theme-variant-dark"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BuiltInTheme {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) description: &'static str,
    light_css: &'static str,
    dark_css: &'static str,
}

impl BuiltInTheme {
    pub(crate) fn css_for(self, variant: ThemeVariant) -> &'static str {
        match variant {
            ThemeVariant::Light => self.light_css,
            ThemeVariant::Dark => self.dark_css,
        }
    }

    /// Localized display name shown in the Settings theme picker.
    pub(crate) fn localized_name(&self) -> String {
        self.localized_text().0
    }

    /// Localized description shown alongside the theme in the Settings picker.
    pub(crate) fn localized_description(&self) -> String {
        self.localized_text().1
    }

    /// Name and description from one id, so a typo cannot mix the two languages.
    fn localized_text(&self) -> (String, String) {
        theme_copy(self.id).unwrap_or_else(|| (self.name.to_owned(), self.description.to_owned()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThemeApplyReport {
    pub(crate) theme_id: String,
    pub(crate) variant: ThemeVariant,
    pub(crate) custom_css_path: Option<PathBuf>,
    pub(crate) warnings: Vec<String>,
}

#[derive(Debug)]
pub(crate) enum CustomCssLoad {
    Disabled,
    MissingPath,
    Loaded { path: PathBuf, css: String },
    Failed { path: PathBuf, error: String },
}

impl ThemeApplyReport {
    pub(crate) fn is_ok(&self) -> bool {
        self.warnings.is_empty()
    }

    pub(crate) fn user_message(&self) -> Option<String> {
        if self.warnings.is_empty() {
            None
        } else {
            Some(self.warnings.join("\n"))
        }
    }
}

pub(crate) struct ThemeManager;

impl ThemeManager {
    pub(crate) fn built_in_themes() -> &'static [BuiltInTheme] {
        &BUILT_IN_THEMES
    }

    pub(crate) fn find_theme(id: &str) -> BuiltInTheme {
        Self::built_in_themes()
            .iter()
            .copied()
            .find(|theme| theme.id == id)
            .unwrap_or(BUILT_IN_THEMES[0])
    }

    pub(crate) fn apply(preference: &ThemePreference) -> ThemeApplyReport {
        Self::apply_with_custom_css(preference, CustomCssLoad::Disabled)
    }

    pub(crate) fn apply_async(
        preference: ThemePreference,
        complete: impl FnOnce(ThemeApplyReport) + 'static,
    ) {
        install_desktop_signals();
        ACTIVE_PREFERENCE.with(|active| *active.borrow_mut() = Some(preference.clone()));
        apply_native_color_scheme(preference.mode);
        let generation = REQUEST_GENERATION.with(|current| {
            let next = current.get().wrapping_add(1);
            current.set(next);
            next
        });
        if !preference.custom_css_enabled() {
            complete(Self::apply(&preference));
            return;
        }
        // Resolve System on GTK's thread, before file I/O moves to a worker.
        let variant = effective_variant(preference.mode);
        let worker_preference = preference.clone();
        crate::ui::background_io::run(
            move || Self::load_custom_css(&worker_preference, variant),
            move |custom_css| {
                if let Some(report) = finish_css_read(generation, &preference, custom_css) {
                    complete(report);
                }
            },
        );
    }

    /// Read the effective custom stylesheet. This is blocking and must be
    /// called through `ui::background_io` in production.
    pub(crate) fn load_custom_css(
        preference: &ThemePreference,
        variant: ThemeVariant,
    ) -> CustomCssLoad {
        if !preference.custom_css_enabled() {
            return CustomCssLoad::Disabled;
        }
        let Some(path) = preference
            .custom_css_path_for_mode(match variant {
                ThemeVariant::Light => ThemeMode::Light,
                ThemeVariant::Dark => ThemeMode::Dark,
            })
            .cloned()
        else {
            return CustomCssLoad::MissingPath;
        };
        // Settings and config.json both take free text, and a relative path
        // would resolve against whatever directory SceneDeck was launched from.
        if !path.is_absolute() {
            return CustomCssLoad::Failed {
                path,
                error: fl!(LANGUAGE_LOADER, "theme-custom-css-path-not-absolute"),
            };
        }
        match crate::storage::small_file::read_to_string(
            &path,
            crate::storage::small_file::CSS_LIMIT,
        )
        .and_then(|css| {
            validate_custom_css(&css).map_err(|()| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    fl!(LANGUAGE_LOADER, "theme-custom-css-dependencies-forbidden"),
                )
            })?;
            Ok(css)
        }) {
            Ok(css) => CustomCssLoad::Loaded { path, css },
            Err(error) => CustomCssLoad::Failed {
                path,
                error: error.to_string(),
            },
        }
    }

    pub(crate) fn apply_with_custom_css(
        preference: &ThemePreference,
        custom_css: CustomCssLoad,
    ) -> ThemeApplyReport {
        apply_native_color_scheme(preference.mode);
        install_toplevel_theming();
        let variant = effective_variant(preference.mode);
        let theme = Self::find_theme(preference.selected_theme_id());

        let mut warnings = Vec::new();
        clear_active_providers();

        install_css_provider(BASE_CSS, "base app CSS", &mut warnings);
        install_css_provider(theme.css_for(variant), theme.id, &mut warnings);

        // Installed after the theme so that no built-in theme can reintroduce
        // motion the user has switched off, but before any user stylesheet, so
        // that someone writing their own CSS still has the last word.
        apply_native_motion(preference.motion);
        let motion = preference.motion.resolve(desktop_allows_animation());
        if let Some(css) = motion_css(motion) {
            install_css_provider(&css, "motion overrides", &mut warnings);
        }

        let custom_css_path = match custom_css {
            CustomCssLoad::Disabled => None,
            CustomCssLoad::MissingPath => {
                warnings.push(fl!(LANGUAGE_LOADER, "theme-custom-css-no-matching-file"));
                None
            }
            CustomCssLoad::Loaded { path, css } => {
                install_custom_css(&path, &css, theme.css_for(variant), &mut warnings);
                Some(path)
            }
            CustomCssLoad::Failed { path, error } => {
                warnings.push(fl!(
                    LANGUAGE_LOADER,
                    "theme-custom-css-read-failed",
                    path = path.display().to_string(),
                    err = error
                ));
                Some(path)
            }
        };

        ThemeApplyReport {
            theme_id: theme.id.to_string(),
            variant,
            custom_css_path,
            warnings,
        }
    }
}

/// Install a user stylesheet over the base and family CSS, unless it breaks a
/// rule that GTK would only report as a silently wrong render.
fn install_custom_css(
    path: &std::path::Path,
    css: &str,
    family_css: &str,
    warnings: &mut Vec<String>,
) {
    // Keep the boundary at installation too: preloaded callers must not
    // bypass the off-thread file loader's dependency policy.
    if validate_custom_css(css).is_err() {
        warnings.push(fl!(
            LANGUAGE_LOADER,
            "theme-custom-css-dependencies-forbidden"
        ));
    } else if let Some(names) = color_loops::find_color_loop(&[BASE_CSS, family_css, css]) {
        warnings.push(fl!(
            LANGUAGE_LOADER,
            "theme-custom-css-color-loop",
            colors = names.join(" -> ")
        ));
    } else {
        install_css_provider(css, &path.display().to_string(), warnings);
    }
}

/// Tokenization decodes CSS escapes and skips comments. Scan nested blocks too,
/// failing closed on malformed at-signs and excessive nesting before GTK sees it.
fn validate_custom_css(css: &str) -> Result<(), ()> {
    if css.len() > crate::storage::small_file::CSS_LIMIT {
        return Err(());
    }
    fn tokens(input: &mut cssparser::Parser<'_>) -> Result<(), cssparser::ParseError<()>> {
        use cssparser::Token;
        while !input.is_exhausted() {
            match input.next()?.clone() {
                Token::AtKeyword(name) if name.eq_ignore_ascii_case("import") => {
                    return Err(cssparser::ParseError::custom(()))
                }
                Token::Delim('@') | Token::UnquotedUrl(_) => {
                    return Err(cssparser::ParseError::custom(()))
                }
                Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                    return Err(cssparser::ParseError::custom(()))
                }
                token if token.is_parse_error() => return Err(cssparser::ParseError::custom(())),
                Token::Function(_)
                | Token::ParenthesisBlock
                | Token::SquareBracketBlock
                | Token::CurlyBracketBlock => input.parse_nested_block(tokens)?,
                _ => {}
            }
        }
        Ok(())
    }
    tokens(&mut cssparser::Parser::new(css)).map_err(|_| ())
}

fn finish_css_read(
    generation: u64,
    preference: &ThemePreference,
    css: CustomCssLoad,
) -> Option<ThemeApplyReport> {
    // A slower read must not reinstall a theme the user has already replaced.
    REQUEST_GENERATION
        .with(|current| current.get() == generation)
        .then(|| ThemeManager::apply_with_custom_css(preference, css))
}

/// Give every GTK window the root class as it is created, so dialogs and
/// secondary windows match the same `.scenedeck-root` rules as the main window
/// without each call site having to remember it.
fn install_toplevel_theming() {
    use gtk4::prelude::*;
    if TOPLEVEL_THEMING_INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    let toplevels = gtk4::Window::toplevels();
    mark_toplevels(&toplevels, 0, toplevels.n_items());
    toplevels.connect_items_changed(|toplevels, position, _removed, added| {
        mark_toplevels(toplevels, position, added);
    });
}

fn mark_toplevels(toplevels: &gio::ListModel, position: u32, count: u32) {
    use gtk4::prelude::*;
    for index in position..position.saturating_add(count) {
        if let Some(window) = toplevels.item(index).and_downcast::<gtk4::Widget>() {
            window.add_css_class(ROOT_CSS_CLASS);
        }
    }
}

fn install_desktop_signals() {
    if DESKTOP_SIGNALS_INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    adw::StyleManager::default().connect_dark_notify(|_| {
        if !UPDATING_NATIVE_COLOR_SCHEME.with(Cell::get) {
            refresh_system_color();
        }
    });
    if let Some(settings) = gtk4::Settings::default() {
        settings.connect_gtk_enable_animations_notify(|_| {
            if !UPDATING_NATIVE_MOTION.with(Cell::get) {
                refresh_desktop_motion();
            }
        });
    }
}

/// Keep native controls in the same mode as the app palette. Release only our
/// own override for System, leaving desktop-driven notifications authoritative.
fn apply_native_color_scheme(mode: ThemeMode) {
    let scheme = match mode {
        ThemeMode::Light => {
            NATIVE_COLOR_SCHEME_OVERRIDDEN.with(|active| active.set(true));
            adw::ColorScheme::ForceLight
        }
        ThemeMode::Dark => {
            NATIVE_COLOR_SCHEME_OVERRIDDEN.with(|active| active.set(true));
            adw::ColorScheme::ForceDark
        }
        ThemeMode::System => {
            if !NATIVE_COLOR_SCHEME_OVERRIDDEN.with(|active| active.replace(false)) {
                return;
            }
            adw::ColorScheme::Default
        }
    };
    let style = adw::StyleManager::default();
    if style.color_scheme() != scheme {
        // The resulting dark notification is part of this application, not a
        // second desktop preference change requiring another asynchronous read.
        UPDATING_NATIVE_COLOR_SCHEME.with(|updating| updating.set(true));
        style.set_color_scheme(scheme);
        UPDATING_NATIVE_COLOR_SCHEME.with(|updating| updating.set(false));
    }
}

/// GTK/libadwaita transitions are not CSS animations. Override the setting only
/// inside this process while Off is selected; releasing it lets GTK read the
/// current desktop preference again, including changes made while Off was set.
fn apply_native_motion(motion: MotionLevel) {
    let Some(settings) = gtk4::Settings::default() else {
        return;
    };
    let off = motion == MotionLevel::Off;
    if NATIVE_MOTION_OFF.with(|active| active.replace(off)) == off {
        return;
    }
    UPDATING_NATIVE_MOTION.with(|updating| updating.set(true));
    if off {
        settings.set_gtk_enable_animations(false);
    } else {
        settings.reset_property("gtk-enable-animations");
    }
    UPDATING_NATIVE_MOTION.with(|updating| updating.set(false));
}

fn refresh_system_color() {
    let Some(preference) = ACTIVE_PREFERENCE.with(|active| active.borrow().clone()) else {
        return;
    };
    if preference.mode == ThemeMode::System {
        apply_desktop_preference(preference);
    }
}

fn refresh_desktop_motion() {
    let Some(preference) = ACTIVE_PREFERENCE.with(|active| active.borrow().clone()) else {
        return;
    };
    apply_desktop_preference(preference);
}

fn apply_desktop_preference(preference: ThemePreference) {
    ThemeManager::apply_async(preference, |report| {
        for warning in report.warnings {
            tracing::warn!(%warning, "desktop theme change");
        }
    });
}

/// Every selector in `assets/scenedeck.css` that carries a looping animation.
///
/// This list is the switch behind the Motion setting: the Reduced and Off
/// levels emit a stylesheet that sets `animation: none` on exactly these
/// selectors. An animation added to the stylesheet but not added here would be
/// one the user has no way to stop, so the two are meant to be edited together.
const MOTION_ANIMATED_SELECTORS: &[&str] = &[
    ".scenedeck-sidebar-live-icon-streaming",
    ".scenedeck-top-streaming-icon-active",
    ".scenedeck-status-bar-live.scenedeck-status-bar-record",
    ".scenedeck-status-bar-live.scenedeck-status-bar-stream",
    ".obs-connecting",
    ".scenedeck-status-bar-dropped-active",
    ".scenedeck-content-header-streaming",
];

/// Selectors carrying one-shot transitions, which survive Reduced motion and
/// are dropped only at Off.
const MOTION_TRANSITION_SELECTORS: &[&str] = &[
    ".scene-card",
    ".scene-card-status-active",
    ".scene-card-status-preview",
    ".scene-card-hotkey",
    ".scenedeck-sidebar-list row",
    ".scenedeck-status-bar-item",
    ".scenedeck-status-bar-icon",
];

/// The stylesheet that steps the interface down to a motion level, or `None`
/// at `Full`, where the base stylesheet already describes what should happen.
///
/// `Reduced` stops the loops but keeps the short transitions, so a scene still
/// visibly *changes* to active without anything pulsing forever. `Off` removes
/// both.
fn motion_css(level: MotionLevel) -> Option<String> {
    if level.allows_looping() && level.allows_transitions() {
        return None;
    }

    let mut css = String::new();
    if !level.allows_looping() {
        css.push_str(&MOTION_ANIMATED_SELECTORS.join(",\n"));
        // `animation-name: none` alone leaves the element wherever the last
        // frame left it; resetting opacity guarantees it lands fully visible.
        css.push_str(" {\n    animation: none;\n    opacity: 1;\n}\n");
    }
    if !level.allows_transitions() {
        css.push_str(&MOTION_TRANSITION_SELECTORS.join(",\n"));
        css.push_str(" {\n    transition: none;\n}\n");
    }
    Some(css)
}

/// Whether the desktop itself still wants animation.
///
/// GNOME's "Reduce Animation" accessibility switch and the equivalent on other
/// desktops surface here as `gtk-enable-animations`. Treating it as authority
/// means a user who has already asked their whole desktop to calm down does not
/// also have to find SceneDeck's own setting.
fn desktop_allows_animation() -> bool {
    gtk4::Settings::default().is_none_or(|settings| settings.is_gtk_enable_animations())
}

fn effective_variant(mode: ThemeMode) -> ThemeVariant {
    match mode {
        ThemeMode::Light => ThemeVariant::Light,
        ThemeMode::Dark => ThemeVariant::Dark,
        ThemeMode::System => {
            if adw::StyleManager::default().is_dark() {
                ThemeVariant::Dark
            } else {
                ThemeVariant::Light
            }
        }
    }
}

fn clear_active_providers() {
    let Some(display) = gdk::Display::default() else {
        return;
    };

    ACTIVE_PROVIDERS.with(|providers| {
        let mut providers = providers.borrow_mut();
        for provider in providers.drain(..) {
            gtk4::style_context_remove_provider_for_display(&display, &provider);
        }
    });
}

fn install_css_provider(css: &str, label: &str, warnings: &mut Vec<String>) {
    let Some(display) = gdk::Display::default() else {
        warnings.push(fl!(
            LANGUAGE_LOADER,
            "theme-css-no-display",
            label = label.to_string()
        ));
        return;
    };

    let provider = CssProvider::new();
    let parse_errors = Rc::new(RefCell::new(Vec::<String>::new()));
    provider.connect_parsing_error({
        let parse_errors = Rc::clone(&parse_errors);
        let label = label.to_string();
        move |_, _, error| {
            parse_errors.borrow_mut().push(fl!(
                LANGUAGE_LOADER,
                "theme-css-parse-error",
                label = label.clone(),
                message = error.message().to_string()
            ));
        }
    });

    provider.load_from_data(css);
    warnings.extend(parse_errors.borrow().iter().cloned());
    if !parse_errors.borrow().is_empty() {
        return;
    }

    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    ACTIVE_PROVIDERS.with(|providers| providers.borrow_mut().push(provider));
}

macro_rules! built_in_themes {
    ($($id:literal, $name:literal, $description:literal, $light:expr, $dark:expr, $label:expr, $detail:expr);+ $(;)?) => {
        const THEME_COUNT: usize = [$($id),+].len();
        const BUILT_IN_THEMES: [BuiltInTheme; THEME_COUNT] = [
            $(
                BuiltInTheme {
                    id: $id,
                    name: $name,
                    description: $description,
                    light_css: $light,
                    dark_css: $dark,
                },
            )+
        ];

        fn theme_copy(id: &str) -> Option<(String, String)> {
            match id {
                $($id => Some(($label, $detail)),)+
                _ => None,
            }
        }
    };
}

built_in_themes! {
    "adwaita-default", "Adwaita Default", "Neutral styling that follows GNOME defaults.", include_str!("../../resources/themes/adwaita-default-light.css"), include_str!("../../resources/themes/adwaita-default-dark.css"), fl!(LANGUAGE_LOADER, "theme-adwaita-default-name"), fl!(LANGUAGE_LOADER, "theme-adwaita-default-desc");
    "scenedeck-dark", "SceneDeck Dark", "A reserved dark console theme for live operation.", include_str!("../../resources/themes/scenedeck-dark-light.css"), include_str!("../../resources/themes/scenedeck-dark-dark.css"), fl!(LANGUAGE_LOADER, "theme-scenedeck-dark-name"), fl!(LANGUAGE_LOADER, "theme-scenedeck-dark-desc");
    "scenedeck-light", "SceneDeck Light", "A crisp light console theme with restrained contrast.", include_str!("../../resources/themes/scenedeck-light-light.css"), include_str!("../../resources/themes/scenedeck-light-dark.css"), fl!(LANGUAGE_LOADER, "theme-scenedeck-light-name"), fl!(LANGUAGE_LOADER, "theme-scenedeck-light-desc");
    "obs", "OBS", "OBS Studio's default look, read through libadwaita.", include_str!("../../resources/themes/obs-light.css"), include_str!("../../resources/themes/obs-dark.css"), fl!(LANGUAGE_LOADER, "theme-obs-name"), fl!(LANGUAGE_LOADER, "theme-obs-desc");
    "obsidian", "Obsidian", "High-legibility graphite surfaces with cool accents.", include_str!("../../resources/themes/obsidian-light.css"), include_str!("../../resources/themes/obsidian-dark.css"), fl!(LANGUAGE_LOADER, "theme-obsidian-name"), fl!(LANGUAGE_LOADER, "theme-obsidian-desc");
    "nord", "Nord", "Cool blue-gray surfaces with frost-toned accents.", include_str!("../../resources/themes/nord-light.css"), include_str!("../../resources/themes/nord-dark.css"), fl!(LANGUAGE_LOADER, "theme-nord-name"), fl!(LANGUAGE_LOADER, "theme-nord-desc");
    "dracula-inspired", "Dracula Inspired", "A dark expressive palette using original CSS.", include_str!("../../resources/themes/dracula-inspired-light.css"), include_str!("../../resources/themes/dracula-inspired-dark.css"), fl!(LANGUAGE_LOADER, "theme-dracula-inspired-name"), fl!(LANGUAGE_LOADER, "theme-dracula-inspired-desc");
    "solarized-dark", "Solarized Dark", "Low-glare contrast with teal and amber accents.", include_str!("../../resources/themes/solarized-dark-light.css"), include_str!("../../resources/themes/solarized-dark-dark.css"), fl!(LANGUAGE_LOADER, "theme-solarized-dark-name"), fl!(LANGUAGE_LOADER, "theme-solarized-dark-desc");
    "high-contrast", "High Contrast", "Stronger outlines and contrast for critical controls.", include_str!("../../resources/themes/high-contrast-light.css"), include_str!("../../resources/themes/high-contrast-dark.css"), fl!(LANGUAGE_LOADER, "theme-high-contrast-name"), fl!(LANGUAGE_LOADER, "theme-high-contrast-desc");
    "stream-red", "Stream Red", "Broadcast-oriented red accents for live states.", include_str!("../../resources/themes/stream-red-light.css"), include_str!("../../resources/themes/stream-red-dark.css"), fl!(LANGUAGE_LOADER, "theme-stream-red-name"), fl!(LANGUAGE_LOADER, "theme-stream-red-desc");
    "studio-purple", "Studio Purple", "Controlled purple accents without overpowering surfaces.", include_str!("../../resources/themes/studio-purple-light.css"), include_str!("../../resources/themes/studio-purple-dark.css"), fl!(LANGUAGE_LOADER, "theme-studio-purple-name"), fl!(LANGUAGE_LOADER, "theme-studio-purple-desc");
    "ubuntu-violet", "Ubuntu Violet", "Ubuntu-inspired violet surfaces with a warm live accent.", include_str!("../../resources/themes/ubuntu-violet-light.css"), include_str!("../../resources/themes/ubuntu-violet-dark.css"), fl!(LANGUAGE_LOADER, "theme-ubuntu-violet-name"), fl!(LANGUAGE_LOADER, "theme-ubuntu-violet-desc");
}

mod color_loops;

#[cfg(test)]
mod bridge_tests;
#[cfg(test)]
mod tests;
