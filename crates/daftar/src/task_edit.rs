//! The Tasks plugin's "edit task", as a dialog: the text, the status, the
//! reason, the priority, the dates and the repeat rule, each in its color. The line is
//! read from the file when the dialog opens and again before it is written,
//! and the save is refused when it changed meanwhile. The Mac's
//! `TaskEditSheet`. With `present_new` it makes a task instead (New Task,
//! Ctrl+Shift+N): the same form, with the note and the section it goes in,
//! today as its created date, and ⏳ `tasks.default_scheduled` days on.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use daftar_core::text::slugs;
use daftar_core::{
    BoardDrop, Day, Failure, Postpone, Recurrence, TaskAt, TaskFields, TaskLine, TaskStatus, TaskStatuses, TaskType, Vault, VaultTask,
};

use crate::store::VaultStore;

/// A status's color, by its type.
pub fn status_tint(kind: TaskType) -> &'static str {
    match kind {
        TaskType::Todo => "t-accent",
        TaskType::InProgress => "t-purple",
        TaskType::OnHold => "t-yellow",
        TaskType::Done => "t-green",
        TaskType::Cancelled => "t-red",
        TaskType::NonTask => "t-muted",
    }
}

/// The name of a status that is not one of the four every vault has, as
/// `In Review`, in its color; `None` for those four.
pub fn status_badge(symbol: char) -> Option<gtk::Label> {
    let status = TaskStatuses::current().status(symbol);
    (!status.is_default()).then(|| gtk::Label::builder().label(&status.name).css_classes(["daftar-day", status_tint(status.kind)]).build())
}

/// The reason a task is in its status, muted, after a speech balloon.
pub fn reason_label(reason: &str, rtl: bool) -> gtk::Box {
    let row = gtk::Box::builder()
        .spacing(5)
        .css_classes(["daftar-muted", "caption"])
        .halign(if rtl { gtk::Align::End } else { gtk::Align::Start })
        .build();
    row.append(&gtk::Label::new(Some("💬")));
    row.append(
        &gtk::Label::builder()
            .label(crate::today::plain(reason))
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .xalign(if rtl { 1.0 } else { 0.0 })
            .build(),
    );
    row.set_tooltip_text(Some(reason));
    row
}

/// Whether setting [to] on a task now [from] cancels it, which asks why first.
pub fn cancels(from: char, to: char) -> bool {
    let statuses = TaskStatuses::current();
    statuses.kind(to) == TaskType::Cancelled && statuses.kind(from) != TaskType::Cancelled
}

/// "Cancel Task": why, in one line that may be left empty. [done] gets the
/// reason when the task is cancelled; Escape or "Don't Cancel" leaves it as
/// it is.
pub fn ask_reason(parent: &impl IsA<gtk::Widget>, text: &str, current: Option<&str>, done: impl Fn(String) + 'static) {
    let dialog = adw::AlertDialog::builder()
        .heading("Cancel Task")
        .body(format!("Why is “{}” cancelled? The reason is kept on the task, and it may be left empty.", crate::today::plain(text)))
        .close_response("back")
        .default_response("cancel")
        .build();
    dialog.add_responses(&[("back", "Don't Cancel"), ("cancel", "Cancel Task")]);
    dialog.set_response_appearance("cancel", adw::ResponseAppearance::Destructive);
    let entry = gtk::Entry::builder().placeholder_text("Reason").text(current.unwrap_or("")).activates_default(true).build();
    dialog.set_extra_child(Some(&entry));
    {
        let entry = entry.clone();
        dialog.connect_response(None, move |_, response| {
            if response == "cancel" {
                done(entry.text().to_string());
            }
        });
    }
    dialog.present(Some(parent));
    // The dialog focuses its buttons as it opens: the reason is what is typed.
    gtk::glib::idle_add_local_once(move || {
        entry.grab_focus();
    });
}

/// Whether [status] puts a task on hold, which asks who it waits for first.
pub fn holds(status: char) -> bool {
    TaskStatuses::current().kind(status) == TaskType::OnHold
}

/// "Waiting for" (`docs/specs/work-items.md`, 4.3): who owes the next step,
/// in one line that may be left empty. [done] gets it when it is set, and
/// None on Escape or "Back", which changes nothing.
pub fn ask_waiting(parent: &impl IsA<gtk::Widget>, text: &str, current: Option<&str>, done: impl Fn(Option<String>) + 'static) {
    let dialog = adw::AlertDialog::builder()
        .heading("Waiting for")
        .body(format!(
            "Who does “{}” wait for? It is kept on the task with its status, and it may be left empty.",
            crate::today::plain(text)
        ))
        .close_response("back")
        .default_response("set")
        .build();
    dialog.add_responses(&[("back", "Back"), ("set", "Set")]);
    dialog.set_response_appearance("set", adw::ResponseAppearance::Suggested);
    let entry =
        gtk::Entry::builder().placeholder_text("A person, a team or a company").text(current.unwrap_or("")).activates_default(true).build();
    dialog.set_extra_child(Some(&entry));
    {
        let entry = entry.clone();
        dialog.connect_response(None, move |_, response| {
            done((response == "set").then(|| entry.text().to_string()));
        });
    }
    dialog.present(Some(parent));
    // The dialog focuses its buttons as it opens: who is what is typed.
    gtk::glib::idle_add_local_once(move || {
        entry.grab_focus();
    });
}

