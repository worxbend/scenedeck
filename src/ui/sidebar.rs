//! Sidebar and OBS selector chrome for the main window.

use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;

use crate::fl;
use adw::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DropDown, Image, Label, ListBox, Orientation, SelectionMode, StringList,
};

use crate::app_info::{APP_ID, APP_NAME};
use crate::controller::command::AppCommand;
use crate::controller::state::{AppState, Page};
use crate::domain::connection::obs_lists::{CollectionList, ObsNamedList, ProfileList};
use crate::domain::connection::status::ObsStatus;
use crate::domain::outputs::output::OutputStatus;
use crate::domain::outputs::policy::disconnect_stops_outputs;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::LocalizedLabel;
use crate::ui::markup;
use crate::ui::navigation::NavigationContext;
use crate::ui::pages::live;
use crate::ui::presenters::connection::{connection_css_class, CONNECTION_CSS_CLASSES};
use crate::ui::presenters::page::page_icon_name;

/// Every page but Sources, which opens from its header-bar button or when
/// the operator inspects a source.
pub(super) const NAV_PAGES: [Page; Page::ALL.len() - 1] = sidebar_pages();

const fn sidebar_pages() -> [Page; Page::ALL.len() - 1] {
    let mut pages = [Page::Live; Page::ALL.len() - 1];
    let mut kept = 0;
    let mut index = 0;
    while index < Page::ALL.len() {
        if !matches!(Page::ALL[index], Page::Sources) {
            pages[kept] = Page::ALL[index];
            kept += 1;
        }
        index += 1;
    }
    pages
}

#[derive(Clone)]
pub(super) struct HeaderSelectors {
    menu: gtk4::MenuButton,
    profiles: NamedSelector,
    scene_collections: NamedSelector,
}

impl HeaderSelectors {
    pub(super) fn build(nav: &NavigationContext) -> Self {
        let profiles = NamedSelector::build(
            &fl!(LANGUAGE_LOADER, "window-selector-profile-label"),
            &fl!(LANGUAGE_LOADER, "window-selector-profile-tooltip"),
        );
        profiles.connect_selection(nav, AppCommand::SetCurrentProfile);

        let scene_collections = NamedSelector::build(
            &fl!(LANGUAGE_LOADER, "window-selector-collection-label"),
            &fl!(LANGUAGE_LOADER, "window-selector-collection-tooltip"),
        );
        scene_collections.connect_selection(nav, AppCommand::SetCurrentSceneCollection);

        let content = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(12)
            .margin_start(12)
            .margin_end(12)
            .margin_top(12)
            .margin_bottom(12)
            .build();
        content.append(&scene_collections.root);
        content.append(&profiles.root);
        let popover = gtk4::Popover::builder().child(&content).build();
        let menu = gtk4::MenuButton::builder()
            .icon_name("preferences-system-symbolic")
            .tooltip_text(fl!(LANGUAGE_LOADER, "header-obs-setup"))
            .popover(&popover)
            .sensitive(false)
            .build();
        Self {
            profiles,
            scene_collections,
            menu,
        }
    }

    pub(super) fn pack_into(&self, header: &adw::HeaderBar) {
        header.pack_start(&self.menu);
    }

    fn update_context(&self) {
        let profile = self
            .profiles
            .model
            .string(self.profiles.dropdown.selected())
            .map(|value| value.to_string())
            .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "header-obs-unknown"));
        let collection = self
            .scene_collections
            .model
            .string(self.scene_collections.dropdown.selected())
            .map(|value| value.to_string())
            .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "header-obs-unknown"));
        let context = fl!(
            LANGUAGE_LOADER,
            "header-obs-context",
            profile = profile,
            collection = collection
        );
        self.menu.set_tooltip_text(Some(&context));
        self.menu
            .update_property(&[gtk4::accessible::Property::Label(&context)]);
        self.menu.set_sensitive(
            self.profiles.model.n_items() > 0 || self.scene_collections.model.n_items() > 0,
        );
    }

    pub(super) fn update_profiles(&self, profiles: &ProfileList) {
        self.profiles.update(profiles);
        self.update_context();
    }

    pub(super) fn update_scene_collections(&self, collections: &CollectionList) {
        self.scene_collections.update(collections);
        self.update_context();
    }

    pub(super) fn clear(&self) {
        self.profiles.update(&ProfileList::default());
        self.scene_collections.update(&CollectionList::default());
        self.update_context();
    }
}

