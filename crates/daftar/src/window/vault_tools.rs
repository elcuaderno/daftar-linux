//! The window's commands from the Mac's 0.4.0: the periodic notes (Ctrl+L,
//! and Alt+Page Up and Down through them), sorting a note's tasks,
//! renaming a tag, Find and Replace in the Vault (Ctrl+Alt+F), Postpone,
//! and the notes updated since they were read.

use adw::prelude::*;
use gtk::{gio, glib};

use daftar_core::properties::PropertyEdit;
use daftar_core::{BoardDrop, Day, Postpone, Vault};

use crate::store::VaultStore;

use super::Window;
use crate::vault_dialogs;

impl Window {
    /// The folder of the day's scratchpad notes, `scratchpad.folder`.
    pub(super) fn scratchpad_folder(&self) -> String {
        self.settings.borrow().file.string("scratchpad.folder").unwrap_or_else(|| "Scratchpad".into())
    }

    pub(super) fn add_vault_tools(&self) {
        let scratchpad = gio::SimpleAction::new("scratchpad", None);
        let this = self.clone();
        scratchpad.connect_activate(move |_, _| this.open_scratchpad());
        self.window.add_action(&scratchpad);
        let periodic = gio::SimpleAction::new("periodic", None);
        let this = self.clone();
        periodic.connect_activate(move |_, _| this.open_periodic());
        self.window.add_action(&periodic);
        for (name, step) in [("periodic-previous", -1), ("periodic-next", 1)] {
            let action = gio::SimpleAction::new(name, None);
            let this = self.clone();
            action.connect_activate(move |_, _| this.periodic_neighbour(step));
            self.window.add_action(&action);
        }
        let new_task = gio::SimpleAction::new("new-task", None);
        let this = self.clone();
        new_task.connect_activate(move |_, _| this.new_task());
        self.window.add_action(&new_task);
        let plan_day = gio::SimpleAction::new("plan-day", None);
        let this = self.clone();
        plan_day.connect_activate(move |_, _| this.plan_day());
        self.window.add_action(&plan_day);
        let sort = gio::SimpleAction::new("sort-tasks", None);
        let this = self.clone();
        sort.connect_activate(move |_, _| this.sort_tasks());
        self.window.add_action(&sort);
        // The heading's place in the outline, or "" for the cursor's section.
        let sort = gio::SimpleAction::new("sort-headings", Some(glib::VariantTy::STRING));
        let this = self.clone();
        sort.connect_activate(move |_, target| {
            let index = target.and_then(glib::Variant::get::<String>).and_then(|i| i.parse().ok());
            this.sort_headings(index);
        });
        self.window.add_action(&sort);
        // A change the inspector's properties form made: an encoded `PropertyEdit`.
        let set_property = gio::SimpleAction::new("set-property", Some(glib::VariantTy::STRING));
        let this = self.clone();
        set_property.connect_activate(move |_, target| {
            if let Some(edit) = target.and_then(glib::Variant::get::<String>).and_then(|t| PropertyEdit::decode(&t)) {
                this.set_property(&edit);
            }
        });
        self.window.add_action(&set_property);
        // A heading dropped in the outline: "index:position" among its level.
        let move_section = gio::SimpleAction::new("move-section", Some(glib::VariantTy::STRING));
        let this = self.clone();
        move_section.connect_activate(move |_, target| {
            let target = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            if let Some((index, position)) = target.split_once(':').and_then(|(i, p)| Some((i.parse().ok()?, p.parse().ok()?))) {
                this.move_section(index, position);
            }
        });
        self.window.add_action(&move_section);
        let rename_tag = gio::SimpleAction::new("rename-tag", Some(glib::VariantTy::STRING));
        let this = self.clone();
        rename_tag.connect_activate(move |_, target| {
            let tag = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            this.rename_tag(&tag);
        });
        self.window.add_action(&rename_tag);
        let copy = gio::SimpleAction::new("copy-text", Some(glib::VariantTy::STRING));
        let this = self.clone();
        copy.connect_activate(move |_, target| {
            let text = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            this.window.clipboard().set_text(&text);
            this.toasts.add_toast(crate::toast(&format!("Copied {text}")));
        });
        self.window.add_action(&copy);
        let in_folder = gio::SimpleAction::new("replace-in-folder", Some(glib::VariantTy::STRING));
        let this = self.clone();
        in_folder
            .connect_activate(move |_, target| this.replace_in_vault(&target.and_then(glib::Variant::get::<String>).unwrap_or_default()));
        self.window.add_action(&in_folder);
        let replace = gio::SimpleAction::new("replace-in-vault", None);
        let this = self.clone();
        replace.connect_activate(move |_, _| this.replace_in_vault(""));
        self.window.add_action(&replace);
        // `path`, a tab, the line from 0, a tab and the amount's name.
        let postpone = gio::SimpleAction::new("postpone", Some(glib::VariantTy::STRING));
        let this = self.clone();
        postpone.connect_activate(move |_, target| {
            let Some(target) = target.and_then(glib::Variant::get::<String>) else { return };
            let mut parts = target.split('\t');
            if let (Some(path), Some(Ok(line)), Some(Some(amount))) =
                (parts.next(), parts.next().map(str::parse::<usize>), parts.next().map(Postpone::from_name))
            {
                this.postpone(path, line, amount);
            }
        });
        self.window.add_action(&postpone);
        // `path`, a tab and the line from 0: Clear Time on a task with a time.
        let clear_time = gio::SimpleAction::new("clear-time", Some(glib::VariantTy::STRING));
        let this = self.clone();
        clear_time.connect_activate(move |_, target| {
            let Some(target) = target.and_then(glib::Variant::get::<String>) else { return };
            if let Some((path, Some(line))) = target.split_once('\t').map(|(path, line)| (path, line.parse::<usize>().ok())) {
                this.clear_time(path, line);
            }
        });
        self.window.add_action(&clear_time);
        // `path`, a tab and the line from 0: a slipped task's Move to Today.
        let to_today = gio::SimpleAction::new("move-to-today", Some(glib::VariantTy::STRING));
        let this = self.clone();
        to_today.connect_activate(move |_, target| {
            let Some(target) = target.and_then(glib::Variant::get::<String>) else { return };
            if let Some((path, Some(line))) = target.split_once('\t').map(|(path, line)| (path, line.parse::<usize>().ok())) {
                this.move_to_today(path, line);
            }
        });
        self.window.add_action(&to_today);
        // A path, or "" for every note in the list.
        let mark_read = gio::SimpleAction::new("mark-read", Some(glib::VariantTy::STRING));
        let this = self.clone();
        mark_read.connect_activate(move |_, target| {
            let path = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            this.mark_read(&path);
        });
        self.window.add_action(&mark_read);
    }

