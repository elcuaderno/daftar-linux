//! Ctrl+8: the vault's tasks on a board, as on the Mac. Columns by status,
//! by day or by file; a card dragged to a status or a day column changes its
//! line in the note as the Tasks plugin would write it, and only while the
//! line still holds the task the card showed. A click opens the task's note
//! at its line; a right click edits it or moves it.
//!
//! The keys: arrows or hjkl go from card to card and column to column, Space
//! ticks, Enter edits, o opens the note, g and G go to a column's first and
//! last card, and Shift with Left or Right (or H, L) moves the card to the
//! next column, as dropping it there would.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use daftar_core::text::{direction, slugs};
use daftar_core::{BoardDrop, Column, Day, Grouping, TaskBoard, TaskStatuses, Vault, VaultTask, WorkItems};

use daftar_core::{BoardFacts, EmptyAction, EmptyStates};

use crate::empty_state::{PageAction, empty_state};
use crate::page_header::PageHeader;
use crate::store::VaultStore;
use crate::today::{plain, priority};

/// How many days back the Done and Cancelled columns reach, unless all closed
/// tasks are asked for.
const CLOSED_WITHIN: i64 = 14;

/// Opens or edits the task at a line of a note.
pub type AtLine = Rc<dyn Fn(&str, usize)>;
/// Ticks the task at a line of a note, which had this status.
pub type Toggle = Rc<dyn Fn(&str, usize, char)>;
/// Writes a task dropped on a column.
pub type Move = Rc<dyn Fn(&VaultTask, &BoardDrop)>;

/// What the window does for the board.
pub struct Handlers {
    pub open: AtLine,
    pub toggle: Toggle,
    pub edit: AtLine,
    pub moved: Move,
    /// Copy ID, or Add ID when the task has none.
    pub id: AtLine,
    /// Blocked by…: the task that must be closed first, picked.
    pub block: AtLine,
}

pub struct Board {
    pub widget: gtk::Box,
    pub header: PageHeader,
    columns: gtk::Box,
    /// The empty state, in place of the columns when no card shows.
    empty: adw::Bin,
    stack: gtk::Stack,
    files: gtk::DropDown,
    all_closed: gtk::ToggleButton,
    filter: gtk::SearchEntry,
    grouping: Cell<Grouping>,
    /// The notes in the file filter, after "All Notes".
    file_paths: RefCell<Vec<String>>,
    query: RefCell<String>,
    store: RefCell<Option<Rc<VaultStore>>>,
    /// The vault's work items as the board was drawn: what holds each card.
    work: RefCell<Option<Rc<WorkItems>>>,
    handlers: Handlers,
    /// The cards on screen, column by column, with their tasks.
    grid: RefCell<Vec<Vec<(gtk::Box, VaultTask)>>>,
    /// What each column on screen writes on a card moved to it.
    drops: RefCell<Vec<Option<BoardDrop>>>,
    /// The card with the keyboard's focus, as (column, row).
    focused: Rc<Cell<Option<(usize, usize)>>>,
    /// Where the focus goes after the next draw: the task by its id, else
    /// the same place.
    refocus: RefCell<Option<(String, usize, usize)>>,
    /// The board itself, for a column's next page.
    this: RefCell<std::rc::Weak<Board>>,
}

/// The board's views, in the switch's order.
const GROUPINGS: [(Grouping, &str); 3] = [(Grouping::Status, "Status"), (Grouping::Day, "Day"), (Grouping::File, "File")];

/// A view's name in the switch.
fn grouping_name(grouping: Grouping) -> &'static str {
    match grouping {
        Grouping::Status => "status",
        Grouping::Day => "day",
        Grouping::File => "file",
    }
}

/// Cards drawn at a time in a column.
const PAGE: usize = 40;

/// What a key does on a focused card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKey {
    /// Focus by columns and rows.
    Go(isize, isize),
    First,
    Last,
    /// Move the card to the column this many columns over.
    Move(isize),
    Toggle,
    Edit,
    Open,
}

/// The key's meaning on a card, with no Control, Alt or Super held.
pub fn card_key(key: gdk::Key, shift: bool) -> Option<CardKey> {
    use gdk::Key;
    Some(match key {
        Key::Left if shift => CardKey::Move(-1),
        Key::Right if shift => CardKey::Move(1),
        Key::H => CardKey::Move(-1),
        Key::L => CardKey::Move(1),
        Key::Left | Key::h => CardKey::Go(-1, 0),
        Key::Right | Key::l => CardKey::Go(1, 0),
        Key::Up | Key::k => CardKey::Go(0, -1),
        Key::Down | Key::j => CardKey::Go(0, 1),
        Key::Home | Key::g => CardKey::First,
        Key::End | Key::G => CardKey::Last,
        Key::space => CardKey::Toggle,
        Key::Return | Key::KP_Enter => CardKey::Edit,
        Key::o => CardKey::Open,
        _ => return None,
    })
}

