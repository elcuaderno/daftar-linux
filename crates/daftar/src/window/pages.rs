//! The places a window shows instead of a note (`docs/specs/redesign.md`,
//! sections 3 and 5): Upcoming, Tasks at the view shown last, the Inbox
//! (until its page, the inbox note at its end), a place by its link, the
//! sidebar's counts and the row of the page on screen.

use std::rc::Rc;

use adw::prelude::*;

use daftar_core::{CountFacts, Day, Destination, Inbox, JobKeys, JobSearch, PlaceCounts, TaskView};

use super::{Tab, Window};
use crate::work_lists::List;

impl Window {
    /// The vault's name, which the window's title shows over a work page.
    fn vault_name(&self) -> String {
        let root = self.store.borrow().as_ref().map(|store| store.root.clone());
        root.and_then(|root| root.file_name().map(|name| name.to_string_lossy().into_owned())).unwrap_or_else(|| "Daftar".into())
    }

    /// A place's titles: the tab says [place], and the window's title the
    /// vault's name, since the page's own header names the place (section 12.1).
    pub(super) fn set_place_titles(&self, tab: &Rc<Tab>, place: &str) {
        // The focus's area is the window's subtitle (section 6.4).
        let focus = self.store.borrow().as_ref().and_then(|store| store.focus_name()).unwrap_or_default();
        self.set_titles(tab, &self.vault_name(), &focus);
        if tab.group.is_focused(tab)
            && let Some(page) = tab.group.page.borrow().as_ref()
        {
            page.set_title(place);
            page.set_tooltip(place);
        }
    }

    /// Ctrl+3: Upcoming, drawn from the index as it is now.
    pub(super) fn show_upcoming(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        if !self.leave_editor() {
            return;
        }
        let tab = self.tab();
        tab.upcoming.show(&store);
        *tab.crumb.borrow_mut() = None;
        self.set_place_titles(&tab, "Upcoming");
        tab.stack.set_visible_child_name("upcoming");
        self.split.set_show_content(true);
    }

    /// Ctrl+4: Tasks, at the view shown last in this window, Ready the first time.
    pub(super) fn show_tasks(&self) {
        self.show_view(self.last_view.get());
    }

    fn show_view(&self, view: TaskView) {
        let action = match view {
            TaskView::Ready => "win.ready",
            TaskView::Waiting => "win.waiting",
            TaskView::Board => "win.board",
            TaskView::Epics => "win.epics",
        };
        let _ = WidgetExt::activate_action(&self.window, action, None);
    }

    /// The inbox note's path: `scratchpad.note`, else `Scratchpad.md`.
    fn inbox_path(&self) -> String {
        Inbox::path(self.settings.borrow().file.string("scratchpad.note").as_deref())
    }

    /// Ctrl+1: the Inbox page, the items of the inbox note (section 3.4).
    pub(super) fn show_inbox(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        if !self.leave_editor() {
            return;
        }
        let tab = self.tab();
        tab.inbox.show(&store, &self.inbox_path());
        *tab.crumb.borrow_mut() = None;
        self.set_place_titles(&tab, "Inbox");
        tab.stack.set_visible_child_name("inbox");
        self.split.set_show_content(true);
    }

    /// Updates: the notes changed on disk since they were read (section 3.6).
    pub(super) fn show_updates(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        if !self.leave_editor() {
            return;
        }
        let tab = self.tab();
        tab.updates.show(&store);
        *tab.crumb.borrow_mut() = None;
        self.set_place_titles(&tab, "Updates");
        tab.stack.set_visible_child_name("updates");
        self.split.set_show_content(true);
    }

    /// The note at [path] opened at [line] in the editor, as the Inbox's rows open it.
    pub(super) fn open_in_editor(&self, path: &str, line: usize) {
        self.open_line(path, line);
        if !self.read_only.get() && !self.tab().editing() {
            self.toggle_edit();
        }
    }

    /// The Inbox's Open Scratchpad: the inbox note at its end, in the editor.
    pub(super) fn open_inbox(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        let path = self.inbox_path();
        let Some(text) = store.index().files.contains(&path).then(|| store.text(&path)).flatten() else {
            self.notice(&format!("No inbox yet: Capture writes to {path}."));
            return;
        };
        let last = text.trim_end_matches(['\n', '\r']).split('\n').count().saturating_sub(1);
        self.open_in_editor(&path, last);
    }

