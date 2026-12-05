//! Inventory page — responsive scene list with local metadata and ordering.

use std::collections::HashSet;
use std::rc::Rc;

use adw::{prelude::*, ActionRow, PreferencesGroup};
use gtk4::{
    gdk, Align, Box as GtkBox, Button, ColorDialog, ColorDialogButton, DragSource, DropDown,
    DropTarget, FileDialog, FileFilter, Image, Label, MenuButton, Orientation, PolicyType, Popover,
    ScrolledWindow, SignalListItemFactory,
};

use crate::domain::{kernel::identity::SceneName, program::role::SceneRole};
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::{program, LocalizedLabel};
use crate::storage::registry::{
    parse_scene_accent, scene_accent_hex, write_registry_yaml_to_path, SceneEntry, SceneRegistry,
};
use crate::ui::markup;
use crate::ui::navigation::NavigationContext;
use crate::ui::persist::persist_registry;
use crate::ui::widgets::icon_picker;
use crate::ui::widgets::status_page::status_page;
use crate::ui::{index_of, string_list};

// ── Role index helpers ────────────────────────────────────────────────────────

// The role dropdown lists "Unassigned" first and then `SceneRole::ALL`, so a
// row's index is one more than the role's position. That offset used to be
// spelled out as two seven-arm tables, which had to be kept in step with each
// other, with `SceneRole::ALL`, and with the model built at the call site.
// Below it is stated once in each direction.

/// Dropdown row for a scene's current role. Row 0 is "Unassigned".
fn role_row(role: Option<SceneRole>) -> u32 {
    role.map_or(0, |role| index_of(&SceneRole::ALL, role) + 1)
}

/// The role a dropdown row selects, or `None` for "Unassigned".
///
/// Row 0 and anything past the end of the list — including the `u32::MAX` GTK
/// reports when nothing is selected — mean no role, matching what the table
/// this replaced did with its `_` arm.
fn role_at(row: u32) -> Option<SceneRole> {
    row.checked_sub(1)
        .and_then(|index| SceneRole::ALL.get(index as usize).copied())
}

// ── Public entry point ────────────────────────────────────────────────────────

#[derive(Clone, PartialEq, Eq)]
struct ScenePresentation {
    id: String,
    role: Option<SceneRole>,
    icon: Option<String>,
    accent: Option<String>,
    tags: Vec<String>,
    favorite: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct InventoryPresentation {
    scope: crate::domain::kernel::scope::ProductionScope,
    epoch: u64,
    registry_generation: u64,
    registry_status: crate::controller::state::RegistryStatus,
    language: crate::domain::appearance::language::Language,
    rows: Vec<ScenePresentation>,
    has_inventory: bool,
    filter: crate::storage::registry::SceneFilter,
    decks: std::collections::BTreeMap<String, crate::storage::registry::SceneFilter>,
    stale: Vec<(String, Option<SceneRole>)>,
    retained: Vec<crate::storage::registry::RetainedScene>,
}

impl InventoryPresentation {
    fn read(nav: &NavigationContext) -> Self {
        let state = nav.state.borrow();
        let ids: HashSet<&str> = state
            .scene_inventory
            .scenes
            .iter()
            .map(|scene| scene.id.as_str())
            .collect();
        let rows = state
            .registry
            .ordered_scene_ids(
                state
                    .scene_inventory
                    .scenes
                    .iter()
                    .map(|scene| scene.id.as_str()),
            )
            .into_iter()
            .filter(|id| state.registry.scene_matches_filter(id))
            .map(|id| {
                let entry = state.registry.scenes.get(&id);
                ScenePresentation {
                    role: entry.and_then(|entry| entry.role),
                    icon: entry.and_then(|entry| entry.icon.clone()),
                    accent: entry.and_then(|entry| entry.accent_color.clone()),
                    tags: entry.map(|entry| entry.tags.clone()).unwrap_or_default(),
                    favorite: entry.is_some_and(|entry| entry.favorite),
                    id,
                }
            })
            .collect();
        let mut stale: Vec<_> = state
            .registry
            .scenes
            .iter()
            .filter(|(id, _)| !ids.contains(id.as_str()))
            .map(|(id, entry)| (id.clone(), entry.role))
            .collect();
        stale.sort_by(|left, right| left.0.cmp(&right.0));
        Self {
            scope: state.workflow_scope().clone(),
            epoch: state.workspace.epoch.get(),
            registry_generation: state.show_registry.generation.get(),
            registry_status: state.show_registry.status.clone(),
            language: state.config.language,
            rows,
            has_inventory: !state.scene_inventory.scenes.is_empty(),
            filter: state.registry.scene_filter.clone(),
            decks: state.registry.decks.clone(),
            stale,
            retained: state.registry.retained_scenes.clone(),
        }
    }

