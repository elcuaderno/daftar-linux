//! Inbox (`docs/specs/redesign.md`, section 3.4): the items of the inbox
//! note (`scratchpad.note`, else `Scratchpad.md`) by `Inbox::items`, the last
//! heading first, each on one line with its heading. Activating one opens
//! the inbox note at its first line in the editor, where it is moved,
//! rewritten or deleted by hand: the page itself writes nothing.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use daftar_core::{Day, EmptyStates, Inbox, InboxItem, PageFacts};

use crate::empty_state::empty_state;
use crate::page_header::PageHeader;
use crate::store::VaultStore;

/// Opens the inbox note at a line, in the editor.
pub type OpenAt = Rc<dyn Fn(&str, usize)>;

pub struct InboxPage {
    pub widget: gtk::ScrolledWindow,
    content: gtk::Box,
    open: OpenAt,
}

impl InboxPage {
    pub fn new(open: OpenAt) -> Rc<InboxPage> {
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
        Rc::new(InboxPage { widget, content, open })
    }

    /// Draws the page again from the inbox note at [path] as it is on disk.
    pub fn show(&self, store: &VaultStore, path: &str) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let text = store.index().files.contains(path).then(|| store.text(path)).flatten();
        let groups = text.as_deref().map_or_default(Inbox::grouped);
        let items: usize = groups.iter().map(|(_, items)| items.len()).sum();
        let oldest = groups.iter().rev().find_map(|(heading, _)| heading.as_deref().and_then(Day::parse));
        let header = PageHeader::new("Inbox", None);
        header.set_summary(&daftar_core::PageHeader::summary(&PageFacts::Inbox { items, oldest }));
        header.add(&gtk::Button::builder().label("Open Scratchpad").action_name("win.inbox-note").css_classes(["flat"]).build());
        self.content.append(&header.widget);
        if items == 0 {
            let state = EmptyStates::inbox(path, text.is_some()).writable(!store.read_only());
            self.content.append(&empty_state(&state, false, None));
            return;
        }
        for (heading, items) in groups {
            if let Some(heading) = &heading {
                self.content.append(&gtk::Label::builder().label(heading).xalign(0.0).css_classes(["heading", "dim-label"]).build());
            }
            let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
            for item in &items {
                list.append(&self.row(path, item, heading.as_deref()));
            }
            self.content.append(&list);
        }
    }

    fn row(&self, path: &str, item: &InboxItem, heading: Option<&str>) -> adw::ActionRow {
        let shown = item.shown();
        let row =
            adw::ActionRow::builder().title(glib::markup_escape_text(&shown)).title_lines(1).activatable(true).tooltip_text(&shown).build();
        if let Some(heading) = heading {
            row.add_suffix(&gtk::Label::builder().label(heading).css_classes(["dim-label", "caption"]).build());
        }
        let (open, path, line) = (self.open.clone(), path.to_string(), item.line);
        row.connect_activated(move |_| open(&path, line));
        row
    }
}