    /// The place a `daftar://open?path=` link names; one Linux has not
    /// built opens Today with a notice that says so.
    pub(super) fn go_to(&self, place: Destination) {
        if !place.is_built(daftar_core::settings::Platform::Linux, crate::command_table::table()) {
            self.show_today();
            self.notice(&place.not_built("Linux"));
            return;
        }
        match place {
            Destination::Inbox => self.show_inbox(),
            Destination::Updates => self.show_updates(),
            Destination::Today => self.show_today(),
            Destination::Upcoming => self.show_upcoming(),
            Destination::Tasks => self.show_tasks(),
            Destination::View(view) => self.show_view(view),
            _ => self.show_today(),
        }
    }

    /// The sidebar's counts, read again from the index.
    pub(super) fn refresh_places(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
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
        let inbox = Inbox::path(self.settings.borrow().file.string("scratchpad.note").as_deref());
        let text = index.files.contains(&inbox).then(|| store.text(&inbox)).flatten();
        let counts = PlaceCounts::new(&facts, text.as_deref());
        drop(index);
        self.places.set_layout(&daftar_core::Sidebar::of(&self.settings.borrow().file), &areas, &store.index(), Some(&store.root));
        self.places.set_counts(&counts);
        self.places.set_focus(focus.as_ref());
        let layout = daftar_core::Sidebar::of(&self.settings.borrow().file);
        self.sidebar.set_updates_count(counts.updates);
        self.sidebar.set_updates_shown(!layout.hides(&daftar_core::SidebarPlace::Updates));
        self.select_place(&self.tab());
    }

    /// The sidebar's row of the page [tab] shows, while it is the chosen one.
    pub(super) fn select_place(&self, tab: &Rc<Tab>) {
        if !self.is_chosen(tab) {
            return;
        }
        let shown = tab.showing();
        let place = match shown.as_deref() {
            Some(page @ ("today" | "upcoming" | "board" | "epics" | "inbox" | "updates")) => Some(page),
            Some(page) if page == List::Ready.page() || page == List::Waiting.page() => Some(page),
            _ => None,
        };
        self.places.select(place);
    }

    /// Hide from Sidebar and Show Hidden Places (section 2.6): `sidebar.hidden`
    /// written where a setting is written, and the sidebar drawn again.
    pub(super) fn add_place_actions(&self) {
        let hide = gtk::gio::SimpleAction::new("hide-place", Some(gtk::glib::VariantTy::STRING));
        let this = self.clone();
        hide.connect_activate(move |_, target| {
            let Some(id) = target.and_then(gtk::glib::Variant::get::<String>) else { return };
            let mut hidden = daftar_core::Sidebar::of(&this.settings.borrow().file).hidden;
            if !hidden.contains(&id) {
                hidden.push(id.clone());
            }
            this.write_hidden(hidden, &format!("{} hidden from the sidebar", this.place_title(&id)));
        });
        self.window.add_action(&hide);
        let show = gtk::gio::SimpleAction::new("show-hidden-places", Some(gtk::glib::VariantTy::STRING));
        let this = self.clone();
        show.connect_activate(move |_, target| {
            let Some(section) = target.and_then(gtk::glib::Variant::get::<String>) else { return };
            let hidden = daftar_core::Sidebar::of(&this.settings.borrow().file).hidden;
            let kept: Vec<String> = hidden
                .into_iter()
                .filter(|id| daftar_core::SidebarPlace::parse(id).is_none_or(|place| place.section().title() != section))
                .collect();
            this.write_hidden(kept, &format!("The hidden places of {section} are shown"));
        });
        self.window.add_action(&show);
    }

    fn place_title(&self, id: &str) -> String {
        let areas = self.store.borrow().as_ref().map_or_default(|store| store.areas());
        match daftar_core::SidebarPlace::parse(id) {
            Some(daftar_core::SidebarPlace::Area(Some(area))) => areas.get(&area).map_or(area, |a| a.name.clone()),
            Some(place) => place.title().to_string(),
            None => id.to_string(),
        }
    }

    fn write_hidden(&self, hidden: Vec<String>, said: &str) {
        let written = self.settings.borrow_mut().set("sidebar.hidden", daftar_core::Value::Strings(hidden));
        match written {
            Ok(()) => {
                self.window.upcast_ref::<gtk::Widget>().announce(said, gtk::AccessibleAnnouncementPriority::Medium);
                self.refresh_places();
            }
            Err(error) => self.notice(&format!("The sidebar was not changed: {error}")),
        }
    }
}
