//! An epic's panel above its note in the reader (`docs/specs/work-items.md`,
//! 5.5): one line with its status and progress, and under it the epic's
//! open tasks as rows, by the note that holds them, each ticking and opening
//! as a row of Today does. A disclosure folds it to its line, which is
//! remembered for each note until the app quits. Drawn by the window over
//! the reader, so the page, which is the Mac's, is not changed.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use adw::prelude::*;

use daftar_core::{EpicCard, Vault};

use crate::store::VaultStore;
use crate::task_rows::{self, RowActions};

thread_local! {
    /// The epics whose panel was folded, by path, for this session.
    static FOLDED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// The rows' height before they scroll: the note stays in view.
const ROWS_HEIGHT: i32 = 280;

pub struct EpicPanel {
    pub widget: gtk::Box,
    expander: gtk::Expander,
    summary: gtk::Label,
    rows: gtk::Box,
    /// The epic shown, whose folding the disclosure records.
    shown: Rc<RefCell<Option<String>>>,
    actions: RowActions,
}

impl EpicPanel {
    pub fn new(actions: RowActions) -> EpicPanel {
        let summary = gtk::Label::builder().xalign(0.0).css_classes(["heading"]).build();
        let rows = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).margin_top(6).build();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(ROWS_HEIGHT)
            .child(&rows)
            .build();
        let expander = gtk::Expander::builder().label_widget(&summary).child(&scroller).expanded(true).build();
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["daftar-card", "t-purple", "daftar-epic-panel"])
            .visible(false)
            .build();
        widget.append(&expander);
        let shown: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        {
            let shown = shown.clone();
            expander.connect_expanded_notify(move |expander| {
                let Some(path) = shown.borrow().clone() else { return };
                FOLDED.with(|folded| {
                    let mut folded = folded.borrow_mut();
                    if expander.is_expanded() {
                        folded.remove(&path);
                    } else {
                        folded.insert(path);
                    }
                });
            });
        }
        EpicPanel { widget, expander, summary, rows, shown, actions }
    }

    /// No panel: the vault changed, or the pane shows no note.
    pub fn hide(&self) {
        self.shown.borrow_mut().take();
        self.widget.set_visible(false);
    }

    /// The panel of the note at [path] when it is an epic, else none.
    pub fn show(&self, store: &VaultStore, path: Option<&str>) {
        let work = store.work();
        let card =
            path.and_then(|path| work.epics().get(path)).map(|epic| EpicCard { epic: epic.clone(), progress: work.progress(&epic.path) });
        let Some(card) = card else {
            self.hide();
            return;
        };
        while let Some(child) = self.rows.first_child() {
            self.rows.remove(&child);
        }
        self.summary.set_label(&card.summary());
        // By the note that holds them, in the vault's order.
        let mut note: Option<&str> = None;
        let open: Vec<usize> = work.epic_tasks(&card.epic.path).into_iter().filter(|&i| work.is_open(i)).collect();
        for &i in &open {
            let task = &work.tasks()[i];
            if note != Some(task.path.as_str()) {
                note = Some(task.path.as_str());
                self.rows.append(
                    &gtk::Label::builder()
                        .label(Vault::title(&task.path))
                        .tooltip_text(&task.path)
                        .xalign(0.0)
                        .ellipsize(gtk::pango::EllipsizeMode::End)
                        .margin_top(6)
                        .css_classes(["caption", "daftar-note", "heading"])
                        .build(),
                );
            }
            self.rows.append(&task_rows::row(&self.actions, &work, task, "t-purple", false));
        }
        if open.is_empty() {
            self.rows.append(&crate::today::muted("No open task belongs to this epic."));
        }
        // The disclosure as this note was left, before it is the note shown,
        // so setting it records nothing.
        self.shown.borrow_mut().take();
        self.expander.set_expanded(!FOLDED.with(|folded| folded.borrow().contains(&card.epic.path)));
        *self.shown.borrow_mut() = Some(card.epic.path);
        self.widget.set_visible(true);
    }
}