/// The card [step] leads to from [at], in columns of [lengths] cards: up and
/// down within a column, stopping at its ends; left and right to the nearest
/// column that has cards, at the same row or its last.
pub fn step(lengths: &[usize], at: (usize, usize), step: (isize, isize)) -> Option<(usize, usize)> {
    let (column, row) = at;
    if step.0 == 0 {
        let row = row.checked_add_signed(step.1)?;
        return (row < *lengths.get(column)?).then_some((column, row));
    }
    let mut next = column;
    loop {
        next = next.checked_add_signed(step.0.signum())?;
        let length = *lengths.get(next)?;
        if length > 0 {
            return Some((next, row.min(length - 1)));
        }
    }
}

impl Board {
    pub fn new(handlers: Handlers) -> Rc<Board> {
        let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["daftar-page"]).build();
        let header = PageHeader::new("Board", None);
        // The view switch first, then the filters (redesign.md 12.1).
        let groupings = adw::ToggleGroup::builder().css_classes(["round"]).build();
        for (grouping, label) in GROUPINGS {
            groupings.add(adw::Toggle::builder().name(grouping_name(grouping)).label(label).build());
        }
        groupings.set_active_name(Some(grouping_name(Grouping::Status)));
        header.add(&groupings);
        let files = gtk::DropDown::from_strings(&["All Notes"]);
        files.set_tooltip_text(Some("Only the tasks of one note"));
        header.add(&files);
        let all_closed = gtk::ToggleButton::builder()
            .label("Closed")
            .tooltip_text("Every done and cancelled task, not only the last two weeks'")
            .build();
        header.add(&all_closed);
        let filter = gtk::SearchEntry::builder().placeholder_text("Filter").width_chars(16).build();
        header.add(&filter);
        header.widget.add_css_class("full-width");
        widget.append(&header.widget);

