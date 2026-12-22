//! A task as a row, as Today, Ready, Waiting and an epic's panel show it:
//! its box, its text with the reason and what holds it (who it waits for,
//! the task that blocks it, its epic), its note, section and day, and its
//! Postpone menu. A box ticks it, its text opens its note at its line, a
//! right click edits it; on a focused row `x` ticks and `p` postpones a day,
//! and on a slipped row of Today `t` moves it to today.

use adw::prelude::*;

use daftar_core::text::direction;
use daftar_core::{Vault, VaultTask, WorkItems};

use crate::board::{AtLine, Toggle};
use crate::today::{plain, priority};

/// What a row does: open the note at the task, tick it, edit it.
#[derive(Clone)]
pub struct RowActions {
    pub open: AtLine,
    pub toggle: Toggle,
    pub edit: AtLine,
}

/// What a screen reader says of a box that does [verb] to the task with
/// [text]: `Complete: Buy milk`, cut when it is long.
pub fn box_label(verb: &str, text: &str) -> String {
    const LONGEST: usize = 80;
    let text = plain(text);
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{verb}: {}…", text[..end].trim_end()),
        None => format!("{verb}: {text}"),
    }
}

/// What holds a task, under its text (`docs/specs/work-items.md`, 4.1): who
/// it waits for, muted as a reason is; the open task that blocks it, in the
/// warning color, which opens that task's note at its line; and its epic
/// as a chip when [show_epic], in a view that mixes epics. `None` when
/// nothing holds it.
pub fn work_marks(work: &WorkItems, task: &VaultTask, show_epic: bool, open: &AtLine, rtl: bool) -> Option<gtk::Box> {
    let i = work.find(&task.path, task.task.line);
    let blocked = i.and_then(|i| Some((work.blocked_mark(i)?, work.blockers(i)[0])));
    let epic = i.and_then(|i| work.epic(i)).filter(|_| show_epic);
    if task.task.waiting.is_none() && blocked.is_none() && epic.is_none() {
        return None;
    }
    let marks =
        gtk::Box::builder().spacing(8).css_classes(["caption"]).halign(if rtl { gtk::Align::End } else { gtk::Align::Start }).build();
    if let Some(waiting) = &task.task.waiting {
        let who = gtk::Box::builder()
            .spacing(4)
            .valign(gtk::Align::Center)
            .css_classes(["daftar-muted"])
            .tooltip_text(format!("Waiting for {waiting}"))
            .build();
        who.append(&gtk::Image::from_icon_name("avatar-default-symbolic"));
        who.append(
            &gtk::Label::builder().label(WorkItems::waiting_name(&plain(waiting))).ellipsize(gtk::pango::EllipsizeMode::End).build(),
        );
        marks.append(&who);
    }
    if let Some((mark, blocker)) = blocked {
        let by = &work.tasks()[blocker];
        let button = gtk::Button::builder()
            .child(&gtk::Label::builder().label(&mark).ellipsize(gtk::pango::EllipsizeMode::End).build())
            .valign(gtk::Align::Center)
            .css_classes(["flat", "t-yellow", "tint", "daftar-blocked"])
            .tooltip_text(format!("Blocked by “{}”, in {}: open it", plain(&by.task.text), Vault::title(&by.path)))
            .build();
        let (open, path, line) = (open.clone(), by.path.clone(), by.task.line);
        button.connect_clicked(move |_| open(&path, line));
        marks.append(&button);
    }
    if let Some(epic) = epic {
        marks.append(
            &gtk::Label::builder()
                .label(&epic.name)
                .tooltip_text(&epic.path)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .valign(gtk::Align::Center)
                .css_classes(["daftar-day", "t-muted"])
                .build(),
        );
    }
    Some(marks)
}

/// A task's row: [tint] colors its box and its day; [show_epic] adds its
/// epic's chip.
pub fn row(actions: &RowActions, work: &WorkItems, task: &VaultTask, tint: &str, show_epic: bool) -> gtk::Box {
    row_with(actions, work, task, tint, show_epic, false)
}