    /// Whether the page rendered from `previous` can be patched to show `self`.
    /// Only a ready registry renders scene rows; other statuses render none.
    fn reconciles_from(&self, previous: &Self) -> bool {
        use crate::controller::state::RegistryStatus::Ready;
        previous.scope == self.scope
            && previous.epoch == self.epoch
            && previous.registry_generation == self.registry_generation
            && previous.registry_status == Ready
            && self.registry_status == Ready
            && previous.language == self.language
            && previous.has_inventory
            && self.has_inventory
    }
}

pub(crate) fn build(nav: NavigationContext) -> (gtk4::Widget, Rc<dyn Fn()>) {
    let container = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .vexpand(true)
        .hexpand(true)
        .build();
    container.add_css_class("app-page");
    container.add_css_class("inventory-page");
    let rendered = std::cell::RefCell::new(None::<InventoryPresentation>);
    let compact = glib::WeakRef::<adw::Breakpoint>::new();
    let refresh: Rc<dyn Fn()> = Rc::new({
        let container = container.downgrade();
        move || {
            let Some(container) = container.upgrade() else {
                return;
            };
            let next = InventoryPresentation::read(&nav);
            let previous = rendered.borrow().clone();
            if previous.as_ref() == Some(&next) {
                return;
            }
            let patched = previous
                .as_ref()
                .filter(|previous| next.reconciles_from(previous))
                .zip(compact.upgrade())
                .and_then(|(previous, compact)| {
                    update_rows(&container, &nav, previous, &next, &compact)
                });
            if patched.is_none() {
                crate::ui::rebuild_page(&container, |container| {
                    populate(container, &nav, &compact)
                });
            }
            *rendered.borrow_mut() = Some(next);
        }
    });
    // Local reorder/import/removal actions and OBS readbacks share one reconciler.
    let actions = gio::SimpleActionGroup::new();
    let action = gio::SimpleAction::new("refresh", None);
    action.connect_activate({
        let refresh = refresh.clone();
        move |_, _| refresh()
    });
    actions.add_action(&action);
    container.insert_action_group("inventory", Some(&actions));
    refresh();
    container.connect_map({
        let refresh = refresh.clone();
        move |_| refresh()
    });
    (container.upcast(), refresh)
}

fn rebuild(container: &GtkBox, _nav: &NavigationContext) {
    container
        .activate_action("inventory.refresh", None)
        .expect("Inventory refresh action");
}

fn inventory_widget(root: &impl IsA<gtk4::Widget>, name: &str) -> Option<gtk4::Widget> {
    let root = root.as_ref();
    if root.widget_name() == name {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = inventory_widget(&widget, name) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// Patches the rendered scene list in place. Returns `None` when the page lacks
/// a widget the patch needs; the caller then rebuilds the whole page.
fn update_rows(
    container: &GtkBox,
    nav: &NavigationContext,
    previous: &InventoryPresentation,
    next: &InventoryPresentation,
    compact: &adw::Breakpoint,
) -> Option<()> {
    let nav = &nav.registry_scoped();
    let list = inventory_widget(container, "inventory-scenes")?
        .downcast::<gtk4::ListBox>()
        .ok()?;
    if let Some(controls) = inventory_widget(container, "scene-deck-controls") {
        crate::ui::widgets::deck_controls::sync(&controls);
    }
    if let Some(empty) = inventory_widget(container, "deck-no-results") {
        empty.set_visible(next.rows.is_empty());
    }
    if let Some(hint) = inventory_widget(container, "deck-reorder-hint") {
        hint.set_visible(next.filter.is_active());
    }
    let ordered = {
        let state = nav.state.borrow();
        state.registry.ordered_scene_ids(
            state
                .scene_inventory
                .scenes
                .iter()
                .map(|scene| scene.id.as_str()),
        )
    };
    let order_changed = previous
        .rows
        .iter()
        .map(|row| &row.id)
        .ne(next.rows.iter().map(|row| &row.id));
    let mut existing = std::collections::HashMap::new();
    let mut child = list.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if let Some(id) = widget.widget_name().strip_prefix("scene-order-") {
            existing.insert(id.to_string(), widget.downcast::<gtk4::ListBoxRow>().ok()?);
        }
    }
    let desired: std::collections::HashMap<_, _> =
        next.rows.iter().map(|row| (row.id.as_str(), row)).collect();
    for row in &previous.rows {
        let replace = desired
            .get(row.id.as_str())
            .is_none_or(|next| next.icon != row.icon || next.accent != row.accent);
        if replace {
            if let Some(row) = existing.remove(&row.id) {
                list.remove(&row);
            }
        }
    }
    for (position, scene) in next.rows.iter().enumerate() {
        if let Some(row) = existing.remove(&scene.id) {
            if row.index() != position as i32 {
                list.remove(&row);
                list.insert(&row, position as i32);
            }
            let selector = inventory_widget(&row, &format!("inventory-role-{}", scene.id))?
                .downcast::<DropDown>()
                .ok()?;
            if selector.selected() != role_row(scene.role) {
                selector.set_selected(role_row(scene.role));
            }
            if let Some(label) = inventory_widget(&row, &format!("inventory-curation-{}", scene.id))
                .and_then(|widget| widget.downcast::<Label>().ok())
            {
                let text = scene_curation_label(&scene.tags, scene.favorite);
                label.set_text(&text);
                label.set_visible(!text.is_empty());
            }
            if let Some(drag) = inventory_widget(&row, &format!("inventory-drag-{}", scene.id)) {
                drag.set_sensitive(!next.filter.is_active());
            }
            if order_changed || previous.filter != next.filter {
                let options = inventory_widget(&row, &format!("inventory-options-{}", scene.id))?;
                let controls = options.parent()?.downcast::<GtkBox>().ok()?;
                controls.remove(&options);
                controls.append(&build_scene_options(&scene.id, &ordered, nav, container));
            }
        } else {
            list.insert(
                &build_scene_row(&scene.id, &ordered, nav, container, compact),
                position as i32,
            );
        }
    }
    if previous.stale != next.stale || previous.retained != next.retained {
        let page = inventory_widget(container, "inventory-content")?
            .downcast::<GtkBox>()
            .ok()?;
        if let Some(stale) = inventory_widget(&page, "inventory-stale") {
            page.remove(&stale);
        }
        let state = nav.state.borrow();
        let group = build_stale_group(&state.scene_inventory, &state.registry, container, nav);
        drop(state);
        if let Some(group) = group {
            page.append(&group);
        }
    }
    Some(())
}

// ── Page population ───────────────────────────────────────────────────────────

fn populate(
    container: &GtkBox,
    nav: &NavigationContext,
    compact_ref: &glib::WeakRef<adw::Breakpoint>,
) {
    container.append(&build_registry_save_status());
    if let Some(message) = crate::ui::persist::registry_availability_message(nav) {
        let status = status_page(
            "view-list-symbolic",
            &fl!(LANGUAGE_LOADER, "workspace-curation-title"),
            &message,
        );
        if matches!(
            nav.state.borrow().show_registry.status,
            crate::controller::state::RegistryStatus::Failed(_)
        ) {
            let retry = Button::with_label(&fl!(LANGUAGE_LOADER, "workspace-curation-retry"));
            let nav = nav.clone();
            retry.connect_clicked(move |_| {
                nav.dispatch(crate::controller::command::AppCommand::RefreshData)
            });
            status.set_child(Some(&retry));
        }
        container.append(&status);
        return;
    }
    let bound = nav.registry_scoped();
    let nav = &bound;
    let inventory = nav.state.borrow().scene_inventory.clone();

    // Empty state — OBS not yet connected or no scenes.
    if inventory.scenes.is_empty() {
        container.append(&status_page(
            "view-list-symbolic",
            &fl!(LANGUAGE_LOADER, "inventory-empty-state-title"),
            &fl!(LANGUAGE_LOADER, "inventory-empty-state-description"),
        ));
        return;
    }

    let registry = nav.state.borrow().registry.clone();

    let compact = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        720.0,
        adw::LengthUnit::Sp,
    ));
    compact_ref.set(Some(&compact));
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.set_widget_name("inventory-content");
    page.set_margin_start(16);
    page.set_margin_end(16);
    page.set_margin_top(16);
    page.set_margin_bottom(24);
    page.append(&build_yaml_actions_row(container, nav, &compact));

