//! The places at the top of the sidebar (`docs/specs/redesign.md`, sections
//! 3 and 4.2): Now (Inbox, Today, Upcoming), Work (Tasks, with its views as
//! child rows) and Areas (each area, then No area), each a
//! `navigation-sidebar` list under its header, each row with its icon (an
//! area its badge), its title and its count. A row runs its place's action;
//! the row of the page on screen is the one selected, and the focused
//! area's row is marked. A row's menu hides it; a header's shows the rows
//! of its section that were hidden.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use daftar_core::settings::Platform;
use daftar_core::{
    Areas, CommandTable, CountFacts, Day, Inbox, JobKeys, JobSearch, PlaceCounts, Scope, Sidebar, SidebarPlace as Place,
    SidebarSection as Section, TaskView, VaultIndex,
};

use crate::empty_state::icon_name;
use crate::store::VaultStore;

/// What each row counts, read from [store]'s index: the tasks, the work
/// items, the job search, the updated notes and the Inbox's items, from
/// the scratchpad [inbox] names.
pub fn counts(store: &VaultStore, inbox: Option<&str>) -> PlaceCounts {
    let index = store.index();
    let work = store.work();
    let tasks = store.listed_tasks();
    let settings = daftar_core::Settings::read(&store.root);
    let keys = JobKeys::of(settings.file());
    let jobs = JobSearch::new(&index, &keys, |_| true);
    let (areas, focus) = (store.areas(), store.focus());
    let statuses = daftar_core::TaskStatuses::current();
    let facts = CountFacts {
        today: Day::today(),
        index: &index,
        tasks: &tasks,
        work: &work,
        jobs: &jobs,
        job_keys: &keys,
        cards_due: 0,
        updated: store.updated_since_read().len(),
        areas: &areas,
        focus: focus.as_ref(),
        statuses: &statuses,
    };
    let inbox = Inbox::path(inbox);
    let text = index.files.contains(&inbox).then(|| store.text(&inbox)).flatten();
    PlaceCounts::new(&facts, text.as_deref())
}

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
    /// The `[sidebar]` table and the areas the rows were made for.
    layout: RefCell<Option<(Sidebar, Areas)>>,
}

/// The action a row runs, with its target.
fn action(id: &str) -> (&'static str, Option<String>) {
    if let Some(area) = id.strip_prefix("area:") {
        return ("win.area-row", Some(area.to_string()));
    }
    let name = match id {
        "inbox" => "win.inbox",
        "today" => "win.today",
        "upcoming" => "win.upcoming",
        "tasks" => "win.tasks",
        "ready" => "win.ready",
        "waiting" => "win.waiting",
        "board" => "win.board",
        _ => "win.epics",
    };
    (name, None)
}

