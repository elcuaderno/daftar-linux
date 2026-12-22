//! Ready and Waiting, the two task lists beside Today
//! (`docs/specs/work-items.md`, 6), as the core works them out: Ready is
//! what can be done now (open, not on hold, not blocked, started and
//! scheduled by today), by note and heading; Waiting is what waits on
//! someone, by who. Each task is a row as on Today.

use std::rc::Rc;

use adw::prelude::*;

use daftar_core::{Day, EmptyStates, TaskStatuses, Vault};

use crate::empty_state::empty_state;
use crate::feed::{self, Feeder};
use crate::page_header::PageHeader;
use crate::store::VaultStore;
use crate::task_rows::{self, RowActions};
use crate::today::{card, plain};

/// A line of a list: a group's card, by its title and how many it holds,
/// or a task of it, by its index in the work items.
enum Line {
    Group(String, usize),
    Task(usize),
}

/// Which list a page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Ready,
    Waiting,
}

impl List {
    pub fn title(self) -> &'static str {
        match self {
            List::Ready => "Ready",
            List::Waiting => "Waiting",
        }
    }

    /// The page's name in a pane's stack.
    pub fn page(self) -> &'static str {
        match self {
            List::Ready => "ready",
            List::Waiting => "waiting",
        }
    }
}

pub struct WorkList {
    pub widget: gtk::ScrolledWindow,
    content: gtk::Box,
    list: List,
    actions: RowActions,
    /// The rows past the first screens, added while the loop is idle.
    feeder: Feeder,
}

impl WorkList {
    pub fn new(list: List, actions: RowActions) -> Rc<WorkList> {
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
        Rc::new(WorkList { widget, content, list, actions, feeder: Feeder::default() })
    }

    /// Draws the list again from the index.
    pub fn show(&self, store: &VaultStore) {
        self.feeder.stop();
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let work = store.focused_work();
        let today = Day::today();
        let about = match self.list {
            List::Ready => "Open, not on hold, not blocked, and started and scheduled by today",
            List::Waiting => "On hold, or waiting for someone",
        };
        let header = PageHeader::new(self.list.title(), Some(about));
        header.set_summary(&daftar_core::PageHeader::summary(&match self.list {
            List::Ready => daftar_core::PageHeader::ready(&work, today),
            List::Waiting => daftar_core::PageHeader::waiting(&work),
        }));
        header.set_focus(store.focus_name().as_deref());
        self.content.append(&header.widget);
        let groups: Vec<(String, Vec<usize>)> = match self.list {
            List::Ready => work
                .ready(today)
                .into_iter()
                .map(|group| {
                    let note = Vault::title(&group.path);
                    (if group.heading.is_empty() { note } else { format!("{note} › {}", plain(&group.heading)) }, group.tasks)
                })
                .collect(),
            List::Waiting => work.waiting().into_iter().map(|group| (group.who, group.tasks)).collect(),
        };
        let (icon, tint) = match self.list {
            List::Ready => ("media-playback-start-symbolic", "t-green"),
            List::Waiting => ("avatar-default-symbolic", "t-yellow"),
        };
        if groups.is_empty() {
            // Empty under a focus that hides what the whole vault has.
            if let Some(area) = store.focus_name() {
                let all = store.work();
                let hidden = match self.list {
                    List::Ready => !all.ready(today).is_empty(),
                    List::Waiting => !all.waiting().is_empty(),
                };
                if hidden {
                    let icon = if self.list == List::Ready { "ready" } else { "waiting" };
                    self.content.append(&empty_state(&EmptyStates::narrowed(icon, &area), false, None));
                    return;
                }
            }
            let state = match self.list {
                List::Ready => EmptyStates::ready_of(&work, today),
                List::Waiting => {
                    EmptyStates::waiting(TaskStatuses::current().first(daftar_core::TaskType::OnHold).map(|status| status.symbol))
                }
            };
            self.content.append(&empty_state(&state.writable(!store.read_only()), false, None));
            return;
        }
        // Each group's card, then its rows: the first screens now, the rest at idle.
        let lines: Vec<Line> = groups
            .into_iter()
            .flat_map(|(title, tasks)| std::iter::once(Line::Group(title, tasks.len())).chain(tasks.into_iter().map(Line::Task)))
            .collect();
        let (content, actions, work) = (self.content.downgrade(), self.actions.clone(), Rc::new(work));
        let group: std::cell::RefCell<Option<gtk::Box>> = std::cell::RefCell::new(None);
        self.feeder.feed(lines, feed::FIRST, feed::BATCH, move |line| {
            let Some(content) = content.upgrade() else { return };
            match line {
                Line::Group(title, count) => {
                    let card = card(title, icon, tint, Some(*count));
                    content.append(&card);
                    *group.borrow_mut() = Some(card);
                }
                Line::Task(i) => {
                    if let Some(card) = group.borrow().as_ref() {
                        card.append(&task_rows::row(&actions, &work, &work.tasks()[*i], tint, true));
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty vault's Ready page shows the empty state (view test 55):
    /// one icon, the title, the line and one button, which opens Upcoming.
    /// Needs a display: `xvfb-run -a cargo test -p daftar -- --ignored
    /// the_ready_page_shows`.
    #[test]
    #[ignore = "needs a display"]
    fn the_ready_page_shows_the_empty_state() {
        gtk::init().unwrap();
        adw::init().unwrap();
        let root = tempfile::tempdir().unwrap();
        let index = Vault::index(root.path(), None);
        let store = VaultStore::new(root.path().to_path_buf(), index, std::sync::Arc::new(daftar_core::SearchIndex::new()));
        let actions = RowActions { open: Rc::new(|_, _| {}), toggle: Rc::new(|_, _, _| {}), edit: Rc::new(|_, _| {}) };
        let page = WorkList::new(List::Ready, actions);
        page.show(&store);
        let widgets = crate::page_header::descendants(page.widget.upcast_ref());
        let states: Vec<adw::StatusPage> = widgets.iter().filter_map(|w| w.clone().downcast::<adw::StatusPage>().ok()).collect();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].title(), "All clear");
        assert_eq!(states[0].description().as_deref(), Some("No task can be started today."));
        assert!(states[0].paintable().is_some_and(|picture| picture.is::<crate::panda::Panda>()));
        let buttons: Vec<gtk::Button> =
            crate::page_header::descendants(states[0].upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).collect();
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0].label().as_deref(), Some("Show Upcoming"));
        assert_eq!(buttons[0].action_name().as_deref(), Some("win.upcoming"));
    }
}
