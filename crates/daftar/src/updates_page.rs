//! Updates (`docs/specs/redesign.md`, section 3.6): every note changed on
//! disk (a pull, another app) since it was last read, the newest first, each
//! with when it changed and Mark as Read; Mark All as Read in the header.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use daftar_core::{EmptyStates, PageFacts, Vault};

use crate::empty_state::empty_state;
use crate::page_header::PageHeader;
use crate::store::VaultStore;
use crate::task_rows::RowActions;

pub struct UpdatesPage {
    pub widget: gtk::ScrolledWindow,
    content: gtk::Box,
    actions: RowActions,
}

impl UpdatesPage {
    pub fn new(actions: RowActions) -> Rc<UpdatesPage> {
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(24)
            .margin_top(32)
            .margin_bottom(32)
            .margin_start(24)
            .margin_end(24)
            .build();
        let clamp = adw::Clamp::builder().maximum_size(760).child(&content).build();
        let widget =
            gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).css_classes(["daftar-page"]).build();
        Rc::new(UpdatesPage { widget, content, actions })
    }

    /// Draws the page again from the reading places.
    pub fn show(&self, store: &VaultStore) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let notes = store.updated_since_read();
        let header = PageHeader::new("Updates", None);
        header.set_summary(&daftar_core::PageHeader::summary(&PageFacts::Updates { notes: notes.len() }));
        if !notes.is_empty() {
            header.add(
                &gtk::Button::builder()
                    .label("Mark All as Read")
                    .action_name("win.mark-read")
                    .action_target(&"".to_variant())
                    .css_classes(["flat"])
                    .build(),
            );
        }
        self.content.append(&header.widget);
        if notes.is_empty() {
            self.content.append(&empty_state(&EmptyStates::updates(), false, None));
            return;
        }
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        let now = glib::DateTime::now_local().map_or(0, |d| d.to_unix());
        for (path, modified) in &notes {
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&Vault::title(path)))
                .subtitle(glib::markup_escape_text(path.rsplit_once('/').map_or("", |(folder, _)| folder)))
                .activatable(true)
                .build();
            row.add_suffix(&gtk::Label::builder().label(crate::sidebar::ago(now - modified)).css_classes(["dim-label", "numeric"]).build());
            let read = gtk::Button::builder()
                .icon_name("object-select-symbolic")
                .tooltip_text("Mark as Read")
                .valign(gtk::Align::Center)
                .action_name("win.mark-read")
                .action_target(&path.to_variant())
                .css_classes(["flat"])
                .build();
            // An icon's button is named for a screen reader, as its tooltip says.
            read.update_property(&[gtk::accessible::Property::Label(&format!("Mark {} as Read", Vault::title(path)))]);
            row.add_suffix(&read);
            let (open, path) = (self.actions.open.clone(), path.clone());
            row.connect_activated(move |_| open(&path, 0));
            list.append(&row);
        }
        self.content.append(&list);
    }
}