/// The rows of [section] that Linux has built and [sidebar] does not hide,
/// as (id, title, icon key, child), Tasks followed by its views; the Areas
/// section's rows are [areas] by their order, then No area.
pub fn rows_of(sidebar: &Sidebar, areas: &Areas, section: Section) -> Vec<(String, String, &'static str, bool)> {
    let built = |place: &Place| place.is_built(Platform::Linux, CommandTable::shipped()) && !matches!(place, Place::Updates);
    let mut rows = Vec::new();
    for (shown, places) in sidebar.sections(&areas.ids(), built) {
        if shown != section {
            continue;
        }
        for place in places {
            let title = match &place {
                Place::Area(Some(id)) => areas.get(id).map_or_else(|| id.clone(), |area| area.name.clone()),
                place => place.title().to_string(),
            };
            rows.push((place.id(), title, place.icon().unwrap_or("vault"), false));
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
    let (one, many) = match id {
        "inbox" => ("item", "items"),
        "updates" => ("note", "notes"),
        id if id.starts_with("area:") => ("open task", "open tasks"),
        _ => ("task", "tasks"),
    };
    format!("{title}, {}", daftar_core::page_header::count(count, one, many))
}

impl Places {
    pub fn new() -> Rc<Places> {
        let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        let places = Rc::new(Places { widget, rows: RefCell::default(), lists: RefCell::default(), layout: RefCell::default() });
        places.set_layout(&Sidebar::default(), &Areas::default(), &VaultIndex::default(), None);
        places
    }

    /// The sections again, as [sidebar] hides their rows, with [areas]
    /// (each area's badge found in [index]).
    pub fn set_layout(self: &Rc<Self>, sidebar: &Sidebar, areas: &Areas, index: &VaultIndex, root: Option<&Path>) {
        let wanted = (sidebar.clone(), areas.clone());
        if self.layout.borrow().as_ref() == Some(&wanted) {
            return;
        }
        *self.layout.borrow_mut() = Some(wanted);
        while let Some(child) = self.widget.first_child() {
            self.widget.remove(&child);
        }
        self.rows.borrow_mut().clear();
        self.lists.borrow_mut().clear();
        for section in [Section::Now, Section::Work, Section::Areas] {
            let rows = rows_of(sidebar, areas, section);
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
            menu_on(&header, &section_menu(section));
            self.widget.append(&header);
            let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).css_classes(["navigation-sidebar"]).build();
            for (id, title, icon, child) in rows {
                let line = gtk::Box::builder().spacing(8).build();
                if child {
                    line.set_margin_start(20);
                }
                line.append(&badge(&id, icon, areas, index, root));
                line.append(
                    &gtk::Label::builder().label(&title).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build(),
                );
                let count = gtk::Label::builder().visible(false).css_classes(["dim-label", "numeric"]).build();
                line.append(&count);
                let (name, target) = action(&id);
                let row = gtk::ListBoxRow::builder().child(&line).action_name(name).build();
                if let Some(target) = target {
                    row.set_action_target_value(Some(&target.to_variant()));
                }
                row.update_property(&[gtk::accessible::Property::Label(&title)]);
                if !child {
                    let hide = gio::Menu::new();
                    let item = gio::MenuItem::new(Some("Hide from Sidebar"), None);
                    item.set_action_and_target_value(Some("win.hide-place"), Some(&id.to_variant()));
                    hide.append_item(&item);
                    menu_on(&row, &hide);
                }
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

    /// The focused area's row marked as such, the others plain; a screen
    /// reader hears it as "HatchUp, 7 open tasks, focused" (section 3.8).
    pub fn set_focus(&self, focus: Option<&Scope>) {
        let focused = focus.map(|scope| format!("area:{}", scope.id()));
        for row in self.rows.borrow().iter().filter(|row| row.id.starts_with("area:")) {
            let count = row.count.label().parse().unwrap_or(0);
            let mut said = spoken(&row.title, &row.id, count);
            if focused.as_deref() == Some(row.id.as_str()) {
                row.item.add_css_class("daftar-focused");
                said.push_str(", focused");
            } else {
                row.item.remove_css_class("daftar-focused");
            }
            row.item.update_property(&[gtk::accessible::Property::Label(&said)]);
        }
    }

    /// Each row's count (section 3.2); 0 draws nothing.
    pub fn set_counts(&self, counts: &PlaceCounts) {
        for row in self.rows.borrow().iter() {
            let count = match row.id.as_str() {
                "inbox" => counts.inbox,
                "today" => counts.today,
                "tasks" => counts.tasks,
                "waiting" => counts.waiting,
                "area:none" => counts.no_area,
                id => id.strip_prefix("area:").and_then(|id| self.area_count(id, counts)).unwrap_or(0),
            };
            row.count.set_label(&count.to_string());
            row.count.set_visible(count > 0);
            row.item.update_property(&[gtk::accessible::Property::Label(&spoken(&row.title, &row.id, count))]);
        }
    }

    /// The count of the area [id] among [counts], which are in the areas' order.
    fn area_count(&self, id: &str, counts: &PlaceCounts) -> Option<usize> {
        let layout = self.layout.borrow();
        let at = layout.as_ref()?.1.list().iter().position(|area| area.id == id)?;
        counts.areas.get(at).copied()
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

/// A row's icon: a place's symbolic icon, or an area's badge, the logo of
/// its first folder that has one, else a dot in its colour.
fn badge(id: &str, icon: &str, areas: &Areas, index: &VaultIndex, root: Option<&Path>) -> gtk::Widget {
    let Some(area) = id.strip_prefix("area:") else { return gtk::Image::from_icon_name(icon_name(icon)).upcast() };
    let found = areas.get(area);
    if let Some(logo) = found.and_then(|area| area.logo(index))
        && let Some(root) = root
    {
        let picture = gtk::Picture::for_filename(root.join(logo));
        picture.set_size_request(16, 16);
        picture.set_content_fit(gtk::ContentFit::Contain);
        return picture.upcast();
    }
    let color = found.map_or("grey", |area| area.color.as_str());
    gtk::Box::builder()
        .width_request(10)
        .height_request(10)
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Center)
        .css_classes(["daftar-area-dot", &format!("t-{color}")])
        .build()
        .upcast()
}

/// A header's menu: Show Hidden Places, for the rows of [section].
fn section_menu(section: Section) -> gio::Menu {
    let menu = gio::Menu::new();
    let item = gio::MenuItem::new(Some("Show Hidden Places"), None);
    item.set_action_and_target_value(Some("win.show-hidden-places"), Some(&section.title().to_variant()));
    menu.append_item(&item);
    menu
}

/// [menu] on a right click of [widget].
fn menu_on(widget: &impl IsA<gtk::Widget>, menu: &gio::Menu) {
    let click = gtk::GestureClick::builder().button(gtk::gdk::BUTTON_SECONDARY).build();
    let menu = menu.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        let Some(widget) = gesture.widget() else { return };
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        popover.set_parent(&widget);
        popover.set_has_arrow(false);
        popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.connect_closed(WidgetExt::unparent);
        popover.popup();
    });
    widget.as_ref().add_controller(click);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_are_in_their_order() {
        let ids = |section| rows_of(&Sidebar::default(), &Areas::default(), section).into_iter().map(|(id, ..)| id).collect::<Vec<_>>();
        assert_eq!(ids(Section::Now), ["inbox", "today", "upcoming"]);
        // Job Search and Review are not rows until Linux builds them.
        assert_eq!(ids(Section::Work), ["tasks", "ready", "waiting", "board", "epics"]);
        let hidden = Sidebar { hidden: vec!["upcoming".into()], tags_folded: true };
        assert_eq!(
            rows_of(&hidden, &Areas::default(), Section::Now).into_iter().map(|(id, ..)| id).collect::<Vec<_>>(),
            ["inbox", "today"]
        );
        // The areas by their order, then No area; with none, no section.
        let areas = Areas::of(
            "[areas.b]\nname = \"Baly\"\ntasks = [\"b.md\"]\norder = 2\n[areas.h]\nname = \"HatchUp\"\ntasks = [\"h.md\"]\norder = 1\n",
        );
        let rows = rows_of(&Sidebar::default(), &areas, Section::Areas);
        assert_eq!(
            rows.iter().map(|(id, title, ..)| (id.as_str(), title.as_str())).collect::<Vec<_>>(),
            [("area:h", "HatchUp"), ("area:b", "Baly"), ("area:none", "No area")]
        );
        assert!(ids(Section::Areas).is_empty());
        assert_eq!(spoken("HatchUp", "area:h", 7), "HatchUp, 7 open tasks");
        assert_eq!(spoken("Today", "today", 5), "Today, 5 tasks");
        assert_eq!(spoken("Inbox", "inbox", 1), "Inbox, 1 item");
        assert_eq!(spoken("Upcoming", "upcoming", 0), "Upcoming");
    }
}
