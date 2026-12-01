//! Ready and Waiting, the two task lists beside Today
//! (`docs/specs/work-items.md`, 6), as the core works them out: Ready is
//! what can be done now (open, not on hold, not blocked, started and
//! scheduled by today), by note and heading; Waiting is what waits on
//! someone, by who. Each task is a row as on Today.

use std::rc::Rc;

use adw::prelude::*;

use daftar_core::{Day, Vault};

use crate::store::VaultStore;
use crate::task_rows::{self, RowActions};
use crate::today::{card, muted, plain};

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
        Rc::new(WorkList { widget, content, list, actions })
    }

    /// Draws the list again from the index.
    pub fn show(&self, store: &VaultStore) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let work = store.work();
        let head = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
        head.append(&gtk::Label::builder().label(self.list.title()).xalign(0.0).css_classes(["daftar-date"]).build());
        let groups: Vec<(String, Vec<usize>)> = match self.list {
            List::Ready => work
                .ready(Day::today())
                .into_iter()
                .map(|group| {
                    let note = Vault::title(&group.path);
                    (if group.heading.is_empty() { note } else { format!("{note} › {}", plain(&group.heading)) }, group.tasks)
                })
                .collect(),
            List::Waiting => work.waiting().into_iter().map(|group| (group.who, group.tasks)).collect(),
        };
        let count: usize = groups.iter().map(|(_, tasks)| tasks.len()).sum();
        let about = match self.list {
            List::Ready => "open, not on hold, not blocked, and started and scheduled by today",
            List::Waiting => "on hold, or waiting for someone",
        };
        head.append(&muted(&format!("{count} {} {about}", if count == 1 { "task" } else { "tasks" })));
        self.content.append(&head);
        let (icon, tint) = match self.list {
            List::Ready => ("media-playback-start-symbolic", "t-green"),
            List::Waiting => ("avatar-default-symbolic", "t-yellow"),
        };
        if groups.is_empty() {
            let empty = card("Nothing here", "emblem-ok-symbolic", "t-green", None);
            empty.append(&muted(match self.list {
                List::Ready => "No open task can be started today.",
                List::Waiting => "No open task waits for anyone.",
            }));
            self.content.append(&empty);
            return;
        }
        for (title, tasks) in groups {
            let group = card(&title, icon, tint, Some(tasks.len()));
            for i in tasks {
                group.append(&task_rows::row(&self.actions, &work, &work.tasks()[i], tint, true));
            }
            self.content.append(&group);
        }
    }
}