#[derive(Clone)]
struct NamedSelector {
    root: GtkBox,
    dropdown: DropDown,
    model: StringList,
    updating: Rc<Cell<bool>>,
}

impl NamedSelector {
    fn build(label: &str, tooltip: &str) -> Self {
        let root = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .build();
        root.set_visible(false);
        root.add_css_class("header-selector");

        let caption = Label::builder()
            .label(label)
            .xalign(0.0)
            .valign(gtk4::Align::Center)
            .build();
        caption.add_css_class("caption");

        let model = StringList::new(&[]);
        let dropdown = DropDown::builder()
            .model(&model)
            .selected(gtk4::INVALID_LIST_POSITION)
            .sensitive(false)
            .build();
        dropdown.add_css_class("scenedeck-dropdown");
        dropdown.set_tooltip_text(Some(tooltip));
        dropdown.set_enable_search(true);
        let factory = gtk4::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            if let Some(item) = item.downcast_ref::<gtk4::ListItem>() {
                item.set_child(Some(
                    &Label::builder()
                        .xalign(0.0)
                        .ellipsize(gtk4::pango::EllipsizeMode::End)
                        .max_width_chars(30)
                        .build(),
                ));
            }
        });
        factory.connect_bind(|_, item| {
            if let Some(item) = item.downcast_ref::<gtk4::ListItem>() {
                if let (Some(value), Some(label)) = (
                    item.item().and_downcast::<gtk4::StringObject>(),
                    item.child().and_downcast::<Label>(),
                ) {
                    label.set_label(&value.string());
                    label.set_tooltip_text(Some(&value.string()));
                }
            }
        });
        dropdown.set_factory(Some(&factory));
        dropdown.set_hexpand(true);
        dropdown.set_width_request(230);

        root.append(&caption);
        root.append(&dropdown);

        Self {
            root,
            dropdown,
            model,
            updating: Rc::new(Cell::new(false)),
        }
    }

    /// Dispatch `to_command` whenever the user picks a different entry.
    ///
    /// The guard prevents model updates originating in OBS from echoing back
    /// as user selection commands.
    fn connect_selection<N: From<String> + 'static>(
        &self,
        nav: &NavigationContext,
        to_command: fn(N) -> AppCommand,
    ) {
        let nav = nav.clone();
        let model = self.model.clone();
        let updating = self.updating.clone();
        self.dropdown.connect_selected_notify(move |dropdown| {
            if updating.get() {
                return;
            }
            if let Some(name) = model.string(dropdown.selected()) {
                nav.dispatch(to_command(N::from(name.to_string())));
            }
        });
    }

    fn update<N: PartialEq + Deref<Target = str>>(&self, list: &ObsNamedList<N>) {
        self.updating.set(true);

        let same_items =
            self.model.n_items() as usize == list.items.len()
                && list.items.iter().enumerate().all(|(index, item)| {
                    self.model.string(index as u32).as_deref() == Some(&**item)
                });
        if !same_items {
            let additions: Vec<&str> = list.items.iter().map(Deref::deref).collect();
            self.model.splice(0, self.model.n_items(), &additions);
        }

        let selected = list
            .current_index()
            .map(|idx| idx as u32)
            .unwrap_or(gtk4::INVALID_LIST_POSITION);

        let has_items = list.has_items();
        self.root.set_visible(has_items);
        self.dropdown.set_sensitive(has_items);
        self.dropdown.set_selected(selected);
        self.updating.set(false);
    }
}
#[derive(Clone)]
pub(super) struct SidebarControls {
    status_label: Label,
    live_icon: Image,
    connect_btn: Button,
}

