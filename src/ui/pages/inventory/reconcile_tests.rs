//! When a refresh may patch the rendered page instead of rebuilding it.

use super::InventoryPresentation;
use crate::controller::state::RegistryStatus;
use crate::domain::appearance::language::Language;

fn presentation(registry_status: RegistryStatus) -> InventoryPresentation {
    InventoryPresentation {
        scope: Default::default(),
        epoch: 1,
        registry_generation: 1,
        registry_status,
        language: Language::System,
        rows: Vec::new(),
        has_inventory: true,
        filter: Default::default(),
        decks: Default::default(),
        stale: Vec::new(),
        retained: Vec::new(),
    }
}

#[test]
fn ready_rows_reconcile_into_ready_rows_in_the_same_scope() {
    let previous = presentation(RegistryStatus::Ready);
    let next = presentation(RegistryStatus::Ready);

    assert!(next.reconciles_from(&previous));
}

#[test]
fn loading_page_does_not_reconcile_into_ready_rows_at_the_same_generation() {
    let previous = presentation(RegistryStatus::Loading);
    let next = presentation(RegistryStatus::Ready);

    assert!(
        !next.reconciles_from(&previous),
        "a status page has no scene rows to patch"
    );
}

#[test]
fn ready_rows_do_not_reconcile_into_a_loading_page() {
    let previous = presentation(RegistryStatus::Ready);
    let next = presentation(RegistryStatus::Loading);

    assert!(!next.reconciles_from(&previous));
}

#[test]
fn language_change_does_not_reconcile() {
    let previous = presentation(RegistryStatus::Ready);
    let next = InventoryPresentation {
        language: Language::De,
        ..presentation(RegistryStatus::Ready)
    };

    assert!(!next.reconciles_from(&previous));
}

#[test]
#[ignore = "requires a disposable GTK display; no OBS or keyring access"]
fn native_registry_load_finishing_at_the_same_generation_rebuilds_the_scene_list() {
    crate::ui::native_test!(|| {
        use crate::domain::program::scene::Scene;
        use crate::ui::test_support::{navigation, pump};
        use adw::prelude::*;
        use std::time::Duration;
        let (nav, stack, _runtime, _events) = navigation();
        {
            let mut state = nav.state.borrow_mut();
            state.scene_inventory.scenes = vec![Scene {
                uuid: None,
                id: "Main".into(),
            }];
            state.show_registry.status = RegistryStatus::Loading;
        }
        let (page, refresh) = super::build(nav.clone());
        stack.add_named(&page, Some("inventory"));
        let window = gtk4::Window::builder()
            .default_width(640)
            .default_height(700)
            .child(&stack)
            .build();
        window.present();
        pump(Duration::from_millis(100));
        assert!(
            super::inventory_widget(&page, "inventory-scenes").is_none(),
            "a loading registry shows its status page"
        );
        nav.state.borrow_mut().show_registry.status = RegistryStatus::Ready;
        refresh();
        assert!(
            super::inventory_widget(&page, "inventory-scenes").is_some(),
            "finishing the load must render the scene list"
        );
        assert!(super::inventory_widget(&page, "scene-order-Main").is_some());
        window.destroy();
        pump(Duration::from_millis(120));
    });
}