    let title = inventory_label(&fl!(LANGUAGE_LOADER, "inventory-scenes-group-title"));
    title.add_css_class("heading");
    page.append(&title);
    let description = inventory_label(&fl!(LANGUAGE_LOADER, "inventory-scenes-group-description"));
    description.add_css_class("dim-label");
    page.append(&description);
    page.append(&crate::ui::widgets::deck_controls::build(nav, {
        let container = container.downgrade();
        let nav = nav.clone();
        move || {
            if let Some(container) = container.upgrade() {
                rebuild(&container, &nav);
            }
        }
    }));
    let reorder_hint = inventory_label(&fl!(LANGUAGE_LOADER, "deck-reorder-hint"));
    reorder_hint.set_widget_name("deck-reorder-hint");
    reorder_hint.set_visible(registry.scene_filter.is_active());
    reorder_hint.add_css_class("dim-label");
    page.append(&reorder_hint);

    // A single native breakpoint controls the page, in text-relative units.
    // GTK's boxes retain the very same widgets/focus as rows stack; no copies,
    // reparenting, per-row timers, column sizing or config writes are involved.
    // Give the bin an explicit minimal allocation; content keeps its natural
    // height inside the vertical scrolling viewport.
    let responsive = adw::BreakpointBin::builder()
        .width_request(1)
        .height_request(1)
        .vexpand(true)
        .build();
    let ordered_scene_ids =
        registry.ordered_scene_ids(inventory.scenes.iter().map(|scene| scene.id.as_str()));
    let scenes = gtk4::ListBox::new();
    scenes.set_widget_name("inventory-scenes");
    scenes.set_selection_mode(gtk4::SelectionMode::None);
    scenes.add_css_class("boxed-list");
    scenes.add_css_class("inventory-list");
    let mut matching = 0;
    for scene_id in ordered_scene_ids
        .iter()
        .filter(|id| registry.scene_matches_filter(id))
    {
        matching += 1;
        scenes.append(&build_scene_row(
            scene_id,
            &ordered_scene_ids,
            nav,
            container,
            &compact,
        ));
    }
    page.append(&scenes);
    let empty = inventory_label(&fl!(LANGUAGE_LOADER, "deck-no-results"));
    empty.set_widget_name("deck-no-results");
    empty.set_visible(matching == 0);
    page.append(&empty);
    if let Some(stale_group) = build_stale_group(&inventory, &registry, container, nav) {
        page.append(&stale_group);
    }
    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .child(&page)
        .build();
    scroll.set_widget_name("inventory-scroll");
    responsive.set_child(Some(&scroll));
    preserve_breakpoint_focus(&responsive);
    responsive.add_breakpoint(compact);
    container.append(&responsive);
}

/// BreakpointBin temporarily hides its child while changing layouts. Remember
/// the editor before that hide, rather than its transient fallback focus, and
/// restore it on the frame that makes the child visible again.
fn preserve_breakpoint_focus(bin: &adw::BreakpointBin) {
    let focused = Rc::new(glib::WeakRef::<gtk4::Widget>::new());
    let transitioning = Rc::new(std::cell::Cell::new(false));
    let subscription = Rc::new(std::cell::RefCell::new(
        None::<(glib::WeakRef<gtk4::Window>, glib::SignalHandlerId)>,
    ));
    bin.connect_map({
        let focused = focused.clone();
        let transitioning = transitioning.clone();
        let subscription = subscription.clone();
        move |bin| {
            let Some(window) = bin.root().and_downcast::<gtk4::Window>() else {
                return;
            };
            let handler = window.connect_focus_widget_notify({
                let bin = bin.downgrade();
                let focused = focused.clone();
                let transitioning = transitioning.clone();
                move |window| {
                    let Some(bin) = bin.upgrade() else {
                        return;
                    };
                    if transitioning.get()
                        || bin.child().is_some_and(|child| !child.is_child_visible())
                    {
                        return;
                    }
                    let focus = gtk4::prelude::RootExt::focus(window)
                        .filter(|widget| widget.is_ancestor(&bin));
                    focused.set(focus.as_ref());
                }
            });
            *subscription.borrow_mut() = Some((window.downgrade(), handler));
        }
    });
    bin.connect_unmap({
        let subscription = subscription.clone();
        move |_| {
            if let Some((window, handler)) = subscription.borrow_mut().take() {
                if let Some(window) = window.upgrade() {
                    window.disconnect(handler);
                }
            }
        }
    });
    bin.connect_current_breakpoint_notify(move |bin| {
        if transitioning.replace(true) {
            return;
        }
        let focused = focused.clone();
        let transitioning = transitioning.clone();
        bin.add_tick_callback(move |bin, _| {
            if bin.child().is_some_and(|child| !child.is_child_visible()) {
                return glib::ControlFlow::Continue;
            }
            if let Some(focus) = focused.upgrade() {
                focus.grab_focus();
            }
            transitioning.set(false);
            glib::ControlFlow::Break
        });
    });
}

