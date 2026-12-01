//! The places at the top of the sidebar (`docs/specs/redesign.md`, sections
//! 3 and 4.2): Now (Inbox, Today, Upcoming) and Work (Tasks, with its views
//! as child rows), each a `navigation-sidebar` list under its header, each
//! row with its icon, its title and its count. A row runs its place's
//! action; the row of the page on screen is the one selected.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use daftar_core::settings::Platform;
use daftar_core::{CommandTable, PlaceCounts, Sidebar, SidebarPlace as Place, SidebarSection as Section, TaskView};

use crate::empty_state::icon_name;

/// A row: its id (`today`, `ready`), the row and its count's label.
struct Row {
    id: String,
    item: gtk::ListBoxRow,
    count: gtk::Label,
    title: String,
}

pub struct Places {
    pub widget: gtk::Box,
    rows: RefCell<Vec<Row>>,
    lists: RefCell<Vec<gtk::ListBox>>,
    /// The `[sidebar]` table the rows were made for.
    layout: RefCell<Option<Sidebar>>,
}

/// The action a row runs.
fn action(id: &str) -> &'static str {
    match id {
        "inbox" => "win.inbox",
        "today" => "win.today",
        "upcoming" => "win.upcoming",
        "tasks" => "win.tasks",
        "ready" => "win.ready",
        "waiting" => "win.waiting",
        "board" => "win.board",
        _ => "win.epics",
    }
}

/// The rows of [section] that Linux has built and [sidebar] does not hide,
/// as (id, title, icon key, child), Tasks followed by its views.
pub fn rows_of(sidebar: &Sidebar, section: Section) -> Vec<(String, String, &'static str, bool)> {
    let built = |place: &Place| place.is_built(Platform::Linux, CommandTable::shipped()) && !matches!(place, Place::Updates);
    let mut rows = Vec::new();
    for (shown, places) in sidebar.sections(&[], built) {
        if shown != section {
            continue;
        }
        for place in places {
            rows.push((place.id(), place.title().to_string(), place.icon().unwrap_or("vault"), false));
            if place == Place::Tasks {
                rows.extend(TaskView::ALL.map(|view| (view.id().to_string(), view.title().to_string(), view.id(), true)));
            }
        }
    }
    rows
}

/// What a row says to a screen reader: "Today, 5 tasks", "Inbox, 4 items".
pub fn spoken(title: &str, id: &str, count: usize) -> String {
    if count == 0 {
        return title.to_string();
    }
    let (one, many) = if id == "inbox" { ("item", "items") } else { ("task", "tasks") };
    format!("{title}, {}", daftar_core::page_header::count(count, one, many))
}

impl Places {
    pub fn new() -> Rc<Places> {
        let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        let places = Rc::new(Places { widget, rows: RefCell::default(), lists: RefCell::default(), layout: RefCell::default() });
        places.set_layout(&Sidebar::default());
        places
    }

    /// The sections again, as [sidebar] hides their rows.
    pub fn set_layout(self: &Rc<Self>, sidebar: &Sidebar) {
        if self.layout.borrow().as_ref() == Some(sidebar) {
            return;
        }
        *self.layout.borrow_mut() = Some(sidebar.clone());
        while let Some(child) = self.widget.first_child() {
            self.widget.remove(&child);
        }
        self.rows.borrow_mut().clear();
        self.lists.borrow_mut().clear();
        for section in [Section::Now, Section::Work] {
            let rows = rows_of(sidebar, section);
            if rows.is_empty() {
                continue;
            }
            let header = gtk::Label::builder()
                .label(section.title())
                .xalign(0.0)
                .margin_start(14)
                .margin_top(6)
                .css_classes(["caption-heading", "dim-label"])
                .build();
            header.set_accessible_role(gtk::AccessibleRole::Heading);
            self.widget.append(&header);
            let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).css_classes(["navigation-sidebar"]).build();
            for (id, title, icon, child) in rows {
                let line = gtk::Box::builder().spacing(8).build();
                if child {
                    line.set_margin_start(20);
                }
                line.append(&gtk::Image::from_icon_name(icon_name(icon)));
                line.append(
                    &gtk::Label::builder().label(&title).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build(),
                );
                let count = gtk::Label::builder().visible(false).css_classes(["dim-label", "numeric"]).build();
                line.append(&count);
                let row = gtk::ListBoxRow::builder().child(&line).action_name(action(&id)).build();
                row.update_property(&[gtk::accessible::Property::Label(&title)]);
                list.append(&row);
                self.rows.borrow_mut().push(Row { id, item: row, count, title });
            }
            // One row is selected across the lists: choosing one leaves the others.
            let this = Rc::downgrade(self);
            list.connect_row_selected(move |list, row| {
                if row.is_none() {
                    return;
                }
                let Some(this) = this.upgrade() else { return };
                let lists = this.lists.borrow().clone();
                for other in lists.iter().filter(|other| *other != list) {
                    other.unselect_all();
                }
            });
            self.widget.append(&list);
            self.lists.borrow_mut().push(list);
        }
        self.widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    }

    /// Each row's count (section 3.2); 0 draws nothing.
    pub fn set_counts(&self, counts: &PlaceCounts) {
        for row in self.rows.borrow().iter() {
            let count = match row.id.as_str() {
                "inbox" => counts.inbox,
                "today" => counts.today,
                "tasks" => counts.tasks,
                "waiting" => counts.waiting,
                _ => 0,
            };
            row.count.set_label(&count.to_string());
            row.count.set_visible(count > 0);
            row.item.update_property(&[gtk::accessible::Property::Label(&spoken(&row.title, &row.id, count))]);
        }
    }

    /// The row of the place on screen selected, or none.
    pub fn select(&self, id: Option<&str>) {
        let lists = self.lists.borrow().clone();
        for list in &lists {
            list.unselect_all();
        }
        let rows = self.rows.borrow();
        if let Some(row) = id.and_then(|id| rows.iter().find(|row| row.id == id))
            && let Some(list) = row.item.parent().and_downcast::<gtk::ListBox>()
        {
            list.select_row(Some(&row.item));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_are_in_their_order() {
        let ids = |section| rows_of(&Sidebar::default(), section).into_iter().map(|(id, ..)| id).collect::<Vec<_>>();
        assert_eq!(ids(Section::Now), ["inbox", "today", "upcoming"]);
        // Job Search and Review are not rows until Linux builds them.
        assert_eq!(ids(Section::Work), ["tasks", "ready", "waiting", "board", "epics"]);
        let hidden = Sidebar { hidden: vec!["upcoming".into()], tags_folded: true };
        assert_eq!(rows_of(&hidden, Section::Now).into_iter().map(|(id, ..)| id).collect::<Vec<_>>(), ["inbox", "today"]);
        assert_eq!(spoken("Today", "today", 5), "Today, 5 tasks");
        assert_eq!(spoken("Inbox", "inbox", 1), "Inbox, 1 item");
        assert_eq!(spoken("Upcoming", "upcoming", 0), "Upcoming");
    }
}