/// "Blocked by…": a search over the vault's open tasks by their words and
/// their note's name; [done] gets the task picked. [except] is the task
/// that waits, which cannot block itself.
pub fn pick_task(parent: &impl IsA<gtk::Widget>, store: &VaultStore, except: &TaskAt, done: impl Fn(TaskAt) + 'static) {
    let work = store.work();
    let open: Rc<Vec<(TaskAt, String, String)>> = Rc::new(
        (0..work.tasks().len())
            .filter(|&i| work.is_open(i))
            .map(|i| &work.tasks()[i])
            .filter(|t| !(t.path == except.path && t.task.line == except.line))
            .map(|t| {
                let at = TaskAt { path: t.path.clone(), line: t.task.line, text: t.task.text.clone() };
                let words = slugs::fold(&format!("{} {}", t.task.text, Vault::title(&t.path)));
                (at, crate::today::plain(&t.task.text), words)
            })
            .collect(),
    );
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(18)
        .margin_bottom(18)
        .margin_start(18)
        .margin_end(18)
        .build();
    let search = gtk::SearchEntry::builder().placeholder_text("The task that must be closed first").build();
    content.append(&search);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).css_classes(["boxed-list"]).build();
    content.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(320)
            .vexpand(true)
            .child(&list)
            .build(),
    );
    let dialog = adw::Dialog::builder().title("Blocked by").content_width(560).content_height(480).child(&content).build();
    let shown: Rc<RefCell<Vec<TaskAt>>> = Rc::new(RefCell::new(Vec::new()));
    let fill = {
        let (list, shown) = (list.clone(), shown.clone());
        move |query: &str| {
            list.remove_all();
            let needle = slugs::fold(query.trim());
            let found: Vec<&(TaskAt, String, String)> = open.iter().filter(|(_, _, words)| words.contains(&needle)).take(PICKED).collect();
            *shown.borrow_mut() = found.iter().map(|(at, _, _)| at.clone()).collect();
            for (at, text, _) in found {
                let row = gtk::Box::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .spacing(2)
                    .margin_top(6)
                    .margin_bottom(6)
                    .margin_start(10)
                    .margin_end(10)
                    .build();
                row.append(&gtk::Label::builder().label(text).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build());
                row.append(
                    &gtk::Label::builder().label(Vault::title(&at.path)).xalign(0.0).css_classes(["caption", "daftar-note"]).build(),
                );
                list.append(&row);
            }
            if let Some(first) = list.row_at_index(0) {
                list.select_row(Some(&first));
            }
        }
    };
    fill("");
    let done = Rc::new(done);
    let pick = {
        let dialog = dialog.clone();
        move |at: usize| {
            let Some(task) = shown.borrow().get(at).cloned() else { return };
            dialog.close();
            done(task);
        }
    };
    {
        let pick = pick.clone();
        list.connect_row_activated(move |_, row| pick(usize::try_from(row.index()).unwrap_or(usize::MAX)));
    }
    {
        search.connect_activate(move |_| {
            if let Some(row) = list.selected_row() {
                pick(usize::try_from(row.index()).unwrap_or(usize::MAX));
            }
        });
    }
    search.connect_search_changed(move |entry| fill(&entry.text()));
    dialog.present(Some(parent));
    search.grab_focus();
}

/// Tasks the Blocked by picker lists at most; typing narrows them.
const PICKED: usize = 200;

/// The Epic row: the field, and a menu of the vault's open epics that
/// writes a link to the one picked. [changed] gets every new value.
fn epic_field(store: &VaultStore, current: Option<&str>, changed: impl Fn(&str) + 'static) -> gtk::Box {
    let field = gtk::Box::builder().spacing(6).hexpand(true).build();
    let entry = gtk::Entry::builder().text(current.unwrap_or("")).placeholder_text("[[The epic's note]]").hexpand(true).build();
    entry.connect_changed(move |entry| changed(&entry.text()));
    field.append(&entry);
    let work = store.work();
    let epics: Vec<String> = work
        .epics()
        .values()
        .filter(|epic| !epic.closed)
        .map(|epic| {
            // The shortest link that names this note: its name, else its path.
            if store.index().resolve(&epic.name, "").as_deref() == Some(epic.path.as_str()) {
                format!("[[{}]]", epic.name)
            } else {
                format!("[[{}|{}]]", epic.path.trim_end_matches(".md"), epic.name)
            }
        })
        .collect();
    if epics.is_empty() {
        return field;
    }
    let menu = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    let choices = gtk::Popover::builder()
        .child(&gtk::ScrolledWindow::builder().propagate_natural_height(true).max_content_height(360).child(&menu).build())
        .build();
    for link in epics {
        let item = gtk::Button::builder()
            .child(&gtk::Label::builder().label(crate::today::plain(&link)).xalign(0.0).build())
            .css_classes(["flat"])
            .build();
        let (entry, choices) = (entry.clone(), choices.clone());
        item.connect_clicked(move |_| {
            entry.set_text(&link);
            choices.popdown();
        });
        menu.append(&item);
    }
    field.append(
        &gtk::MenuButton::builder().icon_name("view-list-symbolic").popover(&choices).tooltip_text("The vault's open epics").build(),
    );
    field
}

/// The form's ID and Blocked by rows (`docs/specs/work-items.md`, 4.2).
/// They write at once, each line read again first, and then the form takes
/// the line as it is on disk, so its own save keeps what they wrote.
struct WorkRows {
    store: Rc<VaultStore>,
    /// The task, as it is on disk.
    at: TaskAt,
    fields: Rc<RefCell<TaskFields>>,
    on_disk: Rc<RefCell<TaskFields>>,
    refresh: Rc<dyn Fn()>,
    saved: Rc<dyn Fn(&str)>,
    error: gtk::Label,
    id_box: gtk::Box,
    blocked_box: gtk::Box,
}

impl WorkRows {
    fn new(rows: WorkRows) -> Rc<WorkRows> {
        let rows = Rc::new(rows);
        rows.draw();
        rows
    }