        let columns = gtk::Box::builder().spacing(14).margin_start(16).margin_end(16).margin_bottom(16).vexpand(true).build();
        let scroller = gtk::ScrolledWindow::builder()
            .vscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&columns)
            .css_classes(["daftar-page"])
            .build();
        follow_focus(&scroller);
        let empty = adw::Bin::new();
        let stack = gtk::Stack::new();
        stack.add_named(&scroller, Some("columns"));
        stack.add_named(&empty, Some("empty"));
        widget.append(&stack);

        let board = Rc::new(Board {
            widget,
            header,
            columns,
            empty,
            stack,
            files,
            all_closed,
            filter: filter.clone(),
            grouping: Cell::new(Grouping::Status),
            file_paths: RefCell::new(Vec::new()),
            query: RefCell::new(String::new()),
            store: RefCell::new(None),
            work: RefCell::new(None),
            handlers,
            grid: RefCell::new(Vec::new()),
            drops: RefCell::new(Vec::new()),
            focused: Rc::new(Cell::new(None)),
            refocus: RefCell::new(None),
            this: RefCell::new(std::rc::Weak::new()),
        });
        *board.this.borrow_mut() = Rc::downgrade(&board);
        {
            // The keys of a focused card reach the columns as they bubble up.
            let keys = gtk::EventControllerKey::new();
            let this = Rc::downgrade(&board);
            keys.connect_key_pressed(move |_, key, _, state| {
                let held = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK;
                let Some(this) = this.upgrade() else { return glib::Propagation::Proceed };
                match card_key(key, state.contains(gdk::ModifierType::SHIFT_MASK)).filter(|_| !state.intersects(held)) {
                    Some(key) if this.key(key) => glib::Propagation::Stop,
                    _ => glib::Propagation::Proceed,
                }
            });
            board.columns.add_controller(keys);
        }
        {
            let this = Rc::downgrade(&board);
            groupings.connect_active_name_notify(move |group| {
                let Some(this) = this.upgrade() else { return };
                let Some(grouping) = group.active_name().and_then(|name| GROUPINGS.into_iter().find(|(g, _)| grouping_name(*g) == name))
                else {
                    return;
                };
                this.grouping.set(grouping.0);
                this.all_closed.set_visible(grouping.0 == Grouping::Status);
                this.draw();
            });
        }
        {
            let this = Rc::downgrade(&board);
            board.files.connect_selected_notify(move |_| {
                if let Some(this) = this.upgrade() {
                    this.draw();
                }
            });
        }
        {
            let this = Rc::downgrade(&board);
            board.all_closed.connect_toggled(move |_| {
                if let Some(this) = this.upgrade() {
                    this.draw();
                }
            });
        }
        {
            let this = Rc::downgrade(&board);
            filter.connect_search_changed(move |entry| {
                if let Some(this) = this.upgrade() {
                    *this.query.borrow_mut() = entry.text().to_string();
                    this.draw();
                }
            });
        }
        {
            // Enter in the filter: on to the cards it left.
            let this = Rc::downgrade(&board);
            filter.connect_activate(move |_| {
                if let Some(this) = this.upgrade() {
                    this.focus_cards();
                }
            });
        }
        board
    }

    /// Puts the keyboard on the first card, unless it is on a card already.
    pub fn focus_cards(&self) {
        if self.columns.focus_child().is_some() {
            return;
        }
        let lengths: Vec<usize> = self.grid.borrow().iter().map(Vec::len).collect();
        if let Some(column) = lengths.iter().position(|&length| length > 0) {
            self.focus_at((column, 0));
        }
    }

    fn focus_at(&self, (column, row): (usize, usize)) {
        if let Some((card, _)) = self.grid.borrow().get(column).and_then(|cards| cards.get(row)) {
            card.grab_focus();
        }
    }

    /// Does what [key] means on the focused card; false when it means nothing there.
    fn key(&self, key: CardKey) -> bool {
        let Some(at) = self.focused.get() else { return false };
        let Some(task) = self.grid.borrow().get(at.0).and_then(|cards| cards.get(at.1)).map(|(_, task)| task.clone()) else {
            return false;
        };
        let lengths: Vec<usize> = self.grid.borrow().iter().map(Vec::len).collect();
        match key {
            CardKey::Go(columns, rows) => {
                if let Some(next) = step(&lengths, at, (columns, rows)) {
                    self.focus_at(next);
                }
            }
            CardKey::First => self.focus_at((at.0, 0)),
            CardKey::Last => self.focus_at((at.0, lengths[at.0].saturating_sub(1))),
            CardKey::Move(columns) => {
                let Some(to) = at.0.checked_add_signed(columns) else { return true };
                let Some(drop) = self.drops.borrow().get(to).cloned().flatten() else { return true };
                *self.refocus.borrow_mut() = Some((task.id(), to, at.1));
                (self.moved())(&task, &drop);
            }
            CardKey::Toggle => {
                *self.refocus.borrow_mut() = Some((task.id(), at.0, at.1));
                (self.toggle())(&task.path, task.task.line, task.task.status);
            }
            CardKey::Edit => {
                *self.refocus.borrow_mut() = Some((task.id(), at.0, at.1));
                (self.edit())(&task.path, task.task.line);
            }
            CardKey::Open => (self.open())(&task.path, task.task.line),
        }
        true
    }

    /// Draws the board again from [store]'s index, keeping the filters.
    pub fn show(&self, store: Rc<VaultStore>) {
        *self.store.borrow_mut() = Some(store.clone());
        // The notes that hold tasks, by title, for the file filter.
        let mut paths: Vec<String> = store.focused_tasks().into_iter().map(|t| t.path).collect();
        paths.sort_by(|a, b| daftar_core::text::standard_compare(&Vault::title(a), &Vault::title(b)).then(a.cmp(b)));
        paths.dedup();
        if *self.file_paths.borrow() != paths {
            let chosen = self.chosen_file();
            let mut names = vec!["All Notes".to_string()];
            names.extend(paths.iter().map(|p| Vault::title(p)));
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let at = chosen.and_then(|c| paths.iter().position(|p| *p == c)).map_or(0, |i| i as u32 + 1);
            *self.file_paths.borrow_mut() = paths;
            self.files.set_model(Some(&gtk::StringList::new(&names)));
            self.files.set_selected(at);
        }
        self.draw();
    }

    fn chosen_file(&self) -> Option<String> {
        let at = self.files.selected();
        if at == 0 || at == gtk::INVALID_LIST_POSITION {
            return None;
        }
        self.file_paths.borrow().get(at as usize - 1).cloned()
    }

    fn draw(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        let tasks = shown(store.focused_tasks(), self.chosen_file().as_deref(), &self.query.borrow());
        self.header.set_focus(store.focus_name().as_deref());
        let open = tasks.iter().filter(|t| t.task.is_open()).count();
        let within = (!self.all_closed.is_active()).then_some(CLOSED_WITHIN);
        // A Waiting column in a vault with an `ON_HOLD` status.
        let statuses = TaskStatuses::current();
        let columns = TaskBoard::columns_in(&statuses, &tasks, self.grouping.get(), Day::today(), within);
        *self.work.borrow_mut() = Some(Rc::new(store.focused_work()));
        // A focused card is focused again after the draw: the same task, else the same place.
        let had_focus = self.columns.focus_child().is_some();
        if had_focus
            && self.refocus.borrow().is_none()
            && let Some((column, row)) = self.focused.get()
            && let Some((_, task)) = self.grid.borrow().get(column).and_then(|cards| cards.get(row))
        {
            *self.refocus.borrow_mut() = Some((task.id(), column, row));
        }
        let refocus = self.refocus.take();
        self.focused.set(None);
        self.grid.borrow_mut().clear();
        self.drops.borrow_mut().clear();
        while let Some(child) = self.columns.first_child() {
            self.columns.remove(&child);
        }
        let closed = columns.iter().flat_map(|c| c.tasks.iter()).filter(|t| !t.task.is_open()).count();
        let note = self.chosen_file().map(|path| Vault::title(&path));
        self.header.set_summary(&daftar_core::PageHeader::summary(&daftar_core::PageFacts::Board {
            open,
            closed,
            all_closed: self.all_closed.is_active(),
            note: note.clone(),
        }));
        if columns.iter().all(|c| c.tasks.is_empty()) {
            let listed = store.focused_tasks();
            let query = self.query.borrow().clone();
            let state = match store.focus_name() {
                Some(area) if listed.is_empty() && !store.listed_tasks().is_empty() => EmptyStates::narrowed("board", &area),
                _ => EmptyStates::board(&BoardFacts {
                    query: &query,
                    note: note.as_deref(),
                    any_task: !listed.is_empty(),
                    any_open: listed.iter().any(|t| t.task.is_open()),
                    ..BoardFacts::default()
                }),
            };
            let this = self.this.borrow().clone();
            let page: PageAction = Rc::new(move |action| {
                let Some(this) = this.upgrade() else { return };
                match action {
                    EmptyAction::ShowAllNotes => this.files.set_selected(0),
                    EmptyAction::ClearFilter => this.filter.set_text(""),
                    _ => {}
                }
            });
            self.empty.set_child(Some(&empty_state(&state.writable(!store.read_only()), false, Some(page))));
            self.stack.set_visible_child_name("empty");
            return;
        }
        self.stack.set_visible_child_name("columns");
        let targets: Vec<(String, BoardDrop)> = TaskBoard::columns_in(&statuses, &[], self.grouping.get(), Day::today(), None)
            .into_iter()
            .filter_map(|c| Some((c.title, c.drop?)))
            .collect();
        let tasks = Rc::new(tasks);
        for (at, column) in columns.iter().enumerate() {
            self.grid.borrow_mut().push(Vec::new());
            self.drops.borrow_mut().push(column.drop.clone());
            self.columns.append(&self.column(at, column, &tasks, &targets));
        }
        if let Some((id, column, row)) = refocus {
            let grid = self.grid.borrow();
            let found = grid.iter().enumerate().find_map(|(c, cards)| cards.iter().position(|(_, t)| t.id() == id).map(|r| (c, r)));
            let lengths: Vec<usize> = grid.iter().map(Vec::len).collect();
            drop(grid);
            let place = found.or_else(|| match lengths.get(column) {
                Some(&length) if length > 0 => Some((column, row.min(length - 1))),
                _ => step(&lengths, (column, row), (-1, 0)).or_else(|| step(&lengths, (column, row), (1, 0))),
            });
            if let Some(place) = place {
                self.focus_at(place);
            }
        }
    }

    fn column(&self, at: usize, column: &Column, tasks: &Rc<Vec<VaultTask>>, targets: &[(String, BoardDrop)]) -> gtk::Box {
        let tint = tint(column);
        let outer = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .width_request(300)
            .css_classes(["daftar-column", &tint])
            .build();
        let head = gtk::Box::builder().spacing(8).css_classes(["column-head"]).build();
        head.append(&gtk::Box::builder().valign(gtk::Align::Center).css_classes(["column-dot"]).build());
        head.append(
            &gtk::Label::builder()
                .label(&column.title)
                .hexpand(true)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .css_classes(["heading"])
                .build(),
        );
        head.append(&gtk::Label::builder().label(column.tasks.len().to_string()).css_classes(["daftar-count", &tint, "numeric"]).build());
        outer.append(&head);
        let cards = card_group(&column.title, column.tasks.len());
        self.more_cards(&cards, at, Rc::new(column.tasks.clone()), 0, &tint, Rc::new(targets.to_vec()));
        let scroller = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&cards).build();
        follow_focus(&scroller);
        outer.append(&scroller);

        // A card dropped here: its id is `path:line`, found again in [tasks].
        if let Some(drop) = column.drop.clone() {
            let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
            // Every column shares the one list.
            let tasks = tasks.clone();
            let moved = self.moved();
            target.connect_drop(move |_, value, _, _| {
                let Ok(id) = value.get::<String>() else { return false };
                let Some(task) = tasks.iter().find(|t| t.id() == id) else { return false };
                moved(task, &drop);
                true
            });
            // Weakly: the column holds the target, which would hold the column.
            let lit = outer.downgrade();
            target.connect_enter(move |_, _, _| {
                if let Some(lit) = lit.upgrade() {
                    lit.add_css_class("drop-target");
                }
                gdk::DragAction::MOVE
            });
            let lit = outer.downgrade();
            target.connect_leave(move |_| {
                if let Some(lit) = lit.upgrade() {
                    lit.remove_css_class("drop-target");
                }
            });
            outer.add_controller(target);
        }
        outer
    }

    /// The cards of a column from [from], a page of them, and a button for
    /// the next page: a column of thousands is drawn as it is read.
    fn more_cards(
        &self,
        cards: &gtk::Box,
        at: usize,
        tasks: Rc<Vec<VaultTask>>,
        from: usize,
        tint: &str,
        targets: Rc<Vec<(String, BoardDrop)>>,
    ) {
        let to = (from + PAGE).min(tasks.len());
        for (row, task) in tasks.iter().enumerate().take(to).skip(from) {
            cards.append(&self.card(task, tint, &targets, (at, row)));
        }
        if to >= tasks.len() {
            return;
        }
        let left = tasks.len() - to;
        let more = gtk::Button::builder()
            .label(format!("Show {} more of {left}", PAGE.min(left)))
            .css_classes(["flat", "caption"])
            .focusable(false)
            .build();
        let (weak, cards_box, tint) = (self.this.borrow().clone(), cards.downgrade(), tint.to_string());
        more.connect_clicked(move |button| {
            let Some(cards_box) = cards_box.upgrade() else { return };
            cards_box.remove(button);
            if let Some(board) = weak.upgrade() {
                board.more_cards(&cards_box, at, tasks.clone(), to, &tint, targets.clone());
            }
        });
        cards.append(&more);
    }

    /// What the open blockers of [task] are, as its card marks them.
    fn blocked(&self, task: &VaultTask) -> Option<String> {
        let work = self.work.borrow();
        let work = work.as_ref()?;
        work.blocked_text(work.find(&task.path, task.task.line)?)
    }

    fn card(&self, task: &VaultTask, tint: &str, targets: &[(String, BoardDrop)], at: (usize, usize)) -> gtk::Box {
        let t = &task.task;
        let card = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .css_classes(["board-card"])
            .tooltip_text(&task.path)
            .focusable(true)
            .accessible_role(gtk::AccessibleRole::Group)
            .build();
        let status = TaskStatuses::current().status(t.status).name;
        card.update_property(&[gtk::accessible::Property::Label(&spoken(task, &status, self.blocked(task).as_deref()))]);
        {
            let focused = self.focused.clone();
            let focus = gtk::EventControllerFocus::new();
            focus.connect_enter(move |_| focused.set(Some(at)));
            card.add_controller(focus);
        }
        self.grid.borrow_mut()[at.0].push((card.clone(), task.clone()));
        if !t.is_open() {
            card.add_css_class("is-closed");
        }
        let top = gtk::Box::builder().spacing(8).build();
        // Space ticks the focused card: the box itself never takes the focus.
        let check = gtk::CheckButton::builder().valign(gtk::Align::Start).active(!t.is_open()).focusable(false).build();
        check.set_inconsistent(daftar_core::TaskState::new(t.status) == daftar_core::TaskType::InProgress);
        let does = if t.is_open() { "Complete" } else { "Open again" };
        check.set_tooltip_text(Some(does));
        check.update_property(&[gtk::accessible::Property::Label(&crate::task_rows::box_label(does, &t.text))]);
        {
            let toggle = self.toggle();
            let (path, line, status) = (task.path.clone(), t.line, t.status);
            check.connect_toggled(move |_| toggle(&path, line, status));
        }
        top.append(&check);
        let text = plain(&t.text);
        let rtl = direction::starts_rtl(&text);
        top.append(
            &gtk::Label::builder()
                .label(&text)
                .wrap(true)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .lines(4)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .hexpand(true)
                .xalign(if rtl { 1.0 } else { 0.0 })
                .css_classes(["board-text"])
                .build(),
        );
        card.append(&top);
        if let Some(reason) = &t.reason {
            card.append(&crate::task_edit::reason_label(reason, rtl));
        }
        if let Some(work) = self.work.borrow().as_ref()
            && let Some(marks) = crate::task_rows::work_marks(work, task, true, &self.open(), rtl)
        {
            card.append(&marks);
        }
        let meta = gtk::Box::builder().spacing(5).css_classes(["caption"]).build();
        if let Some(badge) = crate::task_edit::status_badge(t.status) {
            meta.append(&badge);
        }
        meta.append(
            &gtk::Label::builder()
                .label(Vault::title(&task.path))
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .css_classes(["daftar-note"])
                .build(),
        );
        if !t.section.is_empty() {
            meta.append(
                &gtk::Label::builder()
                    .label(format!("› {}", t.section))
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .css_classes(["daftar-muted"])
                    .build(),
            );
        }
        meta.append(&gtk::Box::builder().hexpand(true).build());
        if t.recurring.is_some() {
            meta.append(&gtk::Label::builder().label("🔁").tooltip_text(t.recurring.as_deref().unwrap_or("")).build());
        }
        if let Some((mark, tint)) = t.priority.as_deref().and_then(priority) {
            meta.append(&gtk::Label::builder().label(mark).css_classes([tint, "tint"]).build());
        }
        if let Some(day) = t.day() {
            let mark = if t.due.is_some() { "📅" } else { "⏳" };
            meta.append(
                &gtk::Label::builder().label(format!("{mark} {day}")).css_classes(["daftar-day", day_tint(day, t.is_open())]).build(),
            );
        }
        card.append(&meta);
        let wrapper = gtk::Box::builder().css_classes([tint]).build();
        card.set_hexpand(true);
        wrapper.append(&card);

        // A click opens the note at the task; a drag carries the task's id.
        let click = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
        {
            let open = self.open();
            let (path, line) = (task.path.clone(), t.line);
            click.connect_released(move |gesture, presses, _, _| {
                if presses == 1 && gesture.widget().is_some() {
                    open(&path, line);
                }
            });
        }
        card.add_controller(click);
        let drag = gtk::DragSource::builder().actions(gdk::DragAction::MOVE).build();
        {
            let id = task.id();
            drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&id.to_value())));
        }
        {
            // Weakly: the card holds the drag, which would hold the card.
            let card = card.downgrade();
            drag.connect_drag_begin(move |source, _| {
                if let Some(card) = card.upgrade() {
                    source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&card)).current_image()), 20, 12);
                }
            });
        }
        card.add_controller(drag);

        // A right click: open, edit, or move without dragging; the menu is
        // made when it opens, as a board of thousands of cards would hold
        // thousands of menus.
        let right = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
        {
            let actions = CardActions {
                open: self.open(),
                edit: self.edit(),
                moved: self.moved(),
                id: self.handlers.id.clone(),
                block: self.handlers.block.clone(),
            };
            let (task, targets, weak) = (task.clone(), targets.to_vec(), card.downgrade());
            right.connect_pressed(move |gesture, _, x, y| {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                let Some(card) = weak.upgrade() else { return };
                let popover = card_menu(&card, &task, &targets, &actions);
                popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
                popover.popup();
            });
        }
        card.add_controller(right);
        wrapper
    }

    fn open(&self) -> AtLine {
        self.handlers.open.clone()
    }

    fn toggle(&self) -> Toggle {
        self.handlers.toggle.clone()
    }

    fn edit(&self) -> AtLine {
        self.handlers.edit.clone()
    }

    fn moved(&self) -> Move {
        self.handlers.moved.clone()
    }
}

