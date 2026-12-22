//! The Epics board (`docs/specs/work-items.md`, 5.4): the vault's epics,
//! notes with `type: epic`, as cards in a column for each of
//! `work.epic_statuses`, the closed ones folded into one Closed column at
//! the end, which a click or the header's Closed toggle unfolds. A card
//! shows its folder's logo, the epic's name, its context, its target day,
//! its progress, and how many of its tasks are blocked and waiting. A click
//! opens the epic's note; a card dropped on another column, or moved from
//! its menu, writes the note's `status` and nothing else.
//!
//! The keys on a focused card, as on the task board: Enter or o opens the
//! note, Shift with Left or Right (or H, L) moves the card to the status
//! before or after, and the Menu key or Shift+F10 opens its menu.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use daftar_core::{Day, EmptyAction, EmptyStates, EpicBoard, EpicCard, EpicColumn, PageFacts, Vault};

use crate::empty_state::{PageAction, empty_state};
use crate::page_header::PageHeader;
use crate::store::VaultStore;

/// Opens an epic's note.
pub type Open = Rc<dyn Fn(&str)>;
/// Moves the epic at a path from the status its card showed to another.
pub type Move = Rc<dyn Fn(&str, &str, &str)>;

pub struct Epics {
    pub widget: gtk::Box,
    header: PageHeader,
    columns: gtk::Box,
    /// The empty state, in place of the columns when no epic shows.
    empty: adw::Bin,
    stack: gtk::Stack,
    /// The closed statuses as a column each, not folded into one.
    unfold: gtk::ToggleButton,
    store: RefCell<Option<Rc<VaultStore>>>,
    open: Open,
    moved: Move,
    /// The epic whose card a key moved: it has the focus again once drawn.
    refocus: Rc<RefCell<Option<String>>>,
}

/// What a key does on a focused card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpicKey {
    Open,
    /// Move the card to the status this many over, in the board's order.
    Move(isize),
    Menu,
}

/// The key's meaning on a card, with no Control, Alt or Super held.
pub fn epic_key(key: gdk::Key, shift: bool) -> Option<EpicKey> {
    use gdk::Key;
    Some(match key {
        Key::Menu => EpicKey::Menu,
        Key::F10 if shift => EpicKey::Menu,
        Key::Return | Key::KP_Enter | Key::o => EpicKey::Open,
        other => match crate::board::card_key(other, shift)? {
            crate::board::CardKey::Move(step) => EpicKey::Move(step),
            _ => return None,
        },
    })
}

/// The status [step] over from [from] in [statuses], the board's order;
/// none past either end.
pub fn moved_to<'s>(statuses: &'s [String], from: &str, step: isize) -> Option<&'s String> {
    let at = statuses.iter().position(|status| status == from)?;
    statuses.get(at.checked_add_signed(step)?)
}

impl Epics {
    pub fn new(open: Open, moved: Move) -> Rc<Epics> {
        let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["daftar-page"]).build();
        let header = PageHeader::new("Epics", None);
        let unfold = gtk::ToggleButton::builder().label("Closed").tooltip_text("Each closed status in a column of its own").build();
        header.add(&unfold);
        header.widget.add_css_class("full-width");
        widget.append(&header.widget);

