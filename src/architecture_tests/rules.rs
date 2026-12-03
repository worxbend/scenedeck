//! Module dependency rules, one topic per child module.

use super::scanner::Forbidden;

mod domain;
mod layers;
mod obs_boundary;
mod security;
mod state;
mod ui;

const GTK: &[Forbidden] = &[
    Forbidden::PathPrefix("gtk4"),
    Forbidden::PathPrefix("adw::"),
    Forbidden::PathPrefix("glib::"),
    Forbidden::PathPrefix("gio::"),
];

fn crate_modules(names: &[&'static str]) -> Vec<Forbidden<'static>> {
    names.iter().copied().map(Forbidden::PathPrefix).collect()
}