impl SidebarControls {
    /// Re-applies connection status and button wording; the button names
    /// only the outputs a disconnect would stop, so output changes call this too.
    pub(super) fn apply_connection(&self, state: &AppState) {
        let model = sidebar_connection_model(
            &state.obs_status,
            &state.stream_status,
            &state.record_status,
        );
        self.status_label.set_text(&model.status_text);
        set_status_class(&self.status_label, model.css_class);
        apply_button_model(&self.connect_btn, model.button);
    }

    pub(super) fn sync_output_buttons(&self, state: &AppState) {
        self.set_streaming(state.stream_status.active);
        self.apply_connection(state);
    }

    fn set_streaming(&self, streaming: bool) {
        if streaming {
            self.live_icon
                .add_css_class("scenedeck-sidebar-live-icon-streaming");
        } else {
            self.live_icon
                .remove_css_class("scenedeck-sidebar-live-icon-streaming");
        }
    }
}

pub(super) fn build(nav: &NavigationContext) -> (adw::NavigationPage, ListBox, SidebarControls) {
    let list = ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .vexpand(true)
        .build();
    list.add_css_class("navigation-sidebar");
    list.add_css_class("scenedeck-sidebar-list");

    // Output events tint this icon while streaming, so keep its handle before
    // constructing the rows instead of recovering it from the widget tree.
    let live_icon = Image::from_icon_name(page_icon_name(Page::Live));
    live_icon.add_css_class("scenedeck-sidebar-live-icon");

    for page in NAV_PAGES {
        let icon = if page == Page::Live {
            live_icon.clone()
        } else {
            Image::from_icon_name(page_icon_name(page))
        };
        let row = markup::plain_action_row()
            .title(page.title())
            .activatable(true)
            .build();
        row.add_prefix(&icon);
        list.append(&row);
    }

    if let Some(row) = list.row_at_index(0) {
        list.select_row(Some(&row));
    }

    let status_label = Label::builder()
        .label(ObsStatus::Disconnected.label())
        .xalign(0.0)
        .wrap(true)
        .build();
    status_label.add_css_class("obs-disconnected");

    let connect_btn = sidebar_button(
        SIDEBAR_CONNECT_ICON,
        &fl!(LANGUAGE_LOADER, "window-connect-btn-connect"),
        "suggested-action",
        true,
        {
            let nav = nav.clone();
            move |button: &Button| {
                let status = nav.state.borrow().obs_status.clone();
                match status {
                    ObsStatus::Disconnected | ObsStatus::Error(_) => {
                        nav.dispatch(AppCommand::Connect);
                    }
                    ObsStatus::Connected { .. } => {
                        live::handle_disconnect(button, &nav);
                    }
                    ObsStatus::Connecting => nav.dispatch(AppCommand::Disconnect),
                }
            }
        },
    );

    let footer = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    footer.add_css_class("sidebar-obs-footer");
    footer.append(&status_label);
    footer.append(&connect_btn);

    let sidebar_content = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .vexpand(true)
        .hexpand(true)
        .build();
    sidebar_content.add_css_class("scenedeck-sidebar");
    let navigation_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .min_content_height(48)
        .vexpand(true)
        .child(&list)
        .build();
    sidebar_content.append(&navigation_scroll);
    sidebar_content.append(&footer);

    let sidebar_header = adw::HeaderBar::builder().show_title(false).build();
    sidebar_header.add_css_class("scenedeck-sidebar-header");
    sidebar_header.pack_start(&build_brand());
    let sidebar_toolbar = adw::ToolbarView::new();
    sidebar_toolbar.add_css_class("scenedeck-sidebar-toolbar");
    sidebar_toolbar.add_top_bar(&sidebar_header);
    sidebar_toolbar.set_content(Some(&sidebar_content));

    let nav_page = adw::NavigationPage::builder()
        .title(APP_NAME)
        .child(&sidebar_toolbar)
        .build();

    (
        nav_page,
        list,
        SidebarControls {
            status_label,
            live_icon,
            connect_btn,
        },
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SidebarButtonModel {
    label: String,
    sensitive: bool,
    suggested: bool,
    destructive: bool,
}

struct SidebarConnectionModel {
    status_text: String,
    css_class: &'static str,
    button: SidebarButtonModel,
}

fn sidebar_connection_model(
    status: &ObsStatus,
    stream: &OutputStatus,
    record: &OutputStatus,
) -> SidebarConnectionModel {
    let (status_text, label, sensitive, suggested, destructive) = match status {
        ObsStatus::Connecting => (
            fl!(LANGUAGE_LOADER, "window-status-connecting"),
            fl!(LANGUAGE_LOADER, "window-connect-btn-connecting"),
            false,
            false,
            false,
        ),
        ObsStatus::Connected { obs_version } => (
            fl!(
                LANGUAGE_LOADER,
                "window-status-connected",
                version = obs_version.clone()
            ),
            live::disconnect_label(stream, record),
            true,
            false,
            disconnect_stops_outputs(stream, record),
        ),
        ObsStatus::Disconnected => (
            fl!(LANGUAGE_LOADER, "window-status-disconnected"),
            fl!(LANGUAGE_LOADER, "window-connect-btn-connect"),
            true,
            true,
            false,
        ),
        ObsStatus::Error(error) => (
            fl!(
                LANGUAGE_LOADER,
                "window-status-error",
                error = error.clone()
            ),
            fl!(LANGUAGE_LOADER, "window-connect-btn-retry"),
            true,
            true,
            false,
        ),
    };

    SidebarConnectionModel {
        status_text,
        css_class: connection_css_class(status),
        button: SidebarButtonModel {
            label,
            sensitive,
            suggested,
            destructive,
        },
    }
}

fn apply_button_model(button: &Button, model: SidebarButtonModel) {
    set_button_label(button, &model.label);
    button.set_sensitive(model.sensitive);
    if model.suggested {
        button.add_css_class("suggested-action");
    } else {
        button.remove_css_class("suggested-action");
    }
    if model.destructive {
        button.add_css_class("destructive-action");
    } else {
        button.remove_css_class("destructive-action");
    }
}

fn set_status_class(label: &Label, new_class: &str) {
    for class in CONNECTION_CSS_CLASSES {
        label.remove_css_class(class);
    }
    label.add_css_class(new_class);
}

const SIDEBAR_CONNECT_ICON: &str = "nf-md-lan-connect-symbolic";

fn button_content(icon_name: &str, label: &str) -> GtkBox {
    let content = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .halign(gtk4::Align::Center)
        .build();
    content.append(&Image::from_icon_name(icon_name));
    let label = Label::new(Some(label));
    label.set_wrap(true);
    label.set_justify(gtk4::Justification::Center);
    label.add_css_class("scenedeck-button-label");
    content.append(&label);
    content
}

fn set_button_label(button: &Button, text: &str) {
    let Some(label) = button
        .child()
        .and_then(|content| content.last_child())
        .and_then(|child| child.downcast::<Label>().ok())
    else {
        button.set_label(text);
        return;
    };
    label.set_text(text);
}

fn build_brand() -> GtkBox {
    let brand = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(gtk4::Align::Center)
        .build();
    brand.add_css_class("scenedeck-brand");

    let logo = Image::from_icon_name(APP_ID);
    logo.set_pixel_size(22);
    logo.add_css_class("scenedeck-brand-logo");

    let name = Label::builder().label(APP_NAME).xalign(0.0).build();
    name.add_css_class("scenedeck-brand-name");

    brand.append(&logo);
    brand.append(&name);
    brand
}

fn sidebar_button(
    icon_name: &str,
    label: &str,
    css_class: &str,
    sensitive: bool,
    on_click: impl Fn(&Button) + 'static,
) -> Button {
    let button = Button::builder()
        .halign(gtk4::Align::Fill)
        .hexpand(true)
        .sensitive(sensitive)
        .build();
    button.set_child(Some(&button_content(icon_name, label)));
    button.add_css_class(css_class);
    button.connect_clicked(move |button| on_click(button));
    button
}

#[cfg(test)]
mod tests;