        let columns = gtk::Box::builder().spacing(14).margin_start(16).margin_end(16).margin_bottom(16).vexpand(true).build();
        let scroller = gtk::ScrolledWindow::builder()
            .vscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&columns)
            .css_classes(["daftar-page"])
            .build();
        let empty = adw::Bin::new();
        let stack = gtk::Stack::new();
        stack.add_named(&scroller, Some("columns"));
        stack.add_named(&empty, Some("empty"));
        widget.append(&stack);
        let epics = Rc::new(Epics {
            widget,
            header,
            columns,
            empty,
            stack,
            unfold,
            store: RefCell::new(None),
            open,
            moved,
            refocus: Rc::new(RefCell::new(None)),
        });
        let this = Rc::downgrade(&epics);
        epics.unfold.connect_toggled(move |_| {
            if let Some(this) = this.upgrade() {
                this.draw();
            }
        });
        epics
    }

    /// Draws the board again from [store]'s index.
    pub fn show(self: &Rc<Self>, store: Rc<VaultStore>) {
        *self.store.borrow_mut() = Some(store);
        self.draw();
    }

    fn draw(self: &Rc<Self>) {
        let Some(store) = self.store.borrow().clone() else { return };
        while let Some(child) = self.columns.first_child() {
            self.columns.remove(&child);
        }
        let board = store.focused_work().board();
        self.header.set_focus(store.focus_name().as_deref());
        let (open, closed) = (cards(&board.columns), cards(&board.closed));
        self.header.set_summary(&daftar_core::PageHeader::summary(&PageFacts::Epics { open, closed }));
        let state = if open + closed == 0 {
            let first = board.columns.first().map_or("active", |column| column.status.as_str());
            Some(EmptyStates::no_epics("", first).writable(!store.read_only()))
        } else if open == 0 && !self.unfold.is_active() {
            Some(EmptyStates::epics_closed(closed))
        } else {
            None
        };
        if let Some(state) = state {
            let unfold = self.unfold.downgrade();
            let page: PageAction = Rc::new(move |action| {
                if let (EmptyAction::ShowClosed, Some(unfold)) = (action, unfold.upgrade()) {
                    unfold.set_active(true);
                }
            });
            self.empty.set_child(Some(&empty_state(&state, false, Some(page))));
            self.stack.set_visible_child_name("empty");
            return;
        }
        self.stack.set_visible_child_name("columns");
        let statuses: Vec<String> = board.columns.iter().chain(&board.closed).map(|c| c.status.clone()).collect();
        for column in &board.columns {
            self.columns.append(&self.column(column, &statuses, &store, false));
        }
        if self.unfold.is_active() {
            for column in &board.closed {
                self.columns.append(&self.column(column, &statuses, &store, true));
            }
        } else if !board.closed.is_empty() {
            self.columns.append(&self.folded(&board));
        }
        self.refocus.borrow_mut().take();
    }

    fn column(self: &Rc<Self>, column: &EpicColumn, statuses: &[String], store: &VaultStore, closed: bool) -> gtk::Box {
        let tint = if closed { "t-muted" } else { tint(&column.status) };
        let outer = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .width_request(280)
            .css_classes(["daftar-column", tint])
            .build();
        outer.append(&head(&title(&column.status), column.cards.len(), tint));
        let cards = crate::board::card_group(&title(&column.status), column.cards.len());
        for card in &column.cards {
            cards.append(&self.card(card, statuses, store, tint));
        }
        outer.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&cards).build());
        self.drop_on(&outer, &column.status);
        outer
    }

    /// The closed statuses folded into one column: its total, then a row
    /// for each status with its count, each a place to drop a card; a click
    /// unfolds them.
    fn folded(self: &Rc<Self>, board: &EpicBoard) -> gtk::Box {
        let outer = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .width_request(220)
            .css_classes(["daftar-column", "t-muted"])
            .build();
        let button = gtk::Button::builder()
            .child(&head("Closed", cards(&board.closed), "t-muted"))
            .css_classes(["flat"])
            .tooltip_text("Show each closed status")
            .build();
        let unfold = self.unfold.clone();
        button.connect_clicked(move |_| unfold.set_active(true));
        outer.append(&button);
        for column in &board.closed {
            let row = gtk::Box::builder().spacing(8).css_classes(["daftar-column", "t-muted"]).build();
            row.append(&gtk::Label::builder().label(title(&column.status)).xalign(0.0).hexpand(true).build());
            row.append(
                &gtk::Label::builder().label(column.cards.len().to_string()).css_classes(["daftar-count", "t-muted", "numeric"]).build(),
            );
            self.drop_on(&row, &column.status);
            outer.append(&row);
        }
        outer
    }

    /// A card dropped on [target] moves to [status]: the card carries
    /// `status`, a tab and the epic's path.
    fn drop_on(self: &Rc<Self>, target: &gtk::Box, status: &str) {
        let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        let (moved, status) = (self.moved.clone(), status.to_string());
        drop.connect_drop(move |_, value, _, _| {
            let Ok(carried) = value.get::<String>() else { return false };
            let Some((from, path)) = carried.split_once('\t') else { return false };
            if from != status {
                moved(path, from, &status);
            }
            true
        });
        let lit = target.downgrade();
        drop.connect_enter(move |_, _, _| {
            if let Some(lit) = lit.upgrade() {
                lit.add_css_class("drop-target");
            }
            gdk::DragAction::MOVE
        });
        let lit = target.downgrade();
        drop.connect_leave(move |_| {
            if let Some(lit) = lit.upgrade() {
                lit.remove_css_class("drop-target");
            }
        });
        target.add_controller(drop);
    }

    fn card(self: &Rc<Self>, card: &EpicCard, statuses: &[String], store: &VaultStore, tint: &str) -> gtk::Box {
        let (epic, progress) = (&card.epic, &card.progress);
        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .css_classes(["board-card"])
            .focusable(true)
            .accessible_role(gtk::AccessibleRole::Group)
            .tooltip_text(&epic.path)
            .build();
        body.update_property(&[gtk::accessible::Property::Label(&spoken(card))]);
        if epic.closed {
            body.add_css_class("is-closed");
        }
        let top = gtk::Box::builder().spacing(8).build();
        if let Some(logo) = logo(store, &epic.path) {
            top.append(
                &gtk::Image::builder().paintable(&logo).pixel_size(20).valign(gtk::Align::Start).css_classes(["folder-logo"]).build(),
            );
        }
        let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
        names.append(
            &gtk::Label::builder()
                .label(&epic.name)
                .xalign(0.0)
                .wrap(true)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .css_classes(["board-text", "heading"])
                .build(),
        );
        if !epic.context().is_empty() {
            names.append(&gtk::Label::builder().label(epic.context()).xalign(0.0).css_classes(["caption", "daftar-note"]).build());
        }
        top.append(&names);
        if let Some(id) = &epic.id {
            top.append(
                &gtk::Label::builder().label(id).valign(gtk::Align::Start).css_classes(["caption", "daftar-muted", "monospace"]).build(),
            );
        }
        body.append(&top);
        let bar = gtk::Box::builder().spacing(8).build();
        let level = gtk::ProgressBar::builder().fraction(progress.ratio().unwrap_or(0.0)).hexpand(true).valign(gtk::Align::Center).build();
        level.set_visible(progress.ratio().is_some());
        bar.append(&level);
        bar.append(
            &gtk::Label::builder()
                .label(format!("{}/{}", progress.done, progress.total()))
                .css_classes(["caption", "numeric", "daftar-muted"])
                .build(),
        );
        body.append(&bar);
        let meta = gtk::Box::builder().spacing(6).css_classes(["caption"]).build();
        if let Some(target) = epic.target {
            let late = !epic.closed && target < Day::today();
            meta.append(
                &gtk::Label::builder().label(format!("🎯 {target}")).css_classes(["daftar-day", if late { "t-red" } else { tint }]).build(),
            );
        }
        if progress.blocked > 0 {
            meta.append(
                &gtk::Label::builder().label(format!("🔒 {} blocked", progress.blocked)).css_classes(["daftar-day", "t-yellow"]).build(),
            );
        }
        if progress.waiting > 0 {
            meta.append(
                &gtk::Label::builder().label(format!("{} waiting", progress.waiting)).css_classes(["daftar-day", "t-muted"]).build(),
            );
        }
        if meta.first_child().is_some() {
            body.append(&meta);
        }
        let wrapper = gtk::Box::builder().css_classes([tint]).build();
        body.set_hexpand(true);
        wrapper.append(&body);

        // A click, or Return on a focused card, opens the epic's note.
        let click = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
        {
            let (open, path) = (self.open.clone(), epic.path.clone());
            click.connect_released(move |_, presses, _, _| {
                if presses == 1 {
                    open(&path);
                }
            });
        }
        body.add_controller(click);
        // Its keys: open, move to the status before or after, or the menu.
        let keys = gtk::EventControllerKey::new();
        {
            let (open, moved, refocus) = (self.open.clone(), self.moved.clone(), self.refocus.clone());
            let (path, from, statuses, weak) = (epic.path.clone(), epic.status.clone(), statuses.to_vec(), body.downgrade());
            keys.connect_key_pressed(move |_, key, _, state| {
                let held = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK;
                if state.intersects(held) {
                    return glib::Propagation::Proceed;
                }
                match epic_key(key, state.contains(gdk::ModifierType::SHIFT_MASK)) {
                    Some(EpicKey::Open) => open(&path),
                    Some(EpicKey::Move(step)) => {
                        let Some(to) = moved_to(&statuses, &from, step) else { return glib::Propagation::Stop };
                        *refocus.borrow_mut() = Some(path.clone());
                        moved(&path, &from, to);
                    }
                    Some(EpicKey::Menu) => {
                        let Some(card) = weak.upgrade() else { return glib::Propagation::Stop };
                        let popover = menu(&card, &path, &from, &statuses, open.clone(), moved.clone());
                        popover.set_pointing_to(Some(&gdk::Rectangle::new(card.width() / 2, card.height() / 2, 1, 1)));
                        popover.popup();
                    }
                    None => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            });
        }
        body.add_controller(keys);
        if self.refocus.borrow().as_deref() == Some(epic.path.as_str()) {
            let card = body.downgrade();
            glib::idle_add_local_once(move || {
                if let Some(card) = card.upgrade() {
                    card.grab_focus();
                }
            });
        }
        let drag = gtk::DragSource::builder().actions(gdk::DragAction::MOVE).build();
        {
            let carried = format!("{}\t{}", epic.status, epic.path);
            drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&carried.to_value())));
        }
        {
            let card = body.downgrade();
            drag.connect_drag_begin(move |source, _| {
                if let Some(card) = card.upgrade() {
                    source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&card)).current_image()), 20, 12);
                }
            });
        }
        body.add_controller(drag);

        // A right click: open, or move without dragging.
        let right = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
        {
            let (open, moved) = (self.open.clone(), self.moved.clone());
            let (path, from, statuses, weak) = (epic.path.clone(), epic.status.clone(), statuses.to_vec(), body.downgrade());
            right.connect_pressed(move |gesture, _, x, y| {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                let Some(card) = weak.upgrade() else { return };
                let popover = menu(&card, &path, &from, &statuses, open.clone(), moved.clone());
                popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
                popover.popup();
            });
        }
        body.add_controller(right);
        wrapper
    }
}

