//! How tightly rows and controls are packed.

use crate::domain::kernel::string_enum::string_enum;

string_enum! {
    /// How tightly rows and controls are packed.
    pub(crate) enum UiDensity default Comfortable {
        Compact => "compact",
        Comfortable => "comfortable",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_ui_density_falls_back_to_comfortable() {
        let density: UiDensity = serde_json::from_str("\"future-density\"").unwrap();

        assert_eq!(density, UiDensity::Comfortable);
    }
}