    fn draw(self: &Rc<Self>) {
        for holder in [&self.id_box, &self.blocked_box] {
            while let Some(child) = holder.first_child() {
                holder.remove(&child);
            }
        }
        let now = self.on_disk.borrow().clone();
        if let Some(id) = now.id() {
            self.id_box
                .append(&gtk::Label::builder().label(id).selectable(true).valign(gtk::Align::Center).css_classes(["monospace"]).build());
            let copy = gtk::Button::builder().label("Copy").valign(gtk::Align::Center).build();
            let id = id.to_string();
            copy.connect_clicked(move |button| button.clipboard().set_text(&id));
            self.id_box.append(&copy);
        } else {
            self.id_box.append(&gtk::Label::builder().label("None").valign(gtk::Align::Center).css_classes(["daftar-muted"]).build());
            let add = gtk::Button::builder().label("Add ID").valign(gtk::Align::Center).build();
            let this = self.clone();
            add.connect_clicked(move |_| {
                let written = this.store.add_task_id(&this.at).map(|_| ());
                this.wrote(written);
            });
            self.id_box.append(&add);
        }
        let work = self.store.work();
        for id in now.depends_on() {
            let line = gtk::Box::builder().spacing(8).build();
            line.append(&gtk::Label::builder().label(&id).css_classes(["monospace", "daftar-muted"]).build());
            let blocker = work.with_id(&id).first().map(|&i| (work.tasks()[i].task.text.clone(), work.is_open(i)));
            let words = match &blocker {
                Some((text, _)) => crate::today::plain(text),
                None => "No task has this ID".to_string(),
            };
            let label = gtk::Label::builder().label(&words).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
            if !blocker.as_ref().is_some_and(|(_, open)| *open) {
                label.add_css_class("daftar-muted");
            }
            line.append(&label);
            let remove = gtk::Button::builder()
                .icon_name("list-remove-symbolic")
                .css_classes(["flat", "circular"])
                .tooltip_text("Not blocked by it")
                .build();
            let this = self.clone();
            remove.connect_clicked(move |_| {
                let written = this.store.unlink_tasks(&this.at, &id);
                this.wrote(written);
            });
            line.append(&remove);
            self.blocked_box.append(&line);
        }
        let add = gtk::Button::builder().label("Add…").halign(gtk::Align::Start).valign(gtk::Align::Center).build();
        let this = self.clone();
        add.connect_clicked(move |button| {
            let picked = this.clone();
            pick_task(button, &this.store, &this.at, move |blocker| {
                let written = picked.store.link_tasks(&picked.at, &blocker).map(|_| ());
                picked.wrote(written);
            });
        });
        self.blocked_box.append(&add);
    }

    /// After a write: the line read again, its signifiers taken into the
    /// form, the page under the form drawn again; or why nothing changed.
    fn wrote(self: &Rc<Self>, written: Result<(), Failure>) {
        if let Err(failure) = written {
            self.error.set_label(&format!("Nothing was written: {failure}."));
            self.error.set_visible(true);
            return;
        }
        if let Ok(now) = read(&self.store, &self.at.path, self.at.line) {
            self.fields.borrow_mut().other.clone_from(&now.other);
            *self.on_disk.borrow_mut() = now;
        }
        (self.refresh)();
        (self.saved)(&self.at.path);
        self.draw();
    }
}

const PRIORITIES: [(Option<&str>, &str, &str); 6] = [
    (None, "None", "t-muted"),
    (Some("⏬"), "Lowest", "t-blue"),
    (Some("🔽"), "Low", "t-blue"),
    (Some("🔼"), "Medium", "t-accent"),
    (Some("⏫"), "High", "t-red"),
    (Some("🔺"), "Highest", "t-red"),
];

const RULES: [&str; 7] =
    ["every day", "every week", "every 2 weeks", "every month", "every jalali month", "every year", "every week when done"];

/// The task on [line] of the note at [path], as it is in the file now; an
/// error to show when the line is gone or no longer a task.
pub fn read(store: &VaultStore, path: &str, line: usize) -> Result<TaskFields, &'static str> {
    let text = store.text(path).ok_or("The note could not be read.")?;
    let raw = text.split('\n').nth(line).ok_or("That line is no longer in the note. It changed; open it again.")?;
    TaskLine::fields(raw.strip_suffix('\r').unwrap_or(raw)).ok_or("That line is no longer a task. The note changed; open it again.")
}

/// `today`, `in 3 days`, `2 days ago`, from today.
pub fn relative(day: Day, today: Day) -> String {
    match today.days_to(day) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        n if n > 1 => format!("in {n} days"),
        n => format!("{} days ago", -n),
    }
}

/// What the dialog is for: a task on a line, or a new one.
enum Mode {
    Edit { path: String, line: usize },
    New { path: String, heading: Option<usize> },
}

/// Opens the dialog over [parent]; [saved] runs after a write went through.
pub fn present(parent: &impl IsA<gtk::Widget>, store: Rc<VaultStore>, path: &str, line: usize, saved: impl Fn() + 'static) {
    open(parent, store, Mode::Edit { path: path.to_string(), line }, Rc::new(|| {}), Rc::new(move |_: &str| saved()));
}

/// New Task over [parent], for the note at [path] ("" for none chosen yet)
/// at the end of the section of the heading on [heading]. [save_first]
/// runs before the write, so the editors' text is on disk; [saved] gets
/// the note written.
pub fn present_new(
    parent: &impl IsA<gtk::Widget>,
    store: Rc<VaultStore>,
    path: &str,
    heading: Option<usize>,
    save_first: impl Fn() + 'static,
    saved: impl Fn(&str) + 'static,
) {
    open(parent, store, Mode::New { path: path.to_string(), heading }, Rc::new(save_first), Rc::new(saved));
}