/// Persistence is application-owned; this view observes it weakly and can be
/// torn down during a save without dropping accepted intent or retry evidence.
fn build_registry_save_status() -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.set_widget_name("inventory-registry-save-status");
    let label = inventory_label("");
    let retry = Button::with_label(&fl!(LANGUAGE_LOADER, "window-connect-btn-retry"));
    retry.set_widget_name("inventory-registry-save-retry");
    retry.connect_clicked(|_| {
        crate::ui::persist::retry_registry_writes();
    });
    row.append(&label);
    row.append(&retry);
    let refresh = {
        let row = row.downgrade();
        let label = label.downgrade();
        let retry = retry.downgrade();
        move || {
            let (Some(row), Some(label), Some(retry)) =
                (row.upgrade(), label.upgrade(), retry.upgrade())
            else {
                return glib::ControlFlow::Break;
            };
            match crate::ui::persist::registry_save_status() {
                crate::ui::persist::RegistrySaveStatus::Saved => row.set_visible(false),
                crate::ui::persist::RegistrySaveStatus::Saving => {
                    label.set_text(&fl!(LANGUAGE_LOADER, "live-button-working"));
                    retry.set_sensitive(false);
                    row.set_visible(true);
                }
                crate::ui::persist::RegistrySaveStatus::Failed(error) => {
                    label.set_text(&fl!(
                        LANGUAGE_LOADER,
                        "settings-failed-to-save",
                        err = error
                    ));
                    retry.set_sensitive(true);
                    row.set_visible(true);
                }
            }
            glib::ControlFlow::Continue
        }
    };
    refresh();
    glib::timeout_add_local(std::time::Duration::from_millis(100), refresh);
    row
}

fn scene_curation_label(tags: &[String], favorite: bool) -> String {
    let mut parts = Vec::new();
    if favorite {
        parts.push(fl!(LANGUAGE_LOADER, "inventory-scene-favorite"));
    }
    if !tags.is_empty() {
        parts.push(tags.join(", "));
    }
    parts.join(" · ")
}

/// Literal, height-for-width labels also wrap unbroken OBS names.
fn inventory_label(text: &str) -> Label {
    Label::builder()
        .label(text)
        .use_markup(false)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .width_chars(1)
        .hexpand(true)
        .build()
}

fn build_scene_row(
    scene_id: &str,
    ordered: &[String],
    nav: &NavigationContext,
    container: &GtkBox,
    compact: &adw::Breakpoint,
) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::builder()
        .activatable(false)
        .focusable(true)
        .build();
    row.set_widget_name(&format!("scene-order-{scene_id}"));
    row.add_css_class("inventory-scene-row");
    let layout = GtkBox::new(Orientation::Horizontal, 12);
    layout.set_widget_name(&format!("inventory-row-layout-{scene_id}"));
    let identity = GtkBox::new(Orientation::Horizontal, 8);
    identity.set_hexpand(true);
    let drag = install_scene_reordering(&row, scene_id, nav, container);
    identity.append(&drag);
    let picker = icon_picker::build(
        nav.state.borrow().registry.scene_icon(scene_id),
        &fl!(LANGUAGE_LOADER, "inventory-scene-icon-tooltip"),
        icon_picker::PickerDisplay::CurrentIcon,
        {
            let nav = nav.clone();
            let scene_id = scene_id.to_string();
            move |icon| set_scene_icon(&nav, &scene_id, icon.as_deref())
        },
    );
    picker.set_valign(Align::Center);
    picker.set_widget_name(&format!("inventory-icon-{scene_id}"));
    identity.append(&picker);
    let text = GtkBox::new(Orientation::Vertical, 4);
    text.set_hexpand(true);
    let name = inventory_label(scene_id);
    name.set_widget_name(&format!("inventory-name-{scene_id}"));
    name.set_tooltip_text(Some(scene_id));
    name.add_css_class("heading");
    let role = nav
        .state
        .borrow()
        .registry
        .scenes
        .get(scene_id)
        .and_then(|entry| entry.role);
    let description = inventory_label(
        &role
            .map(program::role_description)
            .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "inventory-no-role-assigned")),
    );
    description.set_widget_name(&format!("inventory-description-{scene_id}"));
    description.add_css_class("dim-label");
    text.append(&name);
    text.append(&description);
    let entry = nav
        .state
        .borrow()
        .registry
        .scenes
        .get(scene_id)
        .cloned()
        .unwrap_or_default();
    let curation_text = scene_curation_label(&entry.tags, entry.favorite);
    let curation = inventory_label(&curation_text);
    curation.set_widget_name(&format!("inventory-curation-{scene_id}"));
    curation.set_visible(!curation_text.is_empty());
    curation.add_css_class("caption");
    text.append(&curation);
    identity.append(&text);
    layout.append(&identity);

    let controls = GtkBox::new(Orientation::Horizontal, 8);
    controls.set_valign(Align::Center);
    let role = build_role_cell(scene_id, nav);
    role.set_hexpand(true);
    role.connect_selected_notify({
        let description = description.downgrade();
        move |dropdown| {
            if let Some(description) = description.upgrade() {
                description.set_text(
                    &role_at(dropdown.selected())
                        .map(program::role_description)
                        .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "inventory-no-role-assigned")),
                );
            }
        }
    });
    controls.append(&role);
    controls.append(&build_scene_options(scene_id, ordered, nav, container));
    layout.append(&controls);
    compact.add_setter(
        &layout,
        "orientation",
        Some(&Orientation::Vertical.to_value()),
    );
    row.set_child(Some(&layout));
    row
}

fn build_role_cell(scene_id: &str, nav: &NavigationContext) -> DropDown {
    let role = nav
        .state
        .borrow()
        .registry
        .scenes
        .get(scene_id)
        .and_then(|entry| entry.role);
    let mut labels = vec![program::unassigned_role_label()];
    labels.extend(SceneRole::ALL.iter().map(|role| role.label()));
    let dropdown = DropDown::builder()
        .model(&string_list(&labels))
        .selected(role_row(role))
        .valign(Align::Center)
        .build();
    dropdown.add_css_class("scenedeck-dropdown");
    dropdown.add_css_class("inventory-role-selector");
    dropdown.set_widget_name(&format!("inventory-role-{scene_id}"));
    let factory = SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk4::ListItem>().unwrap();
        let label = Label::builder()
            .xalign(0.0)
            .wrap(true)
            .width_chars(1)
            .wrap_mode(gtk4::pango::WrapMode::WordChar)
            .build();
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, item| {
        let item = item.downcast_ref::<gtk4::ListItem>().unwrap();
        let label = item.child().and_downcast::<Label>().unwrap();
        let value = item.item().and_downcast::<gtk4::StringObject>().unwrap();
        label.set_label(value.string().as_str());
    });
    dropdown.set_factory(Some(&factory));
    dropdown.set_list_factory(Some(&factory));
    let description = role
        .map(program::role_description)
        .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "inventory-no-role-assigned"));
    dropdown.set_tooltip_text(Some(&description));
    let accessible_name = format!(
        "{} — {scene_id}",
        fl!(LANGUAGE_LOADER, "inventory-role-column")
    );
    dropdown.update_property(&[gtk4::accessible::Property::Label(&accessible_name)]);
    dropdown.connect_selected_notify({
        let scene_id = scene_id.to_string();
        let nav = nav.clone();
        move |row| handle_scene_role_change(row, &scene_id, &nav)
    });
    dropdown
}

