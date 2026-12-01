//! The places a window shows instead of a note (`docs/specs/redesign.md`,
//! sections 3 and 5): Upcoming, Tasks at the view shown last, the Inbox
//! (until its page, the inbox note at its end), a place by its link, the
//! sidebar's counts and the row of the page on screen.

use std::rc::Rc;

use adw::prelude::*;

use daftar_core::{CountFacts, Day, Destination, Inbox, JobKeys, JobSearch, PlaceCounts, TaskView, Vault};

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
        self.set_titles(tab, &self.vault_name(), "");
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

    /// Ctrl+1: the inbox note (`scratchpad.note`, else `Scratchpad.md`) at
    /// its end, in the editor, until the Inbox page of wave 2.
    pub(super) fn open_inbox(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        let path = Inbox::path(self.settings.borrow().file.string("scratchpad.note").as_deref());
        let Some(text) = store.index().files.contains(&path).then(|| store.text(&path)).flatten() else {
            self.notice(&format!("No inbox yet: Capture writes to {path}."));
            return;
        };
        let last = text.trim_end_matches(['\n', '\r']).split('\n').count().saturating_sub(1);
        self.open_line(&path, last);
        if !self.read_only.get() && !self.tab().editing() {
            self.toggle_edit();
        }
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
            Destination::Inbox => self.open_inbox(),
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
        let facts = CountFacts {
            today: Day::today(),
            index: &index,
            tasks: &tasks,
            work: &work,
            jobs: &jobs,
            job_keys: &keys,
            cards_due: 0,
            updated: store.updated_since_read().len(),
        };
        let inbox = Inbox::path(self.settings.borrow().file.string("scratchpad.note").as_deref());
        let text = index.files.contains(&inbox).then(|| store.text(&inbox)).flatten();
        let counts = PlaceCounts::new(&facts, text.as_deref());
        drop(index);
        self.places.set_layout(&daftar_core::Sidebar::of(&self.settings.borrow().file));
        self.places.set_counts(&counts);
        self.select_place(&self.tab());
    }

    /// The sidebar's row of the page [tab] shows, while it is the chosen one.
    pub(super) fn select_place(&self, tab: &Rc<Tab>) {
        if !self.is_chosen(tab) {
            return;
        }
        let shown = tab.showing();
        let place = match shown.as_deref() {
            Some(page @ ("today" | "upcoming" | "board" | "epics")) => Some(page),
            Some(page) if page == List::Ready.page() || page == List::Waiting.page() => Some(page),
            Some("reader" | "editor") if tab.current().is_some_and(|path| self.is_inbox(&path)) => Some("inbox"),
            _ => None,
        };
        self.places.select(place);
    }

    fn is_inbox(&self, path: &str) -> bool {
        Vault::is_note(path) && path == Inbox::path(self.settings.borrow().file.string("scratchpad.note").as_deref())
    }
}