/// The notes a new task can go in: those with tasks first, then the rest,
/// each by path. Not the week notes, which the phone writes whole, nor the
/// hidden notes.
fn note_choices(store: &VaultStore) -> Vec<String> {
    let index = store.index();
    let mut notes: Vec<(bool, String)> = index
        .notes
        .values()
        .filter(|n| VaultStore::takes_tasks(&n.path) && !store.is_hidden(&n.path))
        .map(|n| (n.parsed.tasks.is_empty(), n.path.clone()))
        .collect();
    notes.sort();
    notes.into_iter().map(|(_, path)| path).collect()
}

/// A note's headings for the Section list: their lines, and how they are shown.
fn section_choices(store: &VaultStore, path: &str) -> (Vec<Option<usize>>, Vec<String>) {
    let headings = daftar_core::Sections::headings(&store.text(path).unwrap_or_default());
    let mut lines = vec![None];
    let mut names = vec!["End of the Note".to_string()];
    for heading in headings {
        lines.push(Some(heading.line));
        names.push(format!("{}{}", "    ".repeat(heading.level.saturating_sub(1)), heading.text));
    }
    (lines, names)
}

#[expect(clippy::too_many_lines, reason = "one form, built top to bottom as it is shown")]
fn open(parent: &impl IsA<gtk::Widget>, store: Rc<VaultStore>, mode: Mode, save_first: Rc<dyn Fn()>, saved: Rc<dyn Fn(&str)>) {
    let new = matches!(mode, Mode::New { .. });
    let (path, line) = match &mode {
        Mode::Edit { path, line } => (path.clone(), *line),
        Mode::New { path, .. } => (path.clone(), 0),
    };
    let path = path.as_str();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();
    let head = gtk::Box::builder().spacing(14).build();
    head.append(&gtk::Image::builder().icon_name("checkbox-checked-symbolic").pixel_size(22).css_classes(["daftar-board-icon"]).build());
    let titles = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(3).valign(gtk::Align::Center).build();
    let title = if new { "New Task" } else { "Edit Task" };
    titles.append(&gtk::Label::builder().label(title).xalign(0.0).css_classes(["title-2"]).build());
    let subtitle = gtk::Label::builder()
        .label(if new { String::new() } else { format!("{}, line {}", Vault::title(path), line + 1) })
        .xalign(0.0)
        .css_classes(["dimmed"])
        .build();
    titles.append(&subtitle);
    head.append(&titles);
    content.append(&head);

    // A form taller than the window scrolls.
    let scroller =
        gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).child(&content).build();
    let dialog = adw::Dialog::builder().title(title).content_width(680).child(&scroller).build();
    let error = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["t-red", "tint"]).visible(false).build();
    // A new task: ➕ today, and ⏳ `tasks.default_scheduled` days on (docs/specs/more-vault-settings.md).
    let read_now = if new {
        Ok(TaskFields::new_task(Day::today(), daftar_core::Settings::read(&store.root).file()))
    } else {
        read(&store, path, line)
    };
    let before = match read_now {
        Ok(fields) => fields,
        Err(message) => {
            error.set_label(message);
            error.set_visible(true);
            content.append(&error);
            let close = gtk::Button::builder().label("Close").halign(gtk::Align::End).build();
            let dialog_ = dialog.clone();
            close.connect_clicked(move |_| {
                dialog_.close();
            });
            content.append(&close);
            dialog.present(Some(parent));
            return;
        }
    };
    let fields = Rc::new(RefCell::new(before.clone()));
    // The line as it is on disk now: the form's own writes (an ID, a
    // dependency) change it while the form is open.
    let on_disk = Rc::new(RefCell::new(before.clone()));
    let postponable =
        !new && !TaskLine::is_closed(before.status) && (before.due.is_some() || before.scheduled.is_some() || before.start.is_some());
    let save = gtk::Button::builder().label(if new { "Add Task" } else { "Save" }).css_classes(["suggested-action", "pill"]).build();
    // A new task's note, and the line of its section's heading.
    let notes = if new { note_choices(&store) } else { Vec::new() };
    let target = Rc::new(RefCell::new(match &mode {
        Mode::New { path, heading } => (Some(path.clone()).filter(|p| notes.contains(p)), *heading),
        Mode::Edit { .. } => (None, None),
    }));
    let refresh: Rc<dyn Fn()> = {
        let (fields, on_disk, save, target, subtitle) = (fields.clone(), on_disk.clone(), save.clone(), target.clone(), subtitle);
        Rc::new(move || {
            let now = fields.borrow();
            let filled = !now.text.trim().is_empty();
            if new {
                let note = target.borrow().0.clone();
                subtitle.set_label(
                    &note.as_deref().map_or_else(|| "Pick the note it goes in".to_string(), |p| format!("In {}", Vault::title(p))),
                );
                save.set_sensitive(filled && note.is_some());
            } else {
                save.set_sensitive(filled && *now != *on_disk.borrow());
            }
        })
    };

    // The words.
    let text = gtk::Entry::builder().text(&before.text).placeholder_text("What to do").css_classes(["title-4"]).build();
    {
        let (fields, refresh) = (fields.clone(), refresh.clone());
        text.connect_changed(move |entry| {
            fields.borrow_mut().text = entry.text().to_string();
            refresh();
        });
    }
    content.append(&text);

    // Where a new task goes: a note, searched by its path, and a section of it.
    if new {
        let note = gtk::DropDown::from_strings(&notes.iter().map(String::as_str).collect::<Vec<_>>());
        note.set_enable_search(true);
        note.set_search_match_mode(gtk::StringFilterMatchMode::Substring);
        note.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), None::<gtk::Expression>, "string")));
        note.set_hexpand(true);
        let section = gtk::DropDown::from_strings(&["End of the Note"]);
        let section_lines = Rc::new(RefCell::new(vec![None]));
        let fill = {
            let (store, section, section_lines, target) = (store.clone(), section.clone(), section_lines.clone(), target.clone());
            move |path: &str, wanted: Option<usize>| {
                let (lines, names) = section_choices(&store, path);
                section.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
                let at = lines.iter().position(|l| *l == wanted).unwrap_or(0);
                section.set_selected(u32::try_from(at).unwrap_or(0));
                target.borrow_mut().1 = lines[at];
                *section_lines.borrow_mut() = lines;
            }
        };
        let (start, heading) = target.borrow().clone();
        if let Some(start) = start.as_deref()
            && let Some(at) = notes.iter().position(|p| p == start)
        {
            note.set_selected(u32::try_from(at).unwrap_or(0));
            fill(start, heading);
        } else {
            note.set_selected(gtk::INVALID_LIST_POSITION);
        }
        {
            let (target, refresh) = (target.clone(), refresh.clone());
            note.connect_selected_notify(move |note| {
                let chosen = usize::try_from(note.selected()).ok().and_then(|i| notes.get(i)).cloned();
                if let Some(path) = &chosen {
                    fill(path, None);
                }
                target.borrow_mut().0 = chosen;
                refresh();
            });
        }
        {
            let target = target.clone();
            section.connect_selected_notify(move |section| {
                let at = usize::try_from(section.selected()).unwrap_or(0);
                target.borrow_mut().1 = section_lines.borrow().get(at).copied().flatten();
            });
        }
        content.append(&row("Note", &note));
        content.append(&row("Section", &section));
    }

    // Status and priority, as rows of pills of which one is on: every
    // status the vault's Tasks plugin settings name, and the task's own.
    let reason = gtk::Entry::builder()
        .text(before.reason.as_deref().unwrap_or(""))
        .placeholder_text("Why it is cancelled, or what it waits for")
        .hexpand(true)
        .build();
    let waiting = gtk::Entry::builder()
        .text(before.waiting.as_deref().unwrap_or(""))
        .placeholder_text("Who owes the next step: a person, a team, a company")
        .hexpand(true)
        .build();
    let statuses = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .column_spacing(6)
        .row_spacing(6)
        .max_children_per_line(8)
        .hexpand(true)
        .build();
    let mut all: Vec<TaskStatus> = TaskStatuses::current().all.clone();
    if !all.iter().any(|s| s.symbol == before.status) && before.status != 'X' {
        all.push(TaskStatuses::current().status(before.status));
    }
    let mut group: Option<gtk::ToggleButton> = None;
    // Each status's pill, to go back to the one before when "Waiting for" is let go.
    let pills: Rc<RefCell<Vec<(char, gtk::ToggleButton)>>> = Rc::default();
    let going_back = Rc::new(std::cell::Cell::new(false));
    // Whether "Waiting for" was set for the status chosen now: then the
    // save gives that waiting with the new status, even when it is unchanged.
    let asked = Rc::new(std::cell::Cell::new(false));
    for status in all {
        let symbol = status.symbol;
        let pill = gtk::ToggleButton::builder()
            .label(&status.name)
            .tooltip_text(format!("[{symbol}]"))
            .css_classes(["daftar-pill", "daftar-chip", status_tint(status.kind)])
            .active(before.status == symbol || (before.status == 'X' && symbol == 'x'))
            .build();
        pill.set_group(group.as_ref());
        group.get_or_insert_with(|| pill.clone());
        pills.borrow_mut().push((symbol, pill.clone()));
        let (fields, refresh, reason, waiting, from) = (fields.clone(), refresh.clone(), reason.clone(), waiting.clone(), before.status);
        let (pills, going_back, asked) = (pills.clone(), going_back.clone(), asked.clone());
        pill.connect_toggled(move |pill| {
            if !pill.is_active() || going_back.get() {
                if pill.is_active() {
                    fields.borrow_mut().status = symbol;
                    refresh();
                }
                return;
            }
            let asked_before = asked.replace(false);
            let was = std::mem::replace(&mut fields.borrow_mut().status, symbol);
            refresh();
            // Cancelling asks why: that is the next thing to type.
            if cancels(from, symbol) {
                reason.grab_focus();
            }
            // Holding asks for whom first (`docs/specs/work-items.md`, 4.3); Back
            // goes back to the status before, and changes nothing.
            if holds(symbol) {
                let text = fields.borrow().text.clone();
                let (waiting, pills, going_back, asked) = (waiting.clone(), pills.clone(), going_back.clone(), asked.clone());
                ask_waiting(pill, &text, Some(waiting.text().as_str()), move |who| {
                    if let Some(who) = who {
                        waiting.set_text(&who);
                        asked.set(true);
                        return;
                    }
                    let back = pills.borrow().iter().find(|(s, _)| *s == was).map(|(_, pill)| pill.clone());
                    if let Some(back) = back {
                        going_back.set(true);
                        back.set_active(true);
                        going_back.set(false);
                    }
                    asked.set(asked_before);
                });
            }
        });
        statuses.insert(&pill, -1);
    }
    content.append(&row("Status", &statuses));
    {
        let (fields, refresh) = (fields.clone(), refresh.clone());
        reason.connect_changed(move |entry| {
            let text = entry.text().trim().to_string();
            fields.borrow_mut().reason = Some(text).filter(|t| !t.is_empty());
            refresh();
        });
    }
    content.append(&row("Reason", &reason));
    {
        let (fields, refresh) = (fields.clone(), refresh.clone());
        waiting.connect_changed(move |entry| {
            let text = entry.text().trim().to_string();
            fields.borrow_mut().waiting = Some(text).filter(|t| !t.is_empty());
            refresh();
        });
    }
    content.append(&row("Waiting for", &waiting));
    content.append(&row(
        "Epic",
        &epic_field(&store, before.epic.as_deref(), {
            let (fields, refresh) = (fields.clone(), refresh.clone());
            move |text: &str| {
                fields.borrow_mut().epic = Some(text.trim().to_string()).filter(|t| !t.is_empty());
                refresh();
            }
        }),
    ));
    if !new {
        let at = TaskAt { path: path.to_string(), line, text: before.text.clone() };
        let rows = WorkRows::new(WorkRows {
            store: store.clone(),
            at,
            fields: fields.clone(),
            on_disk: on_disk.clone(),
            refresh: refresh.clone(),
            saved: saved.clone(),
            error: error.clone(),
            id_box: gtk::Box::builder().spacing(8).build(),
            blocked_box: gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).build(),
        });
        content.append(&row("ID", &rows.id_box));
        content.append(&row("Blocked by", &rows.blocked_box));
    }

    let priorities = gtk::Box::builder().spacing(6).build();
    let mut group: Option<gtk::ToggleButton> = None;
    for (emoji, name, tint) in PRIORITIES {
        let pill = gtk::ToggleButton::builder()
            .label(name)
            .css_classes(["daftar-pill", "daftar-chip", tint])
            .active(before.priority.as_deref() == emoji)
            .build();
        pill.set_group(group.as_ref());
        group.get_or_insert_with(|| pill.clone());
        let (fields, refresh) = (fields.clone(), refresh.clone());
        pill.connect_toggled(move |pill| {
            if pill.is_active() {
                fields.borrow_mut().priority = emoji.map(String::from);
                refresh();
            }
        });
        priorities.append(&pill);
    }
    content.append(&row("Priority", &priorities));

    // The dates: each on or off, then the day.
    let dates = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
    type Field = fn(&mut TaskFields) -> &mut Option<String>;
    let date_fields: [(&str, &str, Field); 4] = [
        ("📅 Due", "t-accent", |f| &mut f.due),
        ("⏳ Scheduled", "t-blue", |f| &mut f.scheduled),
        ("🛫 Start", "t-purple", |f| &mut f.start),
        ("➕ Created", "t-green", |f| &mut f.created),
    ];
    for (name, tint, field) in date_fields {
        let value = field(&mut before.clone()).clone();
        dates.append(&date_row(name, tint, value, {
            let (fields, refresh) = (fields.clone(), refresh.clone());
            move |value| {
                *field(&mut fields.borrow_mut()) = value;
                refresh();
            }
        }));
    }
    content.append(&row("Dates", &dates));

    // The repeat rule.
    let repeat = gtk::Box::builder().spacing(6).build();
    let rule = gtk::Entry::builder().text(before.recurring.as_deref().unwrap_or("")).placeholder_text("every week").hexpand(true).build();
    let warning = gtk::Image::builder()
        .icon_name("dialog-warning-symbolic")
        .css_classes(["t-yellow", "tint"])
        .tooltip_text("Daftar repeats only plain intervals, such as every 2 weeks or every jalali month; Obsidian reads the rest.")
        .build();
    let check = {
        let warning = warning.clone();
        move |text: &str| warning.set_visible(!text.trim().is_empty() && Recurrence::parse(text).is_none())
    };
    check(&rule.text());
    {
        let (fields, refresh) = (fields.clone(), refresh.clone());
        rule.connect_changed(move |entry| {
            let text = entry.text().to_string();
            check(&text);
            fields.borrow_mut().recurring = Some(text).filter(|t| !t.trim().is_empty());
            refresh();
        });
    }
    let menu = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    let presets = gtk::Popover::builder().child(&menu).build();
    for choice in RULES.iter().copied().chain(["Never"]) {
        let item = gtk::Button::builder().child(&gtk::Label::builder().label(choice).xalign(0.0).build()).css_classes(["flat"]).build();
        let (rule, presets) = (rule.clone(), presets.clone());
        item.connect_clicked(move |_| {
            rule.set_text(if choice == "Never" { "" } else { choice });
            presets.popdown();
        });
        menu.append(&item);
    }
    let pick = gtk::MenuButton::builder().icon_name("media-playlist-repeat-symbolic").popover(&presets).tooltip_text("Repeat").build();
    repeat.append(&rule);
    repeat.append(&warning);
    repeat.append(&pick);
    content.append(&row("Repeat", &repeat));

    content.append(&error);
    let buttons = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    let cancel = gtk::Button::builder().label("Cancel").css_classes(["pill"]).build();
    {
        let dialog = dialog.clone();
        cancel.connect_clicked(move |_| {
            dialog.close();
        });
    }
    let (store_for_postpone, saved_for_postpone) = (store.clone(), saved.clone());
    {
        let (dialog, path, error, saved) = (dialog.clone(), path.to_string(), error, saved.clone());
        save.connect_clicked(move |_| {
            let now = fields.borrow().clone();
            if new {
                let (Some(note), heading) = target.borrow().clone() else { return };
                save_first();
                // A heading that went from the note while the form was open: the end of the note.
                let headings = daftar_core::Sections::headings(&store.text(&note).unwrap_or_default());
                let heading = heading.filter(|line| headings.iter().any(|h| h.line == *line));
                if store.add_task(&note, heading, &now) == Ok(()) {
                    dialog.close();
                    saved(&note);
                } else {
                    error.set_label("The task could not be added to that note.");
                    error.set_visible(true);
                }
                return;
            }
            if store.edit_task(&path, line, &on_disk.borrow(), &now, asked.get()) == Ok(()) {
                dialog.close();
                saved(&path);
            } else {
                error.set_label("The note changed before the save. Nothing was written.");
                error.set_visible(true);
            }
        });
    }
    refresh();
    // "Postpone", the Tasks plugin's menu, for an open task with a date.
    let postpone = postponable.then(|| {
        let saved = saved_for_postpone.clone();
        let path_ = path.to_string();
        postpone_button(&dialog, &store_for_postpone, path, line, Rc::new(move || saved(&path_)))
    });
    let bar = gtk::Box::builder().spacing(8).build();
    if let Some(postpone) = &postpone {
        bar.append(postpone);
    }
    // Clear Time (`docs/specs/day-planning.md`, 3.7), for a task with a time.
    if !new && daftar_core::timeline::TaskTime::parse(&before.text).is_some() {
        let clear = gtk::Button::builder().label("Clear Time").css_classes(["pill"]).build();
        let (dialog, window, target) = (dialog.clone(), parent.as_ref().clone(), crate::task_rows::today_target(path, line));
        clear.connect_clicked(move |_| {
            dialog.close();
            let _ = window.activate_action("win.clear-time", Some(&target.to_variant()));
        });
        bar.append(&clear);
    }
    buttons.set_hexpand(true);
    buttons.append(&cancel);
    buttons.append(&save);
    bar.append(&buttons);
    content.append(&bar);
    dialog.set_default_widget(Some(&save));
    text.set_activates_default(true);
    dialog.present(Some(parent));
    text.grab_focus();
}