fn build_scene_options(
    scene_id: &str,
    ordered: &[String],
    nav: &NavigationContext,
    container: &GtkBox,
) -> MenuButton {
    let label = fl!(LANGUAGE_LOADER, "inventory-scene-options", scene = scene_id);
    let button = MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text(&label)
        .build();
    button.update_property(&[gtk4::accessible::Property::Label(&label)]);
    button.set_widget_name(&format!("inventory-options-{scene_id}"));
    button.add_css_class("flat");
    let content = GtkBox::new(Orientation::Vertical, 8);
    content.add_css_class("inventory-row-options");
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    let appearance = GtkBox::new(Orientation::Horizontal, 8);
    let registry = nav.state.borrow().registry.clone();
    let (accent, clear) = build_accent_controls(scene_id, &registry, nav);
    appearance.append(&accent);
    appearance.append(&clear);
    content.append(&appearance);
    let entry = registry.scenes.get(scene_id).cloned().unwrap_or_default();
    let favorite = gtk4::CheckButton::with_label(&fl!(LANGUAGE_LOADER, "inventory-scene-favorite"));
    favorite.set_widget_name(&format!("inventory-favorite-{scene_id}"));
    favorite.set_active(entry.favorite);
    favorite.connect_toggled({
        let nav = nav.clone();
        let id = scene_id.to_owned();
        let container = container.downgrade();
        move |button| {
            persist_registry(&nav, "scene favorite", |registry| {
                registry.set_scene_favorite(&id, button.is_active())
            });
            if let Some(container) = container.upgrade() {
                rebuild(&container, &nav);
            }
        }
    });
    content.append(&favorite);
    content.append(&inventory_label(&fl!(
        LANGUAGE_LOADER,
        "inventory-scene-tags"
    )));
    let tags = gtk4::Entry::new();
    tags.set_text(&entry.tags.join(", "));
    tags.set_width_chars(18);
    tags.set_max_width_chars(24);
    tags.set_widget_name(&format!("inventory-tags-{scene_id}"));
    tags.update_property(&[gtk4::accessible::Property::Label(&fl!(
        LANGUAGE_LOADER,
        "inventory-scene-tags"
    ))]);
    content.append(&tags);
    let apply = Button::with_label(&fl!(LANGUAGE_LOADER, "inventory-apply-tags"));
    apply.set_widget_name(&format!("inventory-apply-tags-{scene_id}"));
    apply.connect_clicked({
        let nav = nav.clone();
        let id = scene_id.to_owned();
        let tags = tags.downgrade();
        let container = container.downgrade();
        move |_| {
            let Some(tags) = tags.upgrade() else {
                return;
            };
            persist_registry(&nav, "scene tags", |registry| {
                registry.set_scene_tags(&id, tags.text().split(',').map(str::to_owned))
            });
            if nav.registry_is_current() {
                let value = nav
                    .state
                    .borrow()
                    .registry
                    .scenes
                    .get(&id)
                    .map(|entry| entry.tags.join(", "))
                    .unwrap_or_default();
                tags.set_text(&value);
            }
            if let Some(container) = container.upgrade() {
                rebuild(&container, &nav);
            }
        }
    });
    content.append(&apply);
    let position = ordered.iter().position(|id| id == scene_id).unwrap();
    for down in [false, true] {
        let target = if down {
            position.checked_add(1)
        } else {
            position.checked_sub(1)
        }
        .and_then(|index| ordered.get(index))
        .cloned();
        let label = if down {
            fl!(LANGUAGE_LOADER, "inventory-move-down", scene = scene_id)
        } else {
            fl!(LANGUAGE_LOADER, "inventory-move-up", scene = scene_id)
        };
        let move_label = inventory_label(&label);
        move_label.set_max_width_chars(20);
        let move_button = Button::builder()
            .child(&move_label)
            .sensitive(target.is_some() && !registry.scene_filter.is_active())
            .build();
        move_button.set_widget_name(&format!(
            "inventory-move-{}-{scene_id}",
            if down { "down" } else { "up" }
        ));
        move_button.connect_clicked({
            let nav = nav.clone();
            let container = container.downgrade();
            let source = scene_id.to_string();
            move |_| {
                let Some(target) = target.as_ref() else {
                    return;
                };
                if !reorder_scenes(&nav, &source, target, down) {
                    return;
                }
                let nav = nav.clone();
                let container = container.clone();
                let name = format!("scene-order-{source}");
                glib::idle_add_local_once(move || {
                    if let Some(container) = container.upgrade() {
                        rebuild(&container, &nav);
                        focus_named_row(container.upcast_ref(), &name);
                    }
                });
            }
        });
        content.append(&move_button);
    }
    let popover = Popover::new();
    popover.set_child(Some(&content));
    button.set_popover(Some(&popover));
    button
}

/// The accent-colour picker for one scene row, and its clear button.
///
/// The two are built together because they drive each other: choosing a colour
/// enables the clear button, and clearing puts an empty picker back in place.
fn build_accent_controls(
    scene_id: &str,
    registry: &SceneRegistry,
    nav: &NavigationContext,
) -> (GtkBox, Button) {
    let current_accent = registry
        .scenes
        .get(scene_id)
        .and_then(|entry| entry.accent_color.as_deref())
        .map(str::to_owned);

    let clear_accent_button = Button::builder()
        .icon_name("edit-clear-symbolic")
        .tooltip_text(fl!(LANGUAGE_LOADER, "inventory-accent-clear-tooltip"))
        .valign(Align::Center)
        .sensitive(
            registry
                .scenes
                .get(scene_id)
                .and_then(|entry| entry.accent_color.as_ref())
                .is_some(),
        )
        .build();
    clear_accent_button.add_css_class("flat");

    let accent_box = GtkBox::new(Orientation::Horizontal, 0);
    let accent_button = build_accent_button(
        scene_id,
        current_accent.as_deref(),
        nav,
        &clear_accent_button,
    );
    accent_box.append(&accent_button);

    clear_accent_button.connect_clicked({
        let scene_id = scene_id.to_string();
        let nav = nav.clone();
        let accent_box = accent_box.downgrade();
        move |clear_accent_button| {
            let Some(accent_box) = accent_box.upgrade() else {
                return;
            };
            if set_scene_accent(&nav, &scene_id, None) {
                if let Some(previous_picker) = accent_box.first_child() {
                    accent_box.remove(&previous_picker);
                }
                let unset_picker = build_accent_button(&scene_id, None, &nav, clear_accent_button);
                accent_box.append(&unset_picker);
                clear_accent_button.set_sensitive(false);
            }
        }
    });

    (accent_box, clear_accent_button)
}