/// The box of a column's cards, which a screen reader names by the column's
/// [title] when the focus comes into it.
pub fn card_group(title: &str, count: usize) -> gtk::Box {
    let cards = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).accessible_role(gtk::AccessibleRole::Group).build();
    cards.update_property(&[gtk::accessible::Property::Label(&format!("{title}, {count}"))]);
    cards
}

/// What a screen reader says of a focused card: the task, its [status], its
/// day, what holds it, and its note.
fn spoken(task: &VaultTask, status: &str, blocked: Option<&str>) -> String {
    let t = &task.task;
    let mut said = vec![plain(&t.text), status.to_string()];
    if let Some(day) = t.day() {
        said.push(format!("{} {day}", if t.due.is_some() { "due" } else { "scheduled" }));
    }
    said.extend(blocked.map(|by| format!("blocked by {by}")));
    said.extend(t.waiting.as_deref().map(|who| format!("waiting for {}", plain(who))));
    said.push(Vault::title(&task.path));
    said.join(", ")
}

/// What a card's menu does.
struct CardActions {
    open: AtLine,
    edit: AtLine,
    moved: Move,
    id: AtLine,
    block: AtLine,
}

/// A card's right-click menu: open, edit, its ID, what blocks it, move to a
/// column, postpone. It is let go when it closes.
fn card_menu(card: &gtk::Box, task: &VaultTask, targets: &[(String, BoardDrop)], actions: &CardActions) -> gtk::Popover {
    let menu = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    let popover = gtk::Popover::builder().child(&menu).has_arrow(false).build();
    popover.set_parent(card);
    popover.connect_closed(|popover| {
        // After the item's own click: unparenting at once would drop it.
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    let item = |label: &str, run: Box<dyn Fn()>| {
        let button = gtk::Button::builder().child(&gtk::Label::builder().label(label).xalign(0.0).build()).css_classes(["flat"]).build();
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            popover.popdown();
            run();
        });
        menu.append(&button);
    };
    let at_line = |run: &AtLine| {
        let (run, path, line) = (run.clone(), task.path.clone(), task.task.line);
        Box::new(move || run(&path, line)) as Box<dyn Fn()>
    };
    item("Open Note", at_line(&actions.open));
    item("Edit Task…", at_line(&actions.edit));
    item(if task.task.id.is_some() { "Copy ID" } else { "Add ID" }, at_line(&actions.id));
    item("Blocked by…", at_line(&actions.block));
    let moved = &actions.moved;
    for (title, drop) in targets {
        let (moved, task, drop) = (moved.clone(), task.clone(), drop.clone());
        item(&format!("Move to {title}"), Box::new(move || moved(&task, &drop)));
    }
    // The Tasks plugin's Postpone, for an open task with a date.
    if daftar_core::TaskLine::can_postpone(&task.task) {
        for amount in daftar_core::Postpone::ALL {
            let (moved, task) = (moved.clone(), task.clone());
            item(&format!("Postpone by {}", amount.title()), Box::new(move || moved(&task, &BoardDrop::Postpone(amount))));
        }
    }
    popover
}