    /// Ctrl+L: the periodic note of today's period, made from the Daily
    /// notes plugin's template when it is not there yet.
    fn open_periodic(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        match store.periodic_note(Day::today()) {
            Ok(path) => {
                self.sidebar.set_tree(&store.tree());
                self.open(&path, None);
            }
            Err(error) => self.toasts.add_toast(crate::toast(&format!("The note could not be made: {error}"))),
        }
    }

    /// Open Scratchpad: today's scratch note, made when it is not there
    /// yet, in the editor.
    fn open_scratchpad(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        let folder = self.scratchpad_folder();
        match store.scratchpad(Day::today(), &folder) {
            Ok(path) => {
                self.sidebar.set_tree(&store.tree());
                self.open(&path, None);
                if !self.tab().editing() {
                    self.toggle_edit();
                }
            }
            Err(error) => self.toasts.add_toast(crate::toast(&format!("The scratchpad could not be made: {error}"))),
        }
    }

    /// The periodic note nearest the open one, before or after it: a
    /// journal kept in fits and starts has gaps.
    fn periodic_neighbour(&self, step: i32) {
        let Some(store) = self.store.borrow().clone() else { return };
        let Some(current) = self.tab().current() else { return };
        let found = store.periodic.nearest(&store.index().files, &current, step);
        match found {
            Some(path) => self.open(&path, None),
            None if store.periodic.period_of(&current).is_none() => {
                self.toasts.add_toast(crate::toast("The open note is not a periodic note."));
            }
            None => self.toasts.add_toast(crate::toast(if step < 0 { "No note before this one." } else { "No note after this one." })),
        }
    }

    /// The open note's tasks sorted as the vault's Task Sorter plugin does:
    /// in the editor as a step to undo, else in the file.
    fn sort_tasks(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        let tab = self.tab();
        if tab.editing() && !tab.editor.is_neovim() {
            if !tab.editor.sort_tasks() {
                self.toasts.add_toast(crate::toast("The tasks are in order already."));
            }
            return;
        }
        let Some(path) = self.note_to_write(&tab) else { return };
        match store.sort_tasks(&path) {
            Ok(true) => {
                self.written(&tab);
                self.offer_undo(store.keep_undo(|path| daftar_core::UndoWhat::Sorted(Vault::title(path))));
            }
            Ok(false) => self.toasts.add_toast(crate::toast("The tasks are in order already.")),
            Err(error) => self.toasts.add_toast(crate::toast(&format!("The tasks could not be sorted: {error}."))),
        }
    }