/// Make one scene row draggable, and a drop target for the others.
///
/// Returns the drag handle for the caller to place; the drop target is
/// attached to the whole row, so a scene can be dropped anywhere on it.
/// Whether it lands before or after depends on which half of the row the
/// pointer is in when it is released.
fn install_scene_reordering(
    row: &impl IsA<gtk4::Widget>,
    scene_id: &str,
    nav: &NavigationContext,
    container: &GtkBox,
) -> Image {
    let drag_handle = Image::from_icon_name("list-drag-handle-symbolic");
    drag_handle.set_tooltip_text(Some(&fl!(LANGUAGE_LOADER, "inventory-drag-tooltip")));
    drag_handle.set_valign(Align::Center);
    drag_handle.set_widget_name(&format!("inventory-drag-{scene_id}"));
    drag_handle.set_sensitive(!nav.state.borrow().registry.scene_filter.is_active());
    drag_handle.add_css_class("dim-label");

    let drag_source = DragSource::builder().actions(gdk::DragAction::MOVE).build();
    drag_source.connect_prepare({
        let scene_id = scene_id.to_string();
        move |_, _, _| Some(gdk::ContentProvider::for_value(&scene_id.to_value()))
    });
    drag_handle.add_controller(drag_source);

    let drop_target = DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
    drop_target.connect_drop({
        let target_scene_id = scene_id.to_string();
        let nav = nav.clone();
        let container = container.downgrade();
        move |target, value, _, y| {
            let Ok(source_scene_id) = value.get::<String>() else {
                return false;
            };
            let insert_after = target
                .widget()
                .is_some_and(|widget| y >= f64::from(widget.height()) / 2.0);
            if !reorder_scenes(&nav, &source_scene_id, &target_scene_id, insert_after) {
                return false;
            }
            glib::idle_add_local_once({
                let nav = nav.clone();
                let container = container.clone();
                move || {
                    if let Some(container) = container.upgrade() {
                        rebuild(&container, &nav);
                    }
                }
            });
            true
        }
    });
    row.add_controller(drop_target);

    drag_handle
}

/// Build the group listing registry entries whose scene is gone from OBS.
///
/// Returns `None` when nothing is stale, so the caller adds no empty group.
///
/// An entry goes stale when a scene is deleted, its identity is unknown, or
/// has a rename collision with existing metadata. Observed, unambiguous renames
/// move the registry entry; other old names remain available for review.
fn build_stale_group(
    inventory: &crate::domain::program::scene::SceneInventory,
    registry: &SceneRegistry,
    container: &GtkBox,
    nav: &NavigationContext,
) -> Option<PreferencesGroup> {
    let obs_ids: HashSet<&str> = inventory.scenes.iter().map(|s| s.id.as_str()).collect();

    let mut stale: Vec<(
        String,
        SceneEntry,
        Option<crate::storage::registry::RetainedScene>,
    )> = registry
        .scenes
        .iter()
        .filter(|(name, _)| !obs_ids.contains(name.as_str()))
        .map(|(n, e)| (n.clone(), e.clone(), None))
        .collect();
    stale.extend(registry.retained_scenes.iter().map(|record| {
        (
            record.name.clone(),
            record.entry.clone().unwrap_or_default(),
            Some(record.clone()),
        )
    }));
    if stale.is_empty() {
        return None;
    }
    stale.sort_by(|(a, _, _), (b, _, _)| a.cmp(b));

    let stale_group = markup::literal_described_group(
        &fl!(LANGUAGE_LOADER, "inventory-stale-group-title"),
        &fl!(LANGUAGE_LOADER, "inventory-stale-group-description"),
    );
    stale_group.set_widget_name("inventory-stale");

    for (entry_name, entry, retained) in stale {
        let stale_row = markup::plain_action_row()
            .subtitle(if retained.is_some() {
                fl!(
                    LANGUAGE_LOADER,
                    "inventory-retained-identity",
                    role = program::role_label_or_unassigned(entry.role)
                )
            } else {
                program::role_label_or_unassigned(entry.role)
            })
            .build();
        // Apply untrusted text only after literal rendering is established.
        stale_row.set_title(&entry_name);

        let remove_btn = Button::builder()
            .icon_name("list-remove-symbolic")
            .tooltip_text(fl!(LANGUAGE_LOADER, "inventory-remove-stale-tooltip"))
            .valign(Align::Center)
            .build();
        remove_btn.add_css_class("flat");
        remove_btn.add_css_class("destructive-action");

        remove_btn.connect_clicked({
            let entry_name = entry_name.clone();
            let container = container.downgrade();
            let nav = nav.clone();
            move |_| {
                if let Some(container) = container.upgrade() {
                    if let Some(record) = &retained {
                        persist_registry(&nav, "retained identity removal", |registry| {
                            let before = registry.retained_scenes.len();
                            registry.retained_scenes.retain(|entry| entry != record);
                            registry.retained_scenes.len() != before
                        });
                        rebuild(&container, &nav);
                    } else {
                        handle_stale_entry_remove(entry_name.as_str(), &container, &nav);
                    }
                }
            }
        });

        stale_row.add_suffix(&remove_btn);
        stale_group.add(&stale_row);
    }

    Some(stale_group)
}

fn focus_named_row(widget: &gtk4::Widget, name: &str) -> bool {
    if widget.widget_name() == name {
        return widget.grab_focus();
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if focus_named_row(&current, name) {
            return true;
        }
        child = current.next_sibling();
    }
    false
}