/// "Postpone": by a day to a month, as the Tasks plugin's menu moves the
/// task's due date, else its scheduled, else its start date. The line is
/// read again and the move refused when it changed.
fn postpone_button(dialog: &adw::Dialog, store: &Rc<VaultStore>, path: &str, line: usize, saved: Rc<dyn Fn()>) -> gtk::MenuButton {
    let choices = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    let popover = gtk::Popover::builder().child(&choices).build();
    for amount in Postpone::ALL {
        let button = gtk::Button::builder()
            .child(&gtk::Label::builder().label(format!("By {}", amount.title())).xalign(0.0).build())
            .css_classes(["flat"])
            .build();
        let (dialog, store, path, saved, popover) = (dialog.clone(), store.clone(), path.to_string(), saved.clone(), popover.clone());
        button.connect_clicked(move |_| {
            popover.popdown();
            let task = store
                .text(&path)
                .and_then(|text| text.split('\n').nth(line).and_then(|raw| TaskLine::parse(raw.trim_end_matches('\r'), line, "")));
            let moved =
                task.is_some_and(|task| store.move_task(&VaultTask { path: path.clone(), task }, &BoardDrop::Postpone(amount)).is_ok());
            dialog.close();
            if moved {
                saved();
            }
        });
        choices.append(&button);
    }
    gtk::MenuButton::builder().label("Postpone").popover(&popover).css_classes(["pill"]).build()
}