    /// Ctrl+Shift+N, New Task: the task form for the note on screen, in the
    /// section the cursor (with no editor, the reading place) is in; with no
    /// note, for today's scratchpad when it is there. The editor saves before
    /// the write, which reads the file again; the note on screen then shows it.
    fn new_task(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        let tab = self.tab();
        let (path, heading) = if let Some(path) = tab.current().filter(|p| Vault::is_note(p) && VaultStore::takes_tasks(p)) {
            // The cursor's line is the editor's, so the headings are read
            // from what it holds: saved first, the file is that text. Read
            // from an older file, lines typed above the cursor moved the
            // headings and the task went under another one.
            if tab.editing() {
                self.save_editors();
            }
            let line = if tab.editing() { tab.editor.line() } else { store.places.get(&path).unwrap_or(0) };
            let headings = daftar_core::Sections::headings(&store.text(&path).unwrap_or_default());
            let heading = daftar_core::Sections::heading_at(line, &headings).map(|index| headings[index].line);
            (path, heading)
        } else {
            let folder = self.scratchpad_folder();
            let folder = folder.trim().trim_matches('/');
            let name = format!("{}.md", Day::today());
            let path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
            (if store.index().files.contains(&path) { path } else { String::new() }, None)
        };
        let (save, this, writer) = (self.clone(), self.clone(), store.clone());
        crate::task_edit::present_new(
            &self.window,
            store,
            &path,
            heading,
            move || save.save_editors(),
            move |written| {
                let tab = this.tab();
                if tab.current().as_deref() == Some(written) {
                    this.written(&tab);
                }
                this.offer_undo(writer.keep_undo(|path| daftar_core::UndoWhat::Added(Vault::title(path))));
            },
        );
    }

    /// "Sort Headings Under This": the headings right under heading
    /// [index], or under the heading of the section the cursor (with no
    /// editor, the reading place) is in, in the order of their names; in the
    /// editor as a step to undo, else in the file.
    fn sort_headings(&self, index: Option<usize>) {
        let Some(store) = self.store.borrow().clone() else { return };
        let tab = self.tab();
        if tab.editing() && !tab.editor.is_neovim() {
            if let Err(why) = tab.editor.sort_headings(index) {
                self.toasts.add_toast(crate::toast(&why));
            }
            return;
        }
        let Some(path) = self.note_to_write(&tab) else { return };
        let line = if tab.editing() { tab.editor.line() } else { store.places.get(&path).unwrap_or(0) };
        match store.sort_headings(&path, index, line) {
            Ok(None) => self.written(&tab),
            Ok(Some(why)) => self.toasts.add_toast(crate::toast(&why)),
            Err(error) => self.toasts.add_toast(crate::toast(&format!("The headings could not be sorted: {error}."))),
        }
    }

    /// [edit] made to the front matter of the note on screen, the editor
    /// saved first; the store says why when it writes nothing.
    fn set_property(&self, edit: &PropertyEdit) {
        let Some(store) = self.store.borrow().clone() else { return };
        let tab = self.tab();
        let Some(path) = self.note_to_write(&tab) else { return };
        if let Err(why) = store.set_property(&path, edit) {
            self.toasts.add_toast(crate::toast(&why));
        }
        self.written(&tab);
        self.refresh_inspector();
    }

    /// The section of heading [index] at place [position] among the
    /// headings of its level: in the editor as a step to undo, else in the file.
    fn move_section(&self, index: usize, position: usize) {
        let Some(store) = self.store.borrow().clone() else { return };
        let tab = self.tab();
        if tab.editing() && !tab.editor.is_neovim() {
            tab.editor.move_section_to(index, position);
            return;
        }
        let Some(path) = self.note_to_write(&tab) else { return };
        match store.move_section(&path, index, position) {
            Ok(true) => self.written(&tab),
            Ok(false) => {}
            Err(error) => self.toasts.add_toast(crate::toast(&format!("The section could not be moved: {error}."))),
        }
    }

    /// The note a command writes in its file: Neovim's text saved first.
    fn note_to_write(&self, tab: &super::tab::Tab) -> Option<String> {
        if tab.editing() {
            tab.editor.save();
        }
        tab.current().filter(|p| Vault::is_note(p))
    }