fn reorder_scenes(
    nav: &NavigationContext,
    source_scene_id: &str,
    target_scene_id: &str,
    insert_after: bool,
) -> bool {
    if source_scene_id == target_scene_id {
        return false;
    }

    let inventory_scene_ids: Vec<_> = nav
        .state
        .borrow()
        .scene_inventory
        .scenes
        .iter()
        .map(|scene| scene.id.clone())
        .collect();
    persist_registry(nav, "scene order", |registry| {
        if registry.scene_filter.is_active() {
            return false;
        }
        let order = registry.ordered_scene_ids(inventory_scene_ids.iter().map(SceneName::as_str));
        let Some(order) =
            reordered_scene_ids(order, source_scene_id, target_scene_id, insert_after)
        else {
            return false;
        };
        registry.set_scene_order(order)
    })
}

fn reordered_scene_ids(
    mut order: Vec<String>,
    source_scene_id: &str,
    target_scene_id: &str,
    insert_after: bool,
) -> Option<Vec<String>> {
    if source_scene_id == target_scene_id {
        return None;
    }
    let source_index = order.iter().position(|id| id == source_scene_id)?;
    order.remove(source_index);
    let target_index = order.iter().position(|id| id == target_scene_id)?;
    order.insert(
        target_index + usize::from(insert_after),
        source_scene_id.to_string(),
    );
    Some(order)
}

fn build_accent_button(
    scene_id: &str,
    accent: Option<&str>,
    nav: &NavigationContext,
    clear_accent_button: &Button,
) -> ColorDialogButton {
    let dialog = ColorDialog::builder()
        .title(fl!(LANGUAGE_LOADER, "inventory-accent-dialog-title"))
        .with_alpha(false)
        .build();
    let button = ColorDialogButton::new(Some(dialog));
    button.set_tooltip_text(Some(&fl!(
        LANGUAGE_LOADER,
        "inventory-accent-choose-tooltip"
    )));
    button.set_valign(Align::Center);
    if let Some((red, green, blue)) = accent.and_then(parse_scene_accent) {
        button.set_rgba(&gtk4::gdk::RGBA::new(
            f32::from(red) / 255.0,
            f32::from(green) / 255.0,
            f32::from(blue) / 255.0,
            1.0,
        ));
    }

    button.connect_rgba_notify({
        let scene_id = scene_id.to_string();
        let nav = nav.clone();
        let clear_accent_button = clear_accent_button.downgrade();
        move |button| {
            let rgba = button.rgba();
            let accent = scene_accent_hex(rgba.red(), rgba.green(), rgba.blue());
            if set_scene_accent(&nav, &scene_id, Some(accent)) {
                if let Some(clear_accent_button) = clear_accent_button.upgrade() {
                    clear_accent_button.set_sensitive(true);
                }
            }
        }
    });

    button
}

fn build_yaml_actions_row(
    container: &GtkBox,
    nav: &NavigationContext,
    compact: &adw::Breakpoint,
) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("inventory-yaml-card");
    let row = markup::plain_action_row()
        .title(fl!(LANGUAGE_LOADER, "inventory-yaml-row-title"))
        .subtitle(fl!(LANGUAGE_LOADER, "inventory-yaml-row-subtitle"))
        .title_lines(0)
        .subtitle_lines(0)
        .build();

    row.set_widget_name("inventory-yaml-actions");
    let export_btn = Button::builder()
        .label(fl!(LANGUAGE_LOADER, "inventory-export-button-label"))
        .icon_name("document-save-symbolic")
        .tooltip_text(fl!(LANGUAGE_LOADER, "inventory-export-tooltip"))
        .valign(Align::Center)
        .hexpand(true)
        .build();
    export_btn.add_css_class("flat");
    export_btn.set_widget_name("inventory-export");

    let import_btn = Button::builder()
        .label(fl!(LANGUAGE_LOADER, "inventory-import-button-label"))
        .icon_name("document-open-symbolic")
        .tooltip_text(fl!(LANGUAGE_LOADER, "inventory-import-tooltip"))
        .valign(Align::Center)
        .hexpand(true)
        .build();
    import_btn.add_css_class("flat");
    import_btn.set_widget_name("inventory-import");

    export_btn.connect_clicked({
        let row = row.downgrade();
        let nav = nav.clone();
        move |button| {
            if let Some(row) = row.upgrade() {
                handle_export_click(button, &row, &nav);
            }
        }
    });

    import_btn.connect_clicked({
        let row = row.downgrade();
        let container = container.downgrade();
        let nav = nav.clone();
        move |button| {
            if let (Some(row), Some(container)) = (row.upgrade(), container.upgrade()) {
                handle_import_click(button, &row, &container, &nav);
            }
        }
    });

    // Keep file actions below their copy even at large text sizes. Their native
    // buttons remain visible instead of competing with the title's minimum.
    let status = gtk4::ListBox::new();
    status.set_selection_mode(gtk4::SelectionMode::None);
    status.append(&row);
    card.append(&status);
    let actions = GtkBox::new(Orientation::Horizontal, 8);
    actions.set_homogeneous(true);
    actions.set_margin_start(12);
    actions.set_margin_end(12);
    actions.set_margin_bottom(8);
    actions.append(&export_btn);
    actions.append(&import_btn);
    compact.add_setter(
        &actions,
        "orientation",
        Some(&Orientation::Vertical.to_value()),
    );
    card.append(&actions);
    card
}

fn handle_scene_role_change(row: &DropDown, scene_id: &str, nav: &NavigationContext) {
    let new_role = role_at(row.selected());
    if nav
        .state
        .borrow()
        .registry
        .scenes
        .get(scene_id)
        .and_then(|entry| entry.role)
        != new_role
    {
        persist_registry(nav, "scene role", |registry| {
            registry.set_scene_role(scene_id, new_role)
        });
    }
    row.set_tooltip_text(Some(
        &new_role
            .map(program::role_description)
            .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "inventory-no-role-assigned")),
    ));
}

fn handle_stale_entry_remove(entry_name: &str, container: &GtkBox, nav: &NavigationContext) {
    persist_registry(nav, "stale entry removal", |registry| {
        registry.scenes.remove(entry_name).is_some()
    });

    // Rebuild rather than hiding the row in place: removing the last stale
    // entry must also drop the now-empty group, which `build_stale_group`
    // already handles by returning `None`.
    rebuild(container, nav);
}