/// The tasks the filters let through: one note, and words anywhere in the
/// text, the heading or the path.
pub fn shown(tasks: Vec<VaultTask>, file: Option<&str>, query: &str) -> Vec<VaultTask> {
    let needle = slugs::fold(query.trim());
    tasks
        .into_iter()
        .filter(|t| file.is_none_or(|f| t.path == f))
        .filter(|t| {
            needle.is_empty()
                || slugs::fold(&format!(
                    "{} {} {} {} {}",
                    t.task.text,
                    t.task.reason.as_deref().unwrap_or(""),
                    t.task.waiting.as_deref().unwrap_or(""),
                    t.task.section,
                    t.path
                ))
                .contains(&needle)
        })
        .collect()
}

/// A focused card scrolls into view: the viewport a scroller wraps around a
/// box does not follow the focus unless told to.
fn follow_focus(scroller: &gtk::ScrolledWindow) {
    if let Some(viewport) = scroller.child().and_downcast::<gtk::Viewport>() {
        viewport.set_scroll_to_focus(true);
    }
}

/// A column's color, as the Mac gives it.
pub fn tint(column: &Column) -> String {
    let name = match column.id.as_str() {
        "todo" | "today" => "accent",
        "doing" | "week" => "blue",
        "waiting" => "yellow",
        "done" => "green",
        "overdue" => "red",
        "tomorrow" => "yellow",
        "later" => "purple",
        "cancelled" | "none" => "muted",
        // A note's column: a color of its own, the same at every draw.
        path => {
            const CYCLE: [&str; 6] = ["aqua", "purple", "pink", "blue", "green", "accent"];
            CYCLE[path.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % CYCLE.len()]
        }
    };
    format!("t-{name}")
}