    /// The note on screen shows what a command wrote in its file.
    fn written(&self, tab: &super::tab::Tab) {
        if tab.editing() {
            tab.editor.changed_on_disk();
        } else {
            tab.reader.reload();
        }
    }

    fn rename_tag(&self, tag: &str) {
        let Some(store) = self.store.borrow().clone() else { return };
        if !self.leave_editor() {
            return;
        }
        let this = self.clone();
        vault_dialogs::rename_tag(&self.window, store, tag, move |text| {
            this.toasts.add_toast(crate::toast(&text));
            this.redraw_page();
        });
    }

    /// Find and replace in the vault, or in [folder] when it is not empty.
    fn replace_in_vault(&self, folder: &str) {
        let Some(store) = self.store.borrow().clone() else { return };
        // What the editor holds is on disk before the search reads it.
        if !self.leave_editor() {
            return;
        }
        let this = self.clone();
        vault_dialogs::replace_in_vault(&self.window, store, folder, "", move |text| {
            this.toasts.add_toast(crate::toast(&text));
            this.redraw_page();
        });
    }

    /// The task on [line] of [path] postponed by [amount], as the Tasks
    /// plugin's menu does; refused when its line changed.
    fn postpone(&self, path: &str, line: usize, amount: Postpone) {
        let Some(store) = self.store.borrow().clone() else { return };
        let task = store.index().tasks().into_iter().find(|t| t.path == path && t.task.line == line);
        match task {
            Some(task) => self.move_task(&task, &BoardDrop::Postpone(amount)),
            None => self.toasts.add_toast(crate::toast("The task is not on that line any more.")),
        }
    }

    /// Plan Day (`docs/specs/day-planning.md`, 3.5): the editors save, the
    /// dialog shows today's plan, and Apply's writes come back as one toast
    /// with Undo, naming a task refused because its line moved.
    fn plan_day(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        self.save_editors();
        let (this, redraw) = (self.clone(), self.clone());
        crate::plan_day::present(
            &self.window,
            store,
            move |written| {
                if let Some((refused, _)) = written.refused.first() {
                    let text = crate::today::plain(&refused.task.task.text);
                    let more = written.refused.len() - 1;
                    let others = if more == 0 { String::new() } else { format!(" and {more} more") };
                    this.toasts
                        .add_toast(crate::toast(&format!("“{text}”{others} changed in its note before Apply. Nothing was written there.")));
                }
                if !written.receipts.is_empty() {
                    let said = daftar_core::UndoBatch::planned(written.receipts).said;
                    this.offer(&said);
                }
                this.redraw_page();
            },
            move || redraw.redraw_page(),
        );
    }

    /// Clear Time (`docs/specs/day-planning.md`, 3.7): the time at the
    /// start of the task on [line] of [path] taken away, with Undo; refused
    /// when its line changed.
    fn clear_time(&self, path: &str, line: usize) {
        let Some(store) = self.store.borrow().clone() else { return };
        let task = store.index().tasks().into_iter().find(|t| t.path == path && t.task.line == line);
        match task.map(|task| store.clear_time(&task)) {
            Some(Ok(())) => self.offer_undo(store.keep_undo(|_| daftar_core::UndoWhat::ClearedTime)),
            _ => self.toasts.add_toast(crate::toast("The task is not on that line any more, or has no time.")),
        }
    }

    /// The task on [line] of [path] scheduled for today (Move to Today,
    /// `docs/specs/redesign.md`, 7.3); refused when its line changed.
    fn move_to_today(&self, path: &str, line: usize) {
        let Some(store) = self.store.borrow().clone() else { return };
        let task = store.index().tasks().into_iter().find(|t| t.path == path && t.task.line == line);
        match task {
            Some(task) => self.move_task(&task, &BoardDrop::Scheduled(Day::today().to_string())),
            None => self.toasts.add_toast(crate::toast("The task is not on that line any more.")),
        }
    }

    /// The note at [path] read now, or every note in the list for "".
    fn mark_read(&self, path: &str) {
        let Some(store) = self.store.borrow().clone() else { return };
        let paths: Vec<String> = match path {
            "" => store.updated_since_read().into_iter().map(|(path, _)| path).collect(),
            path => vec![path.to_string()],
        };
        for path in &paths {
            store.places.mark_read(path);
        }
        self.refresh_updated();
    }

    /// The sidebar's list of notes changed since they were read.
    pub(super) fn refresh_updated(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        self.sidebar.set_updates_count(store.updated_since_read().len());
    }
}