/// Persist one scene's icon and mirror it into the cached registry.
///
/// Failed writes retain dirty intent; the page status and Close/Quit decision
/// offer retry without rolling the picker or newer accepted edits backward.
fn set_scene_icon(nav: &NavigationContext, scene_id: &str, icon: Option<&str>) {
    let owned_id = scene_id.to_string();
    let owned_icon = icon.map(str::to_string);
    crate::ui::persist::persist_registry_field(
        nav,
        "scene icon",
        |registry| registry.set_scene_icon(scene_id, icon),
        move |registry| registry.set_scene_icon(&owned_id, owned_icon.as_deref()),
    );
}

/// Save a scene's accent colour, and report whether anything changed.
///
/// The rule for what an accent change does to the entry — create it, update
/// it, or remove an entry that is now empty — belongs to `SceneRegistry`. This
/// only mirrors the result into the cached snapshot and writes it out.
fn set_scene_accent(nav: &NavigationContext, scene_id: &str, accent_color: Option<String>) -> bool {
    persist_registry(nav, "scene accent", |registry| {
        registry.set_scene_accent(scene_id, accent_color)
    })
}

fn handle_export_click(button: &Button, status_row: &ActionRow, nav: &NavigationContext) {
    show_export_dialog(button, status_row, nav);
}

fn handle_import_click(
    button: &Button,
    status_row: &ActionRow,
    container: &GtkBox,
    nav: &NavigationContext,
) {
    show_import_dialog(button, status_row, container, nav);
}

fn yaml_dialog(title: &str, accept_label: &str) -> FileDialog {
    let filter = yaml_file_filter();
    let filters = gio::ListStore::new::<FileFilter>();
    filters.append(&filter);
    FileDialog::builder()
        .title(title)
        .accept_label(accept_label)
        .modal(true)
        .filters(&filters)
        .default_filter(&filter)
        .build()
}

fn dialog_cancelled(error: &glib::Error) -> bool {
    error.matches(gtk4::DialogError::Dismissed)
        || error.matches(gtk4::DialogError::Cancelled)
        || error.matches(gio::IOErrorEnum::Cancelled)
}

fn show_export_dialog(button: &Button, status_row: &ActionRow, nav: &NavigationContext) {
    let dialog = yaml_dialog(
        &fl!(LANGUAGE_LOADER, "inventory-export-dialog-title"),
        &fl!(LANGUAGE_LOADER, "inventory-export-button-label"),
    );
    dialog.set_initial_name(Some("scenedeck-registry.yaml"));
    let status_row = status_row.clone();
    let registry = nav.state.borrow().registry.clone();
    dialog.save(
        parent_window(button).as_ref(),
        gio::Cancellable::NONE,
        move |result| {
            let file = match result {
                Ok(file) => file,
                Err(error) if dialog_cancelled(&error) => return,
                Err(error) => {
                    status_row.set_subtitle(&fl!(
                        LANGUAGE_LOADER,
                        "inventory-export-error",
                        error = error.to_string()
                    ));
                    return;
                }
            };
            let Some(path) = file.path() else {
                status_row.set_subtitle(&fl!(LANGUAGE_LOADER, "inventory-export-no-file"));
                return;
            };
            // FileDialog confirmed this exact target, not a sibling with a YAML suffix.
            let display_path = path.display().to_string();
            crate::ui::background_io::run(
                move || write_registry_yaml_to_path(&path, &registry),
                move |result| match result {
                    Ok(()) => status_row.set_subtitle(&fl!(
                        LANGUAGE_LOADER,
                        "inventory-export-success",
                        path = display_path
                    )),
                    Err(error) => status_row.set_subtitle(&fl!(
                        LANGUAGE_LOADER,
                        "inventory-export-error",
                        error = error.to_string()
                    )),
                },
            );
        },
    );
}

fn show_import_dialog(
    button: &Button,
    status_row: &ActionRow,
    container: &GtkBox,
    nav: &NavigationContext,
) {
    let dialog = yaml_dialog(
        &fl!(LANGUAGE_LOADER, "inventory-import-dialog-title"),
        &fl!(LANGUAGE_LOADER, "inventory-import-button-label"),
    );
    let status_row = status_row.clone();
    let container = container.clone();
    let nav = nav.clone();
    dialog.open(
        parent_window(button).as_ref(),
        gio::Cancellable::NONE,
        move |result| {
            let file = match result {
                Ok(file) => file,
                Err(error) if dialog_cancelled(&error) => return,
                Err(error) => {
                    status_row.set_subtitle(&fl!(
                        LANGUAGE_LOADER,
                        "inventory-import-error",
                        error = error.to_string()
                    ));
                    return;
                }
            };
            let Some(path) = file.path() else {
                status_row.set_subtitle(&fl!(LANGUAGE_LOADER, "inventory-import-no-file"));
                return;
            };
            let completion_container = container.clone();
            let completion_nav = nav.clone();
            if crate::ui::persist::import_registry(&nav, path, move |result| {
                completion_container.set_sensitive(true);
                match result {
                    Ok(()) => rebuild(&completion_container, &completion_nav),
                    Err(error) => {
                        // A deferred identity update may have replaced the old row.
                        let current =
                            inventory_widget(&completion_container, "inventory-yaml-actions")
                                .and_then(|widget| widget.downcast::<ActionRow>().ok())
                                .unwrap_or_else(|| status_row.clone());
                        current.set_subtitle(&fl!(
                            LANGUAGE_LOADER,
                            "inventory-import-error",
                            error = crate::ui::presenters::save_error::save_error_text(&error)
                        ));
                    }
                }
            }) {
                container.set_sensitive(false);
            }
        },
    );
}

fn yaml_file_filter() -> FileFilter {
    let filter = FileFilter::new();
    filter.set_name(Some(&fl!(LANGUAGE_LOADER, "inventory-yaml-filter-name")));
    filter.add_pattern("*.yaml");
    filter.add_pattern("*.yml");
    filter
}

fn parent_window(button: &Button) -> Option<gtk4::Window> {
    button
        .root()
        .and_then(|root| root.downcast::<gtk4::Window>().ok())
}

#[cfg(test)]
mod reconcile_tests;
#[cfg(test)]
mod tests;