/// A card's menu: open the note, or move it to another status's column.
fn menu(card: &gtk::Box, path: &str, from: &str, statuses: &[String], open: Open, moved: Move) -> gtk::Popover {
    let items = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    let popover = gtk::Popover::builder().child(&items).has_arrow(false).build();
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
        items.append(&button);
    };
    let note = path.to_string();
    item("Open Note", Box::new(move || open(&note)));
    for status in statuses.iter().filter(|status| *status != from) {
        let (moved, path, from, status) = (moved.clone(), path.to_string(), from.to_string(), status.clone());
        item(&format!("Move to {}", title(&status)), Box::new(move || moved(&path, &from, &status)));
    }
    popover
}

/// A column's head: a dot, the title, the count.
fn head(title: &str, count: usize, tint: &str) -> gtk::Box {
    let head = gtk::Box::builder().spacing(8).css_classes(["column-head"]).build();
    head.append(&gtk::Box::builder().valign(gtk::Align::Center).css_classes(["column-dot"]).build());
    head.append(
        &gtk::Label::builder()
            .label(title)
            .hexpand(true)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["heading"])
            .build(),
    );
    head.append(&gtk::Label::builder().label(count.to_string()).css_classes(["daftar-count", tint, "numeric"]).build());
    head
}

fn cards(columns: &[EpicColumn]) -> usize {
    columns.iter().map(|column| column.cards.len()).sum()
}