/// A title on the left, the controls on the right.
fn row(title: &str, controls: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::builder().spacing(12).build();
    row.append(
        &gtk::Label::builder()
            .label(title)
            .width_chars(8)
            .xalign(1.0)
            .valign(gtk::Align::Start)
            .margin_top(6)
            .css_classes(["dimmed", "heading"])
            .build(),
    );
    row.append(controls);
    row
}

/// A date that is there or not: a switch, the day typed or picked on a
/// calendar, and how far it is from today. [changed] gets every new value.
fn date_row(name: &str, tint: &str, value: Option<String>, changed: impl Fn(Option<String>) + 'static) -> gtk::Box {
    let today = Day::today();
    // A day typed in the Solar Hijri calendar (`1405-08-05`) is its Gregorian day.
    let parse = |text: &str| Day::parse(text).or_else(|| daftar_core::jalali::Jalali::parse(text));
    let row = gtk::Box::builder().spacing(8).css_classes([tint]).build();
    let switch = gtk::Switch::builder().active(value.is_some()).valign(gtk::Align::Center).build();
    row.append(&switch);
    row.append(&gtk::Label::builder().label(name).width_chars(12).xalign(0.0).build());
    let entry = gtk::Entry::builder()
        .text(value.as_deref().unwrap_or(""))
        .placeholder_text("YYYY-MM-DD")
        .tooltip_text("A day, as 2026-10-27 or in the Persian calendar as 1405-08-05")
        .width_chars(11)
        .sensitive(value.is_some())
        .build();
    let popover = gtk::Popover::new();
    let picker = {
        let (entry, popover) = (entry.clone(), popover.clone());
        crate::day_picker::DayPicker::new(move |day| {
            entry.set_text(&day.to_string());
            popover.popdown();
        })
    };
    popover.set_child(Some(&picker.widget));
    {
        let entry = entry.clone();
        popover.connect_show(move |_| picker.select(parse(&entry.text())));
    }
    let pick = gtk::MenuButton::builder().icon_name("x-office-calendar-symbolic").popover(&popover).sensitive(value.is_some()).build();
    let how_far = gtk::Label::builder().css_classes(["daftar-day", tint]).build();
    row.append(&entry);
    row.append(&pick);
    row.append(&how_far);
    let changed = Rc::new(changed);
    let show = {
        let (how_far, entry) = (how_far, entry.clone());
        move |on: bool| {
            let day = on.then(|| parse(&entry.text())).flatten();
            how_far.set_label(&day.map_or_default(|d| match crate::settings::persian_date(d) {
                Some(persian) => format!("{} · {persian}", relative(d, today)),
                None => relative(d, today),
            }));
            how_far.set_visible(day.is_some());
            entry.remove_css_class("error");
            if on && day.is_none() {
                entry.add_css_class("error");
            }
        }
    };
    show(value.is_some());
    {
        let (switch, changed, show) = (switch.clone(), changed.clone(), show.clone());
        entry.connect_changed(move |entry| {
            let text = entry.text().to_string();
            show(switch.is_active());
            // A day half typed is not written; the last whole one stays.
            if Day::parse(&text).is_some() {
                changed(Some(text));
            } else if let Some(day) = daftar_core::jalali::Jalali::parse(&text) {
                changed(Some(day.to_string()));
            }
        });
    }
    {
        let (entry, pick, changed) = (entry, pick, changed);
        switch.connect_active_notify(move |switch| {
            let on = switch.is_active();
            entry.set_sensitive(on);
            pick.set_sensitive(on);
            if on {
                if parse(&entry.text()).is_none() {
                    entry.set_text(&today.to_string());
                }
                changed(Some(entry.text().to_string()));
            } else {
                changed(None);
            }
            show(on);
        });
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [root] and every widget under it.
    fn widgets(root: &gtk::Widget) -> Vec<gtk::Widget> {
        let mut all = vec![root.clone()];
        let mut child = root.first_child();
        while let Some(widget) = child {
            all.extend(widgets(&widget));
            child = widget.next_sibling();
        }
        all
    }

    #[track_caller]
    fn find<T: IsA<gtk::Widget>>(root: &impl IsA<gtk::Widget>, found: impl Fn(&T) -> bool) -> T {
        widgets(root.upcast_ref()).into_iter().filter_map(|w| w.downcast::<T>().ok()).find(found).expect("the widget is there")
    }

    /// Choosing an `ON_HOLD` status in the form asks "Waiting for" first
    /// (`docs/specs/work-items.md`, 4.3): Back goes back to the status
    /// before, Set fills the form's Waiting for. Needs a display:
    /// `xvfb-run -a cargo test -p daftar -- --ignored choosing_on_hold`, alone,
    /// as GTK keeps to the thread that started it.
    #[test]
    #[ignore = "needs a display"]
    fn choosing_on_hold_in_the_form_asks_who() {
        use crate::vault_checks::tests::{on_a_loop_of_its_own, wait};
        on_a_loop_of_its_own(|context| {
            gtk::init().unwrap();
            adw::init().unwrap();
            let vault = tempfile::tempdir().unwrap();
            let own = "[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n";
            std::fs::write(vault.path().join(".daftar.toml"), own).unwrap();
            std::fs::create_dir_all(vault.path().join("Tasks")).unwrap();
            std::fs::write(vault.path().join("Tasks/T.md"), "- [ ] Ship [waiting:: Arian]\n").unwrap();
            let index = Vault::index(vault.path(), None);
            let store = Rc::new(VaultStore::new(vault.path().to_path_buf(), index, std::sync::Arc::new(daftar_core::SearchIndex::new())));
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let window = adw::Window::builder().default_width(900).default_height(700).content(&page).build();
            window.present();
            present(&page, store, "Tasks/T.md", 0, || {});
            assert!(wait(context, || window.visible_dialog().is_some()), "the form is open");
            let form = window.visible_dialog().unwrap();
            let pill = |name: &str| find::<gtk::ToggleButton>(&form, |b| b.label().is_some_and(|l| l == name));
            let entry = |placeholder: &str| find::<gtk::Entry>(&form, |e| e.placeholder_text().is_some_and(|p| p.starts_with(placeholder)));
            let asked = || window.visible_dialog().and_then(|d| d.downcast::<adw::AlertDialog>().ok());
            let button = |alert: &adw::AlertDialog, label: &str| find::<gtk::Button>(alert, |b| b.label().is_some_and(|l| l == label));

            // Back: nothing changes, and the status before is chosen again.
            pill("Waiting").set_active(true);
            assert!(wait(context, || asked().is_some()), "Waiting for is asked");
            let alert = asked().unwrap();
            assert_eq!(alert.heading().as_deref(), Some("Waiting for"));
            let who = alert.extra_child().and_then(|c| c.downcast::<gtk::Entry>().ok()).unwrap();
            assert_eq!(who.text(), "Arian", "prefilled with the current value");
            button(&alert, "Back").emit_clicked();
            assert!(wait(context, || asked().is_none()));
            assert!(pill("Todo").is_active() && !pill("Waiting").is_active());
            assert_eq!(entry("Who owes").text(), "Arian");

            // Set: the status is on hold, waiting for who was typed.
            pill("Waiting").set_active(true);
            assert!(wait(context, || asked().is_some()));
            let alert = asked().unwrap();
            alert.extra_child().and_then(|c| c.downcast::<gtk::Entry>().ok()).unwrap().set_text("Alireza");
            button(&alert, "Set").emit_clicked();
            assert!(wait(context, || asked().is_none()));
            assert!(pill("Waiting").is_active());
            assert_eq!(entry("Who owes").text(), "Alireza");

            // Set to the name the task had: the save keeps it with the new status,
            // where a status change alone would take the old one away.
            pill("Todo").set_active(true);
            entry("Who owes").set_text("Arian");
            pill("Waiting").set_active(true);
            assert!(wait(context, || asked().is_some()));
            let alert = asked().unwrap();
            button(&alert, "Set").emit_clicked();
            assert!(wait(context, || asked().is_none()));
            find::<gtk::Button>(&form, |b| b.label().is_some_and(|l| l == "Save")).emit_clicked();
            assert!(wait(context, || window.visible_dialog().is_none()), "the form saved and closed");
            let saved = std::fs::read_to_string(vault.path().join("Tasks/T.md")).unwrap();
            assert_eq!(saved, "- [w] Ship [waiting:: Arian]\n");
            TaskStatuses::set_current(TaskStatuses::default());
        });
    }

    #[test]
    fn days_read_from_today() {
        let today = Day::parse("2026-10-26").unwrap();
        let day = |s| Day::parse(s).unwrap();
        assert_eq!(relative(day("2026-10-26"), today), "today");
        assert_eq!(relative(day("2026-10-27"), today), "tomorrow");
        assert_eq!(relative(day("2026-10-25"), today), "yesterday");
        assert_eq!(relative(day("2026-10-30"), today), "in 4 days");
        assert_eq!(relative(day("2026-10-20"), today), "6 days ago");
    }
}