/// A slipped task's row on Today: its menu and the key `t` also offer
/// Move to Today, which sets its `⏳` to today (`docs/specs/redesign.md`, 7.3).
pub fn slipped_row(actions: &RowActions, work: &WorkItems, task: &VaultTask, tint: &str) -> gtk::Box {
    row_with(actions, work, task, tint, true, true)
}

/// The target of `win.move-to-today`: the task's note, a tab and its line.
pub fn today_target(path: &str, line: usize) -> String {
    format!("{path}\t{line}")
}

fn row_with(actions: &RowActions, work: &WorkItems, task: &VaultTask, tint: &str, show_epic: bool, slipped: bool) -> gtk::Box {
    let t = &task.task;
    let row = gtk::Box::builder().spacing(8).css_classes(["daftar-task", tint]).build();
    let check = gtk::CheckButton::builder().valign(gtk::Align::Start).tooltip_text("Complete").build();
    check.update_property(&[gtk::accessible::Property::Label(&box_label("Complete", &t.text))]);
    // The phone's squares: open, and in progress half filled.
    check.set_inconsistent(daftar_core::TaskState::new(t.status) == daftar_core::TaskType::InProgress);
    {
        let (toggle, path, line, status) = (actions.toggle.clone(), task.path.clone(), t.line, t.status);
        check.connect_toggled(move |_| toggle(&path, line, status));
    }
    row.append(&check);

    let text = plain(&t.text);
    let rtl = direction::starts_rtl(&text);
    let lines = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
    lines.append(
        &gtk::Label::builder()
            .label(&text)
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .xalign(if rtl { 1.0 } else { 0.0 })
            .build(),
    );
    if let Some(reason) = &t.reason {
        lines.append(&crate::task_edit::reason_label(reason, rtl));
    }
    // A Persian task's note and dates stand under it, on the right.
    let meta =
        gtk::Box::builder().spacing(6).css_classes(["caption"]).halign(if rtl { gtk::Align::End } else { gtk::Align::Start }).build();
    if let Some(badge) = crate::task_edit::status_badge(t.status) {
        meta.append(&badge);
    }
    meta.append(&gtk::Label::builder().label(Vault::title(&task.path)).css_classes(["daftar-note"]).build());
    if !t.section.is_empty() {
        meta.append(
            &gtk::Label::builder()
                .label(format!("› {}", plain(&t.section)))
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .css_classes(["daftar-muted"])
                .build(),
        );
    }
    if let Some(day) = t.day() {
        let mark = if t.due.is_some() { "📅" } else { "⏳" };
        let label = gtk::Label::builder().label(format!("{mark} {day}")).css_classes(["daftar-day", tint]).build();
        // A Jalali task's day is its Jalali day (`docs/specs/jalali-dates-on-tasks.md`).
        if let Some(jalali) = daftar_core::Day::parse(day).filter(|_| t.repeats_by_jalali()).map(daftar_core::jalali::Jalali::date) {
            label.set_label(&format!("{mark} {jalali}"));
            label.set_tooltip_text(Some(day));
        }
        meta.append(&label);
    }
    if let Some((mark, tint)) = t.priority.as_deref().and_then(priority) {
        meta.append(&gtk::Label::builder().label(mark).css_classes([tint, "tint"]).build());
    }
    lines.append(&meta);
    let button = gtk::Button::builder().child(&lines).css_classes(["flat"]).hexpand(true).build();
    {
        let (open, path, line) = (actions.open.clone(), task.path.clone(), t.line);
        button.connect_clicked(move |_| open(&path, line));
    }
    // What holds it stands under the button: its blocker is a button of its own.
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
    column.append(&button);
    if let Some(marks) = work_marks(work, task, show_epic, &actions.open, rtl) {
        marks.set_margin_start(4);
        marks.set_margin_end(4);
        column.append(&marks);
    }
    row.append(&column);
    // The Tasks plugin's Postpone, one click away, as on the Mac; and Clear
    // Time on a task with a time (`docs/specs/day-planning.md`, 3.7).
    let postponable = daftar_core::TaskLine::can_postpone(t);
    let timed = daftar_core::timeline::TaskTime::parse(&t.text).is_some();
    if postponable || timed {
        let button = gtk::MenuButton::builder()
            .icon_name("alarm-symbolic")
            .valign(gtk::Align::Center)
            .css_classes(["flat", "circular"])
            .tooltip_text(if postponable { "Postpone" } else { "Clear Time" })
            .build();
        // The menu is made when it first opens.
        let (path, line) = (task.path.clone(), t.line);
        button.set_create_popup_func(move |button| {
            if button.menu_model().is_some() {
                return;
            }
            let amounts = gtk::gio::Menu::new();
            if timed {
                let item = gtk::gio::MenuItem::new(Some("Clear Time"), None);
                item.set_action_and_target_value(Some("win.clear-time"), Some(&today_target(&path, line).to_variant()));
                amounts.append_item(&item);
            }
            if !postponable {
                button.set_menu_model(Some(&amounts));
                return;
            }
            if slipped {
                let item = gtk::gio::MenuItem::new(Some("Move to Today"), None);
                item.set_action_and_target_value(Some("win.move-to-today"), Some(&today_target(&path, line).to_variant()));
                amounts.append_item(&item);
            }
            for amount in daftar_core::Postpone::ALL {
                let item = gtk::gio::MenuItem::new(Some(&format!("Postpone by {}", amount.title())), None);
                let target = format!("{path}\t{line}\t{}", amount.name());
                item.set_action_and_target_value(Some("win.postpone"), Some(&target.to_variant()));
                amounts.append_item(&item);
            }
            button.set_menu_model(Some(&amounts));
        });
        row.append(&button);
    }
    let menu = gtk::GestureClick::builder().button(gtk::gdk::BUTTON_SECONDARY).build();
    {
        let (edit, path, line) = (actions.edit.clone(), task.path.clone(), t.line);
        menu.connect_pressed(move |gesture, _, _, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            edit(&path, line);
        });
    }
    row.add_controller(menu);
    // From the keyboard, on a focused task: x ticks it, p postpones it a day.
    let keys = gtk::EventControllerKey::new();
    {
        let (toggle, path, line, status, postponable) =
            (actions.toggle.clone(), task.path.clone(), t.line, t.status, daftar_core::TaskLine::can_postpone(t));
        keys.connect_key_pressed(move |controller, key, _, state| {
            if !state.is_empty() && state != gtk::gdk::ModifierType::SHIFT_MASK {
                return gtk::glib::Propagation::Proceed;
            }
            match key {
                gtk::gdk::Key::x => toggle(&path, line, status),
                gtk::gdk::Key::p if postponable => {
                    let target = format!("{path}\t{line}\t{}", daftar_core::Postpone::Day.name());
                    if let Some(widget) = controller.widget() {
                        let _ = widget.activate_action("win.postpone", Some(&target.to_variant()));
                    }
                }
                gtk::gdk::Key::t | gtk::gdk::Key::T if slipped => {
                    if let Some(widget) = controller.widget() {
                        let _ = widget.activate_action("win.move-to-today", Some(&today_target(&path, line).to_variant()));
                    }
                }
                _ => return gtk::glib::Propagation::Proceed,
            }
            gtk::glib::Propagation::Stop
        });
    }
    row.add_controller(keys);
    row.set_tooltip_text(Some(if slipped {
        "x ticks it, p postpones it a day, t moves it to today"
    } else {
        "x ticks it, p postpones it a day"
    }));
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_names_its_task() {
        assert_eq!(box_label("Complete", "Buy milk"), "Complete: Buy milk");
        // Cut between letters, whatever their length in bytes.
        let long = box_label("Plan", &"ب".repeat(100));
        assert_eq!(long, format!("Plan: {}…", "ب".repeat(80)));
    }
}