/// What a screen reader says of a focused card: the epic, its status, how
/// far it is, its target day, and its blocked and waiting tasks.
fn spoken(card: &EpicCard) -> String {
    let (epic, progress) = (&card.epic, &card.progress);
    let mut said = vec![epic.name.clone(), title(&epic.status), format!("{} of {} tasks done", progress.done, progress.total())];
    said.extend(epic.target.map(|day| format!("target {day}")));
    if progress.blocked > 0 {
        said.push(format!("{} blocked", progress.blocked));
    }
    if progress.waiting > 0 {
        said.push(format!("{} waiting", progress.waiting));
    }
    said.join(", ")
}

/// A status as a column's title: `active` is Active.
pub fn title(status: &str) -> String {
    let mut chars = status.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A column's color: the spec's statuses by their meaning, any other the
/// same at every draw.
pub fn tint(status: &str) -> &'static str {
    match status {
        "backlog" => "t-muted",
        "planned" => "t-blue",
        "active" => "t-accent",
        "done" => "t-green",
        "dropped" => "t-red",
        other => {
            const CYCLE: [&str; 5] = ["t-aqua", "t-purple", "t-pink", "t-yellow", "t-blue"];
            CYCLE[other.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % CYCLE.len()]
        }
    }
}

/// The logo of the epic's folder, or of the nearest folder above it that
/// has one, as the file tree draws it.
fn logo(store: &VaultStore, path: &str) -> Option<gdk::Texture> {
    let index = store.index();
    let mut folder = path.rsplit_once('/').map(|(folder, _)| folder);
    while let Some(at) = folder {
        if let Some(file) = Vault::logo(at, &index.files) {
            return crate::sidebar::logo(&store.root.join(file));
        }
        folder = at.rsplit_once('/').map(|(up, _)| up);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_is_a_title_and_a_color() {
        assert_eq!(title("active"), "Active");
        assert_eq!(title(""), "");
        assert_eq!(tint("done"), "t-green");
        assert_eq!(tint("shipping"), tint("shipping"));
        assert!(crate::style::TINTS.contains(&tint("shipping").trim_start_matches("t-")));
    }

    #[test]
    fn a_card_is_read_as_its_epic_and_how_far_it_is() {
        let epic = daftar_core::Epic {
            path: "Work/Launch.md".into(),
            name: "Launch".into(),
            status: "active".into(),
            target: Day::parse("2026-01-02"),
            id: None,
            closed: false,
        };
        let card = EpicCard { epic, progress: daftar_core::Progress { done: 3, open: 2, blocked: 1, ..Default::default() } };
        assert_eq!(spoken(&card), "Launch, Active, 3 of 5 tasks done, target 2026-01-02, 1 blocked");
    }

    #[test]
    fn a_card_moves_and_opens_its_menu_from_the_keyboard() {
        use gdk::Key;
        assert_eq!(epic_key(Key::Right, true), Some(EpicKey::Move(1)));
        assert_eq!(epic_key(Key::H, true), Some(EpicKey::Move(-1)));
        assert_eq!(epic_key(Key::Right, false), None);
        assert_eq!(epic_key(Key::Return, false), Some(EpicKey::Open));
        assert_eq!(epic_key(Key::Menu, false), Some(EpicKey::Menu));
        assert_eq!(epic_key(Key::F10, true), Some(EpicKey::Menu));
        assert_eq!(epic_key(Key::F10, false), None);
        let statuses: Vec<String> = ["backlog", "active", "done"].map(String::from).to_vec();
        assert_eq!(moved_to(&statuses, "active", 1).map(String::as_str), Some("done"));
        assert_eq!(moved_to(&statuses, "active", -1).map(String::as_str), Some("backlog"));
        assert_eq!(moved_to(&statuses, "done", 1), None);
        assert_eq!(moved_to(&statuses, "backlog", -1), None);
    }
}