/// Red when late, accent today, blue after; muted when closed.
fn day_tint(text: &str, open: bool) -> &'static str {
    let Some(day) = Day::parse(text).filter(|_| open) else { return "t-muted" };
    let today = Day::today();
    match day.cmp(&today) {
        std::cmp::Ordering::Less => "t-red",
        std::cmp::Ordering::Equal => "t-accent",
        std::cmp::Ordering::Greater => "t-blue",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daftar_core::TaskLine;

    fn task(path: &str, raw: &str, line: usize) -> VaultTask {
        VaultTask { path: path.into(), task: TaskLine::parse(raw, line, "Kit").unwrap() }
    }

    #[test]
    fn keys_go_from_card_to_card() {
        // Three columns of 2, 0 and 3 cards.
        let lengths = [2, 0, 3];
        assert_eq!(step(&lengths, (0, 0), (0, 1)), Some((0, 1)));
        assert_eq!(step(&lengths, (0, 1), (0, 1)), None);
        assert_eq!(step(&lengths, (0, 0), (0, -1)), None);
        // Over the empty column, at the same row.
        assert_eq!(step(&lengths, (0, 1), (1, 0)), Some((2, 1)));
        assert_eq!(step(&lengths, (2, 2), (-1, 0)), Some((0, 1)));
        assert_eq!(step(&lengths, (2, 0), (1, 0)), None);
        assert_eq!(card_key(gdk::Key::j, false), Some(CardKey::Go(0, 1)));
        assert_eq!(card_key(gdk::Key::Right, true), Some(CardKey::Move(1)));
        assert_eq!(card_key(gdk::Key::H, true), Some(CardKey::Move(-1)));
        assert_eq!(card_key(gdk::Key::G, true), Some(CardKey::Last));
        assert_eq!(card_key(gdk::Key::space, false), Some(CardKey::Toggle));
        assert_eq!(card_key(gdk::Key::x, false), None);
    }

    #[test]
    fn filters_and_colors() {
        let tasks = vec![task("Tasks/Work.md", "- [ ] Ship the plan", 0), task("Tasks/Home.md", "- [ ] Book flights", 0)];
        assert_eq!(shown(tasks.clone(), Some("Tasks/Home.md"), "").len(), 1);
        assert_eq!(shown(tasks.clone(), None, "SHIP").len(), 1);
        assert_eq!(shown(tasks.clone(), None, "kit").len(), 2);
        assert_eq!(shown(tasks, None, "nothing").len(), 0);
        let column = |id: &str| Column { id: id.into(), title: id.into(), tasks: vec![], drop: None };
        assert_eq!(tint(&column("overdue")), "t-red");
        assert_eq!(tint(&column("Tasks/Work.md")), tint(&column("Tasks/Work.md")));
        assert!(crate::style::TINTS.contains(&tint(&column("Tasks/Home.md")).trim_start_matches("t-")));
    }

    #[test]
    fn a_card_is_read_as_its_task_its_state_and_its_note() {
        let plain = task("Tasks/Home.md", "- [ ] Book flights", 0);
        assert_eq!(spoken(&plain, "Todo", None), "Book flights, Todo, Home");
        let due = task("Tasks/Work.md", "- [/] Ship the plan 📅 2026-01-02", 0);
        assert_eq!(spoken(&due, "In Progress", Some("Sign it")), "Ship the plan, In Progress, due 2026-01-02, blocked by Sign it, Work");
    }

    /// A card with the focus says what it is, not only that it is a panel.
    #[test]
    #[ignore = "needs a display"]
    fn a_card_has_a_role_and_a_name() {
        crate::vault_checks::tests::on_a_loop_of_its_own(|_| {
            adw::init().unwrap();
            let none: AtLine = Rc::new(|_, _| {});
            let board = Board::new(Handlers {
                open: none.clone(),
                toggle: Rc::new(|_, _, _| {}),
                edit: none.clone(),
                moved: Rc::new(|_, _| {}),
                id: none.clone(),
                block: none,
            });
            board.grid.borrow_mut().push(Vec::new());
            let wrapper = board.card(&task("Tasks/Work.md", "- [ ] Ship the plan", 0), "t-blue", &[], (0, 0));
            let card = wrapper.first_child().unwrap();
            assert!(card.is_focusable());
            assert!(gtk::test_accessible_has_role(&card, gtk::AccessibleRole::Group));
            assert!(gtk::test_accessible_has_property(&card, gtk::AccessibleProperty::Label));
        });
    }

    /// The one header (redesign.md 12, view test 54): one title "Board"
    /// in the page, the summary under it, the view switch at the right of a
    /// wide page and under the summary on a narrow one. Needs a display:
    /// `xvfb-run -a cargo test -p daftar -- --ignored the_board_header`.
    #[test]
    #[ignore = "needs a display"]
    fn the_board_header_has_one_title() {
        use crate::vault_checks::tests::{on_a_loop_of_its_own, wait};
        on_a_loop_of_its_own(|context| {
            gtk::init().unwrap();
            adw::init().unwrap();
            let none: AtLine = Rc::new(|_, _| {});
            let board = Board::new(Handlers {
                open: none.clone(),
                toggle: Rc::new(|_, _, _| {}),
                edit: none.clone(),
                moved: Rc::new(|_, _| {}),
                id: none.clone(),
                block: none,
            });
            let titled = crate::page_header::descendants(board.widget.upcast_ref())
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Label>().ok())
                .filter(|label| label.label() == "Board")
                .count();
            assert_eq!(titled, 1);
            board.header.set_summary("3 open");
            let window = gtk::Window::builder().default_width(1200).default_height(600).child(&board.widget).build();
            window.present();
            let place = |width: i32| {
                window.set_default_size(width, 600);
                window.set_size_request(width, -1);
                let summary = board.header.summary().clone();
                let controls = board.header.controls().clone();
                assert!(wait(context, || controls.width() > 0 && board.widget.width() <= width + 1 && board.widget.width() >= width - 1));
                let summary = summary.compute_bounds(&board.widget).unwrap();
                let controls = controls.compute_bounds(&board.widget).unwrap();
                (summary, controls)
            };
            let (summary, controls) = place(1200);
            // By its end: where it starts goes by how wide the font is.
            assert!(controls.x() > 100.0 && controls.x() + controls.width() > 1150.0, "at the right: {controls:?}");
            assert!(controls.y() < summary.y() + summary.height(), "beside the title: {controls:?} {summary:?}");
            // As narrow as a phone's page, or as the controls' font lets it be.
            let (narrowest, ..) = board.widget.measure(gtk::Orientation::Horizontal, -1);
            let (summary, controls) = place(narrowest.max(560));
            assert!(controls.y() >= summary.y() + summary.height(), "under the summary: {controls:?} {summary:?}");
            assert!(controls.x() < 100.0, "at the start: {controls:?}");
            window.close();
        });
    }
}
