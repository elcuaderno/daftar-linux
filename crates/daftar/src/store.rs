//! The open vault: its folder, its index and its search, and the one way the
//! app writes a file.

use std::cell::{Cell, Ref, RefCell};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use daftar_core::day_plan::{self, Placed, Written};
use daftar_core::properties::{PropertyEdit, PropertySheet};
use daftar_core::{
    Areas, BoardDrop, Bookmarks, CalendarDay, CalendarWeek, Clock, DailyNotes, Day, EditUndo, Epic, ExcludedFiles, Failure, Iconic,
    JobNotes, PeriodicNotes, QuickCapture, RandomNote, ReplaceMatch, ReplacePattern, Scope, SearchIndex, Sections, TagRename, TaskAt,
    TaskFields, TaskLine, TaskSorter, TaskStatuses, Templates, TrashUndo, UndoBatch, UndoStack, UndoWhat, Undoable, Vault, VaultEdits,
    VaultIndex, VaultMoves, VaultReplace, VaultTask, WorkItems, WorkSettings,
};

use crate::places::PlaceBook;

/// What an Undo did: what the toast says, and for a move or a trash the
/// files it brought back, which the window follows as it follows a move.
#[derive(Debug)]
pub struct Undone {
    pub said: String,
    pub files: Option<crate::files::Done>,
}

pub struct VaultStore {
    pub root: PathBuf,
    index: RefCell<VaultIndex>,
    pub search: Arc<SearchIndex>,
    /// Told after the app wrote a note, for the sync that follows an edit.
    wrote: RefCell<Option<Box<dyn Fn()>>>,
    /// The bookmarks: `.daftar/bookmarks.json`, else Obsidian's `.obsidian/bookmarks.json`.
    pub bookmarks: RefCell<Bookmarks>,
    /// The icons and colors: `.daftar/icons.json`, else the Iconic plugin's.
    pub iconic: RefCell<Iconic>,
    /// Where each note was being read, and when.
    pub places: Rc<PlaceBook>,
    /// The Daily notes plugin's folder and format, as periods.
    pub periodic: PeriodicNotes,
    /// The Templates plugin's folder and formats.
    pub templates: Templates,
    /// What the lists leave out: Obsidian's excluded files and the files for
    /// AI agents (`files.hidden`), or nothing while hidden files are shown.
    excluded: RefCell<ExcludedFiles>,
    /// The vault's areas, and the window's focus on one of them
    /// (`docs/specs/redesign.md`, section 6): never written to the vault.
    focus: RefCell<(Areas, Option<Scope>)>,
    /// The note, and its text before and after, of the last write that took.
    last_write: RefCell<Option<(String, String, String)>>,
    /// The receipts of the edits made outside an editor, the newest last.
    undo: RefCell<UndoStack>,
    /// Show All Files: the focus does not narrow the file tree.
    all_files: Cell<bool>,
    /// The listed tasks and the work items, worked out once for the index
    /// as it is: the sidebar's counts and the page on screen read them
    /// after every change.
    listed: RefCell<Option<Vec<VaultTask>>>,
    listed_work: RefCell<Option<WorkItems>>,
}

impl VaultStore {
    pub fn new(root: PathBuf, index: VaultIndex, search: Arc<SearchIndex>) -> VaultStore {
        let (bookmarks, iconic, places) = (Bookmarks::load(&root), Iconic::load(&root), PlaceBook::load(&root));
        let (periodic, templates) = (PeriodicNotes::new(DailyNotes::read(&root)), Templates::read(&root));
        let root_areas = root.clone();
        VaultStore {
            root,
            index: RefCell::new(index),
            search,
            wrote: RefCell::new(None),
            bookmarks: RefCell::new(bookmarks),
            iconic: RefCell::new(iconic),
            places,
            periodic,
            templates,
            excluded: RefCell::new(ExcludedFiles::default()),
            focus: RefCell::new((Areas::in_vault(&root_areas), None)),
            last_write: RefCell::new(None),
            undo: RefCell::new(UndoStack::default()),
            all_files: Cell::new(false),
            listed: RefCell::new(None),
            listed_work: RefCell::new(None),
        }
    }

    /// The files the lists leave out: Obsidian's excluded files and those
    /// named [names] in any folder; none when [show] is on.
    pub fn set_hidden(&self, names: &[String], show: bool) {
        *self.excluded.borrow_mut() = if show { ExcludedFiles::default() } else { ExcludedFiles::load_with_names(&self.root, names) };
        self.forget_listed();
    }

    /// Whether the lists leave [path] out. A link to it still opens it.
    pub fn is_hidden(&self, path: &str) -> bool {
        self.excluded.borrow().contains(path)
    }

    pub fn excluded(&self) -> Ref<'_, ExcludedFiles> {
        self.excluded.borrow()
    }

    /// The file tree without the hidden files, narrowed to the focus's
    /// area until Show All Files (`docs/specs/redesign.md`, 6.2).
    pub fn tree(&self) -> Vec<daftar_core::TreeNode> {
        let index = self.index();
        let excluded = self.excluded.borrow();
        let focus = self.focus.borrow();
        if let Some(scope) = focus.1.as_ref().filter(|_| !self.all_files.get()) {
            let (files, folders) = focus.0.tree_within(scope, &index.files, &index.empty_folders, &JobNotes::of(&index));
            return excluded.tree(&files, &folders);
        }
        if excluded.is_empty() {
            return index.tree().to_vec();
        }
        excluded.tree(&index.files, &index.empty_folders)
    }

    /// Whether the file tree shows every file under a focus.
    pub fn all_files(&self) -> bool {
        self.all_files.get()
    }

    /// Show All Files: the focus no longer narrows the tree, until it changes.
    pub fn set_all_files(&self, all: bool) {
        self.all_files.set(all);
    }

    /// Whether a note is in the focus, read for many paths at once: what
    /// the search shows first. `None` with no focus.
    pub fn in_focus(&self) -> Option<impl Fn(&str) -> bool + use<>> {
        let focus = self.focus.borrow();
        let scope = focus.1.clone()?;
        let (areas, jobs) = (focus.0.clone(), JobNotes::of(&self.index()));
        Some(move |path: &str| areas.holds(&scope, path, &jobs))
    }

    /// The tags as the sidebar shows them, without the hidden notes'.
    pub fn tag_tree(&self) -> Vec<daftar_core::TagNode> {
        self.excluded.borrow().tag_tree(&self.index())
    }

    /// Whether the vault is a read-only clone (`daftar.readonly`), as git
    /// says it now: an empty state leaves out an action that writes.
    pub fn read_only(&self) -> bool {
        daftar_core::Git::read_only(&self.root)
    }

    /// The vault's areas, as its `.daftar.toml` has them when last read.
    pub fn areas(&self) -> Areas {
        self.focus.borrow().0.clone()
    }

    /// Reads the areas again; a focus on an area that went is cleared.
    /// True when the areas changed.
    pub fn reload_areas(&self) -> bool {
        // The work items read the vault's settings too.
        self.forget_listed();
        let areas = Areas::in_vault(&self.root);
        let mut focus = self.focus.borrow_mut();
        if focus.0 == areas {
            return false;
        }
        let kept = focus.1.as_ref().and_then(|scope| areas.kept(scope.id()));
        *focus = (areas, kept);
        true
    }

    /// The focus: an area, No area, or none.
    pub fn focus(&self) -> Option<Scope> {
        self.focus.borrow().1.clone()
    }

    /// Sets the focus; one on an area the vault does not have is none. A
    /// new focus narrows the tree again.
    pub fn set_focus(&self, scope: Option<Scope>) {
        let mut focus = self.focus.borrow_mut();
        focus.1 = scope.and_then(|scope| focus.0.kept(scope.id()));
        self.all_files.set(false);
    }

    /// The name of the area in focus, if any.
    pub fn focus_name(&self) -> Option<String> {
        let focus = self.focus.borrow();
        focus.1.as_ref().map(|scope| focus.0.name_of(scope))
    }

    /// The listed tasks of the notes in the focus: what Today, Upcoming and the board show.
    pub fn focused_tasks(&self) -> Vec<VaultTask> {
        let tasks = self.listed_tasks();
        let focus = self.focus.borrow();
        match &focus.1 {
            None => tasks,
            Some(scope) => focus.0.narrowed(scope, &tasks, &self.index()),
        }
    }

    /// The work items of the notes the lists show, with Ready, Waiting and
    /// Epics narrowed to the focus; what blocks a task is still read from
    /// every note shown.
    pub fn focused_work(&self) -> WorkItems {
        let work = self.work();
        let focus = self.focus.borrow();
        let Some(scope) = &focus.1 else { return work };
        let jobs = JobNotes::of(&self.index());
        work.within(|path| focus.0.holds(scope, path, &jobs))
    }

    /// The receipt of the last write, kept to be taken back (section 13):
    /// what the toast says and what Undo names come from [what].
    pub fn keep_undo(&self, what: impl FnOnce(&str) -> UndoWhat) -> Option<EditUndo> {
        let (path, old, new) = self.last_write.borrow_mut().take()?;
        let receipt = EditUndo::receipt(&path, &old, &new, &what(&path), &TaskStatuses::current(), Day::today())?;
        self.undo.borrow_mut().push(receipt.clone());
        Some(receipt)
    }

    /// Keeps a move, a rename or a trash to be taken back.
    pub fn keep(&self, undoable: Undoable) {
        self.undo.borrow_mut().push(undoable);
    }

    /// Takes back the newest edit, when what it wrote is still where it
    /// wrote it: `Undid Complete Task`, with the files a move or a trash
    /// brought back, or why nothing was undone. `None` when there is
    /// nothing to take back.
    pub fn undo(&self) -> Option<Result<Undone, String>> {
        let last = self.undo.borrow_mut().pop()?;
        let paths: Vec<String> = last.paths().into_iter().map(String::from).collect();
        let result = match last {
            Undoable::Lines(receipt) => self.undo_lines(&receipt).map(|said| Undone { said, files: None }),
            Undoable::Batch(batch) => self.undo_batch(&batch).map(|said| Undone { said, files: None }),
            Undoable::Move(undo) => VaultMoves::undo(&undo, &self.root).map(|changed| {
                let moves = undo.reversed();
                let folder = undo.folder.as_ref().map(|(from, to)| (to.as_str(), from.as_str()));
                crate::files::follow(self, &moves, folder);
                Undone { said: format!("Undid {}", undo.action), files: Some(crate::files::Done { changed, moves, ..Default::default() }) }
            }),
            Undoable::Trash(trashed) => crate::files::untrash(self, &trashed).map(|()| Undone {
                said: format!("Undid {}", TrashUndo::ACTION),
                files: Some(crate::files::Done { changed: BTreeSet::from([trashed.path.clone()]), ..Default::default() }),
            }),
        };
        match &result {
            Ok(_) => self.wrote(),
            // What was written before it there was written under it.
            Err(_) => self.undo.borrow_mut().forget(paths.iter().map(String::as_str)),
        }
        Some(result)
    }

    /// Puts back every line of [batch], the newest first, each when it is
    /// still where it was written; the lines whose note changed since stay.
    fn undo_batch(&self, batch: &UndoBatch) -> Result<String, String> {
        let (undone, refused) = batch.revert(&self.root);
        let paths: Vec<String> = batch.receipts.iter().map(|r| r.path.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        self.refresh(&paths);
        for path in &paths {
            if self.places.last_read(path).is_some() {
                self.places.mark_read(path);
            }
        }
        match refused.first() {
            None => Ok(format!("Undid {}", batch.action)),
            Some((path, _)) => {
                Err(format!("{} changed since; {undone} of {} lines were put back.", Vault::title(path), batch.receipts.len()))
            }
        }
    }

    /// Writes the time of each of [placed] at the start of its task's text
    /// (Plan Day's Apply, `docs/specs/day-planning.md`, 3.5), each refused
    /// when its line moved, and keeps what was written to be taken back as one.
    pub fn apply_plan(&self, placed: &[Placed]) -> Written {
        self.last_write.borrow_mut().take();
        let written = day_plan::write(&self.root, placed, &TaskStatuses::current(), Day::today());
        let paths: Vec<String> = placed.iter().map(|p| p.task.path.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        self.refresh(&paths);
        for path in &paths {
            if self.places.last_read(path).is_some() {
                self.places.mark_read(path);
            }
        }
        if !written.receipts.is_empty() {
            self.undo.borrow_mut().push(Undoable::Batch(UndoBatch::planned(written.receipts.clone())));
            self.wrote();
        }
        written
    }

    /// Clear Time (`docs/specs/day-planning.md`, 3.7): the time at the start
    /// of [task]'s text taken away, refused when its line moved.
    pub fn clear_time(&self, task: &VaultTask) -> Result<(), Failure> {
        let at = TaskAt { path: task.path.clone(), line: task.task.line, text: task.task.text.clone() };
        self.write(&task.path, |text| day_plan::cleared(text, &at))
    }

    /// Puts back the lines of [receipt], when they are still where it wrote them.
    fn undo_lines(&self, receipt: &EditUndo) -> Result<String, String> {
        let (name, path) = (Vault::title(&receipt.path), &receipt.path);
        if file_in(path, &self.root).is_none_or(|file| !file.is_file()) {
            return Err(format!("{name} is not there any more; nothing was undone."));
        }
        let result = VaultEdits::apply(path, &self.root, |text| EditUndo::reverted(text, receipt));
        self.refresh(std::slice::from_ref(path));
        match result {
            Ok(()) => {
                if self.places.last_read(path).is_some() {
                    self.places.mark_read(path);
                }
                Ok(format!("Undid {}", receipt.action))
            }
            Err(Failure::TextMoved | Failure::TaskMoved) => Err(format!("{name} changed since; nothing was undone.")),
            Err(Failure::Unreadable) => Err(format!("{name} could not be read; nothing was undone.")),
            Err(other) => Err(format!("{other}; nothing was undone.")),
        }
    }

    /// The open tasks' notes' tasks, without the hidden notes', for Today and the board.
    pub fn listed_tasks(&self) -> Vec<VaultTask> {
        if let Some(tasks) = self.listed.borrow().as_ref() {
            return tasks.clone();
        }
        let tasks: Vec<VaultTask> = {
            let excluded = self.excluded.borrow();
            self.index().tasks().into_iter().filter(|task| !excluded.contains(&task.path)).collect()
        };
        *self.listed.borrow_mut() = Some(tasks.clone());
        tasks
    }

    /// The vault's work items (`docs/specs/work-items.md`) over the notes
    /// the lists show: epics, dependencies, who each task waits for.
    pub fn work(&self) -> WorkItems {
        if let Some(work) = self.listed_work.borrow().as_ref() {
            return work.clone();
        }
        let work = {
            let excluded = self.excluded.borrow();
            self.work_of(|path| !excluded.contains(path))
        };
        *self.listed_work.borrow_mut() = Some(work.clone());
        work
    }

    /// Forgets the tasks and the work items worked out from the index: a
    /// note, the hidden files or the vault's settings changed.
    pub fn forget_listed(&self) {
        self.listed.borrow_mut().take();
        self.listed_work.borrow_mut().take();
    }

    /// The vault's work items over the notes [keep] says.
    pub fn work_of(&self, keep: impl Fn(&str) -> bool) -> WorkItems {
        let settings = WorkSettings::of(daftar_core::Settings::read(&self.root).file());
        let index = self.index();
        // A query in a note reads each task's area (`area is`, `group by area`).
        WorkItems::new(&index, &TaskStatuses::current(), &settings, keep).with_areas(&self.focus.borrow().0, &index)
    }

    /// Gives [task] an ID, drawn for its note, or keeps its own; the ID.
    pub fn add_task_id(&self, task: &TaskAt) -> Result<String, Failure> {
        let id = VaultEdits::add_task_id(&self.root, task, || WorkItems::new_id(&self.index(), &task.path, RandomNote::number))?;
        self.wrote_notes(std::slice::from_ref(&task.path));
        Ok(id)
    }

    /// Makes [blocked] wait on [blocker], which gets an ID when it has none.
    pub fn link_tasks(&self, blocked: &TaskAt, blocker: &TaskAt) -> Result<String, Failure> {
        let id =
            VaultEdits::link_tasks(&self.root, blocked, blocker, || WorkItems::new_id(&self.index(), &blocker.path, RandomNote::number))?;
        self.wrote_notes(&[blocked.path.clone(), blocker.path.clone()]);
        Ok(id)
    }

    /// Takes [id] out of [blocked]'s `⛔`.
    pub fn unlink_tasks(&self, blocked: &TaskAt, id: &str) -> Result<(), Failure> {
        VaultEdits::unlink_tasks(&self.root, blocked, id)?;
        self.wrote_notes(std::slice::from_ref(&blocked.path));
        Ok(())
    }

    /// An epic card moved on the Epics board: the note's `status` set to
    /// [to], refused when it is no longer [from] on disk.
    pub fn move_epic(&self, path: &str, from: &str, to: &str) -> Result<(), String> {
        let settings = WorkSettings::of(daftar_core::Settings::read(&self.root).file());
        let mut why = None;
        let written = self.write(path, |text| match Epic::moved(text, from, to, &settings) {
            Ok(new) => Ok(new),
            Err(reason) => {
                why = Some(reason);
                Ok(text.to_string())
            }
        });
        if let Some(why) = why {
            return Err(why);
        }
        written.map_err(|e| e.to_string())
    }

    /// After the core wrote [paths]: the index reads them again, the app's
    /// own change does not make them "updated since you read", and the sync
    /// hears of it.
    fn wrote_notes(&self, paths: &[String]) {
        self.refresh(paths);
        for path in paths {
            if self.places.last_read(path).is_some() {
                self.places.mark_read(path);
            }
        }
        self.wrote();
    }

    /// The periodic note of the period [day] falls in, made from the Daily
    /// notes plugin's template when it is not there yet; its vault path.
    pub fn periodic_note(&self, day: Day) -> Result<String, String> {
        let path = self.periodic.path_for(day);
        if self.index().files.contains(&path) {
            return Ok(path);
        }
        let template = &self.periodic.config.template;
        let source = if template.is_empty() {
            String::new()
        } else {
            self.text(&if Vault::is_note(template) { template.clone() } else { format!("{template}.md") }).unwrap_or_default()
        };
        let name = Vault::title(&path);
        let body = self.templates.fill(&source, &name, day, Clock::now());
        let made = crate::files::create_note(&self.root, &self.index(), &name, crate::files::parent(&path), &body);
        let made = made.map_err(|e| e.to_string())?;
        self.refresh(std::slice::from_ref(&made));
        self.wrote();
        Ok(made)
    }

    /// [day]'s scratch note in [folder], made empty when it is not there yet.
    pub fn scratchpad(&self, day: Day, folder: &str) -> Result<String, String> {
        let folder = folder.trim().trim_matches('/');
        let name = day.to_string();
        let path = if folder.is_empty() { format!("{name}.md") } else { format!("{folder}/{name}.md") };
        if self.index().files.contains(&path) {
            return Ok(path);
        }
        let made = crate::files::create_note(&self.root, &self.index(), &name, folder, "").map_err(|e| e.to_string())?;
        self.refresh(std::slice::from_ref(&made));
        self.wrote();
        Ok(made)
    }

    /// A note for the link [target] in [source] that goes nowhere yet: at the
    /// path the link names, else beside [source]; its vault path.
    pub fn create_note_for_link(&self, target: &str, source: &str) -> Result<String, String> {
        let clean = target.split(['#', '|']).next().unwrap_or("").trim();
        let mut parts: Vec<&str> = clean.split('/').filter(|p| !p.is_empty()).collect();
        let last = parts.pop().ok_or_else(|| format!("“{target}” is not a name for a note."))?;
        let name = last.strip_suffix(".md").unwrap_or(last);
        let folder = if parts.is_empty() { crate::files::parent(source).to_string() } else { parts.join("/") };
        let made = crate::files::create_note(&self.root, &self.index(), name, &folder, "").map_err(|e| e.to_string())?;
        self.refresh(std::slice::from_ref(&made));
        self.wrote();
        Ok(made)
    }

    /// The template notes of the vault, for New Note.
    pub fn template_notes(&self) -> Vec<String> {
        self.templates.templates(&self.index().files)
    }

    /// [template]'s text filled for a note named [name], made now.
    pub fn filled(&self, template: &str, name: &str) -> String {
        self.text(template).map_or_default(|text| self.templates.fill(&text, name, Day::today(), Clock::now()))
    }

    /// The notes read before that changed on disk since, by a pull or
    /// another app: the newest change first, with when, seconds since 1970.
    pub fn updated_since_read(&self) -> Vec<(String, i64)> {
        let index = self.index();
        let mut updated: Vec<(i64, String)> = index
            .notes
            .values()
            .filter_map(|note| {
                if self.is_hidden(&note.path) {
                    return None;
                }
                let read = self.places.last_read(&note.path)?;
                let modified = note.modified.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
                // Two seconds, as on the Mac: a save the app made a moment after a read is not news.
                (modified - read > 2).then(|| (modified, note.path.clone()))
            })
            .collect();
        updated.sort_by(|a, b| b.cmp(a));
        updated.into_iter().map(|(modified, path)| (path, modified)).collect()
    }

    /// The tasks of [path] sorted as the vault's Task Sorter plugin does:
    /// done and cancelled first in each section. False when none moved.
    pub fn sort_tasks(&self, path: &str) -> Result<bool, Failure> {
        let mut sorted = false;
        self.write(path, |text| {
            Ok(match TaskSorter::sort(text) {
                Some(result) => {
                    sorted = true;
                    result
                }
                None => text.to_string(),
            })
        })?;
        Ok(sorted)
    }

    /// The headings right under heading [index] of [path], or under the
    /// heading of the section [line] is in, in the order of their names.
    /// `Ok(Some(why))` when nothing changed.
    pub fn sort_headings(&self, path: &str, index: Option<usize>, line: usize) -> Result<Option<String>, Failure> {
        let mut why = None;
        self.write(path, |text| {
            Ok(Sections::sort_headings(text, index, line).unwrap_or_else(|reason| {
                why = Some(reason);
                text.to_string()
            }))
        })?;
        Ok(why)
    }

    /// The section of heading [index] of [path] at place [position] among
    /// the headings of its level, in the file. False when it did not move.
    pub fn move_section(&self, path: &str, index: usize, position: usize) -> Result<bool, Failure> {
        let mut moved = false;
        self.write(path, |text| {
            Ok(match Sections::move_section(text, index, position) {
                Some(result) => {
                    moved = true;
                    result.text
                }
                None => text.to_string(),
            })
        })?;
        Ok(moved)
    }

    /// [edit] made to the front matter of [path], or why it was not: YAML
    /// the form cannot show, a name that is taken, or a file that changed.
    pub fn set_property(&self, path: &str, edit: &PropertyEdit) -> Result<(), String> {
        let mut why = None;
        let written = self.write(path, |text| match PropertySheet::edit(text, edit) {
            Ok(new) => Ok(new),
            Err(reason) => {
                why = Some(reason);
                Ok(text.to_string())
            }
        });
        if let Some(why) = why {
            return Err(why);
        }
        written.map_err(|e| format!("The property could not be written: {e}."))
    }

    /// The notes that have the tag [tag] or one under it.
    pub fn notes_tagged(&self, tag: &str) -> Vec<String> {
        let mut paths: Vec<String> =
            self.index().notes.values().filter(|n| TagRename::has(&n.parsed.tags, tag)).map(|n| n.path.clone()).collect();
        paths.sort();
        paths
    }

    /// Renames the tag [old], and those under it, in every note that has it,
    /// several notes at a time. The notes written, and those that failed.
    pub fn rename_tag(&self, old: &str, new: &str) -> (Vec<String>, Vec<String>) {
        if !TagRename::is_valid(old) || !TagRename::is_valid(new) {
            return (vec![], vec![]);
        }
        let paths: Vec<String> = self.notes_tagged(old).into_iter().filter(|p| file_in(p, &self.root).is_some()).collect();
        let (mut written, mut failed) = (Vec::new(), Vec::new());
        for (path, outcome) in paths.iter().zip(VaultEdits::apply_all(&paths, &self.root, |text| TagRename::rename(text, old, new))) {
            match outcome {
                Ok(true) => written.push(path.clone()),
                Ok(false) => {}
                Err(_) => failed.push(path.clone()),
            }
            self.places.mark_read(path);
        }
        if !written.is_empty() {
            self.refresh(&written);
            self.wrote();
        }
        (written, failed)
    }

    /// Replaces the [chosen] matches of [note], read again and refused when
    /// its matches are not the [shown] ones.
    pub fn replace(&self, path: &str, pattern: &ReplacePattern, shown: &[ReplaceMatch], chosen: &BTreeSet<usize>) -> Result<(), Failure> {
        self.write(path, |text| VaultReplace::replace(text, pattern, shown, chosen).map_err(|_| Failure::TextMoved))
    }

    pub fn connect_wrote(&self, wrote: impl Fn() + 'static) {
        *self.wrote.borrow_mut() = Some(Box::new(wrote));
    }

    pub fn index(&self) -> Ref<'_, VaultIndex> {
        self.index.borrow()
    }

    /// Tells the sync that the app wrote to the vault.
    pub fn wrote(&self) {
        if let Some(wrote) = self.wrote.borrow().as_ref() {
            wrote();
        }
    }

    /// The text of the file at [path], when it is in the vault.
    pub fn text(&self, path: &str) -> Option<String> {
        fs::read(file_in(path, &self.root)?).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Ticks or opens a task. Only a note in the index is written, and only
    /// when its line still holds the task the page showed.
    pub fn toggle_task(&self, path: &str, line: usize, status: char) -> Result<(), Failure> {
        // The task the index read, which the page was drawn from.
        let expected = {
            let index = self.index();
            let note = index.notes.get(path).ok_or(Failure::Unreadable)?;
            note.parsed.tasks.iter().find(|t| t.line == line).map(|t| t.text.clone())
        };
        self.last_write.borrow_mut().take();
        let mut texts = None;
        VaultEdits::apply(path, &self.root, |text| {
            let new = VaultEdits::toggle_task(text, line, status, expected.as_deref(), Day::today())?;
            texts = Some((text.to_string(), new.clone()));
            Ok(new)
        })?;
        *self.last_write.borrow_mut() = texts.map(|(old, new)| (path.to_string(), old, new));
        self.refresh(&[path.to_string()]);
        if self.places.last_read(path).is_some() {
            self.places.mark_read(path);
        }
        self.wrote();
        Ok(())
    }

    /// A task dropped on a board column. The card's task must still be on its
    /// line, with the same status and words, or nothing is written.
    pub fn move_task(&self, task: &VaultTask, drop: &BoardDrop) -> Result<(), Failure> {
        self.write(&task.path, |text| VaultEdits::move_task(text, task.task.line, &task.task, drop, Day::today()))
    }

    /// The Edit Task dialog's save: refused when the line is no longer
    /// [before]. [asked] when the form asked who the new status waits for.
    pub fn edit_task(&self, path: &str, line: usize, before: &TaskFields, fields: &TaskFields, asked: bool) -> Result<(), Failure> {
        self.write(path, |text| VaultEdits::edit_task_asked(text, line, before, fields, asked))
    }

    /// Whether the note at [path] is a deprecated concept of the Open
    /// Knowledge Format, which quick open and search show dimmed.
    pub fn is_deprecated(&self, path: &str) -> bool {
        self.index().notes.get(path).is_some_and(|note| daftar_core::Okf::is_deprecated(path, &note.parsed.properties))
    }

    /// Mark as Verified: `{ by: <actor>, at: now }` in the concept's
    /// `verified`, every other line of the note as it is; refused on a
    /// note that is not a concept.
    pub fn mark_verified(&self, path: &str, actor: &str) -> Result<(), Failure> {
        self.write(path, |text| {
            daftar_core::Okf::mark_verified(path, text, actor, chrono::Utc::now())
                .map_err(|refused| Failure::Unwritable(refused.to_string()))
        })
    }

    /// Whether New Task may write in the note at [path]: not a week note in
    /// `Calendar/`, which is read-only here, as the phone writes it whole
    /// and would drop the task at its next change.
    pub fn takes_tasks(path: &str) -> bool {
        !CalendarWeek::is_week_note(path)
    }

    /// New Task: [fields] as a new task line at the end of the section of
    /// the heading on [heading_line] of [path], or at the end of the note.
    /// The file is read again at the write and every line it had stays.
    /// The Mac's `VaultStore.addTask`.
    pub fn add_task(&self, path: &str, heading_line: Option<usize>, fields: &TaskFields) -> Result<(), Failure> {
        if !Self::takes_tasks(path) {
            return Err(Failure::Unwritable("a week note in Calendar/ is the phone's, which writes it whole".to_string()));
        }
        let Some(line) = TaskLine::written(fields) else { return Err(Failure::Unreadable) };
        self.write(path, |text| Ok(QuickCapture::append_at_heading_line(&line, text, heading_line)))
    }

    /// One edit of a note in the index, through `VaultEdits::apply`; the index
    /// reads the note again either way, so a refused edit shows what is there.
    fn write(&self, path: &str, edit: impl FnOnce(&str) -> Result<String, Failure>) -> Result<(), Failure> {
        if !self.index().notes.contains_key(path) || file_in(path, &self.root).is_none() {
            return Err(Failure::Unreadable);
        }
        self.last_write.borrow_mut().take();
        let mut texts = None;
        let result = VaultEdits::apply(path, &self.root, |text| {
            let new = edit(text)?;
            texts = Some((text.to_string(), new.clone()));
            Ok(new)
        });
        if result.is_ok() {
            *self.last_write.borrow_mut() = texts.map(|(old, new)| (path.to_string(), old, new));
        }
        self.refresh(&[path.to_string()]);
        // The app's own change does not make the note "updated since you read".
        if result.is_ok() && self.places.last_read(path).is_some() {
            self.places.mark_read(path);
        }
        if result.is_ok()
            && let Some(wrote) = self.wrote.borrow().as_ref()
        {
            wrote();
        }
        result
    }

    /// The days from [start], [count] of them, in the phone's week notes.
    pub fn calendar_days(&self, start: Day, count: i64) -> Vec<CalendarDay> {
        let mut paths: Vec<String> = Vec::new();
        for offset in 0..count {
            let path = CalendarWeek::path(start.adding_days(offset));
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        let end = start.adding_days(count);
        paths
            .iter()
            .filter(|path| self.index().files.contains(*path))
            .filter_map(|path| self.text(path).map(|text| CalendarWeek::parse(&text, path)))
            .flatten()
            .filter(|day| day.day >= start && day.day < end)
            .collect()
    }

    /// Reads the files at [paths] again.
    pub fn refresh(&self, paths: &[String]) {
        let changed: BTreeSet<String> = paths.iter().cloned().collect();
        Vault::update_in_place(&mut self.index.borrow_mut(), &changed, &self.root, Some(&self.search));
        self.forget_listed();
    }
}

/// [path] inside [root], or `None` for an absolute path, a `.` or `..` part,
/// or a symlink that points out of the vault.
pub fn file_in(path: &str, root: &Path) -> Option<PathBuf> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") {
        return None;
    }
    let base = root.canonicalize().ok()?;
    let file = base.join(path);
    if file.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    // A file that is not there yet: its nearest folder that is.
    let mut existing = file.as_path();
    while !existing.exists() {
        existing = existing.parent()?;
    }
    let resolved = existing.canonicalize().ok()?;
    resolved.starts_with(&base).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_cannot_leave_the_vault() {
        let outside = std::env::temp_dir().join(format!("daftar-outside-{}", std::process::id()));
        let root = outside.join("vault");
        fs::create_dir_all(root.join("Notes")).unwrap();
        fs::write(outside.join("secret.md"), "no").unwrap();
        fs::write(root.join("Notes/a.md"), "yes").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("Notes/out")).unwrap();
        assert!(file_in("Notes/a.md", &root).is_some());
        assert!(file_in("Notes/new.md", &root).is_some());
        assert!(file_in("../secret.md", &root).is_none());
        assert!(file_in("Notes/../../secret.md", &root).is_none());
        assert!(file_in("/etc/passwd", &root).is_none());
        assert!(file_in("Notes/out/secret.md", &root).is_none());
        fs::remove_dir_all(&outside).unwrap();
    }

    /// A store on a vault of [notes], each a path and its text.
    fn store_of(notes: &[(&str, &str)]) -> (VaultStore, tempfile::TempDir) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in notes {
            let file = root.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let index = Vault::index(root.path(), None);
        (VaultStore::new(root.path().to_path_buf(), index, Arc::new(SearchIndex::new())), root)
    }

    /// The task of [store] on [line] of [path], as the index has it.
    fn task_on(store: &VaultStore, path: &str, line: usize) -> VaultTask {
        store.listed_tasks().into_iter().find(|t| t.path == path && t.task.line == line).unwrap()
    }

    /// docs/specs/redesign.md, case 52: each edit made outside an editor
    /// keeps a receipt, and an Undo writes back the bytes the note had.
    #[test]
    fn each_edit_outside_an_editor_is_taken_back() {
        let plan = "# Plan\n\n- [ ] a 📅 2026-12-01\n- [x] b ✅ 2026-11-01\n";
        let epic = "---\ntype: epic\nstatus: active\n---\n# E\n";
        let (store, root) = store_of(&[("Plan.md", plan), ("E.md", epic)]);
        let read = |path: &str| fs::read_to_string(root.path().join(path)).unwrap();
        type Edit = Box<dyn Fn(&VaultStore)>;
        let edits: Vec<(&str, Edit, UndoWhat)> = vec![
            ("Plan.md", Box::new(|s: &VaultStore| s.toggle_task("Plan.md", 2, ' ').unwrap()), UndoWhat::Tick),
            (
                "Plan.md",
                Box::new(|s: &VaultStore| s.move_task(&task_on(s, "Plan.md", 2), &BoardDrop::Status('/', None)).unwrap()),
                UndoWhat::Status,
            ),
            (
                "Plan.md",
                Box::new(|s: &VaultStore| {
                    s.move_task(&task_on(s, "Plan.md", 2), &BoardDrop::Postpone(daftar_core::Postpone::Day)).unwrap();
                }),
                UndoWhat::Drop(BoardDrop::Postpone(daftar_core::Postpone::Day)),
            ),
            (
                "Plan.md",
                Box::new(|s: &VaultStore| s.add_task("Plan.md", None, &TaskFields { text: "c".into(), ..TaskFields::default() }).unwrap()),
                UndoWhat::Added("Plan".into()),
            ),
            ("Plan.md", Box::new(|s: &VaultStore| assert!(s.sort_tasks("Plan.md").unwrap())), UndoWhat::Sorted("Plan".into())),
            (
                "E.md",
                Box::new(|s: &VaultStore| s.move_epic("E.md", "active", "done").unwrap()),
                UndoWhat::EpicMove { epic: "E".into(), status: "Done".into() },
            ),
        ];
        for (path, edit, what) in edits {
            let before = read(path);
            edit(&store);
            assert_ne!(read(path), before, "{what:?}");
            assert!(store.keep_undo(|_| what.clone()).is_some(), "{what:?}");
            assert!(store.undo().unwrap().is_ok(), "{what:?}");
            assert_eq!(read(path), before, "{what:?}");
        }
        assert!(store.undo().is_none());
    }

    /// Case 52: several edits are taken back the last first, and an edit
    /// that failed leaves nothing to take back.
    #[test]
    fn several_edits_are_taken_back_last_first() {
        let plan = "- [ ] a\n- [ ] b\n";
        let (store, root) = store_of(&[("Plan.md", plan)]);
        let read = || fs::read_to_string(root.path().join("Plan.md")).unwrap();
        store.toggle_task("Plan.md", 0, ' ').unwrap();
        store.keep_undo(|_| UndoWhat::Tick).unwrap();
        let once = read();
        store.toggle_task("Plan.md", 1, ' ').unwrap();
        store.keep_undo(|_| UndoWhat::Tick).unwrap();
        // The line moved since the board drew it: nothing is written, nothing kept.
        assert!(store.toggle_task("Plan.md", 5, ' ').is_err());
        assert!(store.keep_undo(|_| UndoWhat::Tick).is_none());
        assert_eq!(store.undo().map(|r| r.map(|u| u.said)), Some(Ok("Undid Complete Task".into())));
        assert_eq!(read(), once);
        assert!(store.undo().unwrap().is_ok());
        assert_eq!(read(), plan);
    }

    /// Case 52: a note another process changed between the edit and the
    /// Undo is left as it is, and a note that went is not made again.
    #[test]
    fn a_note_changed_since_is_left_as_it_is() {
        let (store, root) = store_of(&[("Plan.md", "- [ ] a\n"), ("Gone.md", "- [ ] g\n")]);
        store.toggle_task("Plan.md", 0, ' ').unwrap();
        store.keep_undo(|_| UndoWhat::Tick).unwrap();
        let other = "- [x] a, ticked and written again elsewhere\n";
        fs::write(root.path().join("Plan.md"), other).unwrap();
        assert_eq!(store.undo().map(|r| r.map(|u| u.said)), Some(Err("Plan changed since; nothing was undone.".into())));
        assert_eq!(fs::read_to_string(root.path().join("Plan.md")).unwrap(), other);
        store.toggle_task("Gone.md", 0, ' ').unwrap();
        store.keep_undo(|_| UndoWhat::Tick).unwrap();
        fs::remove_file(root.path().join("Gone.md")).unwrap();
        assert_eq!(store.undo().map(|r| r.map(|u| u.said)), Some(Err("Gone is not there any more; nothing was undone.".into())));
        assert!(!root.path().join("Gone.md").exists());
        assert!(store.undo().is_none());
    }

    #[test]
    fn a_move_writes_only_the_status_line() {
        let note = "---\ntype: epic\nstatus: \"active\"\n---\n# E\nstatus: active\n";
        let (store, root) = store_of(&[("E.md", note), ("New.md", "---\ntype: epic\n---\n")]);
        store.move_epic("E.md", "active", "done").unwrap();
        assert_eq!(fs::read_to_string(root.path().join("E.md")).unwrap(), "---\ntype: epic\nstatus: \"done\"\n---\n# E\nstatus: active\n");
        // The card showed active: the note on disk says done now, so nothing is written.
        assert!(store.move_epic("E.md", "active", "planned").is_err());
        assert_eq!(store.work().epics()["E.md"].status, "done");
        store.move_epic("New.md", "backlog", "planned").unwrap();
        assert_eq!(fs::read_to_string(root.path().join("New.md")).unwrap(), "---\ntype: epic\nstatus: planned\n---\n");
    }

    #[test]
    fn adding_a_dependency_gives_the_blocker_an_id() {
        let (store, root) = store_of(&[("T.md", "---\nprefix: hu\n---\n- [ ] A ⏳ 2026-12-02\n- [ ] B ⛔ x9 📅 2026-12-05\n")]);
        let at = |line: usize, text: &str| TaskAt { path: "T.md".into(), line, text: text.into() };
        let id = store.link_tasks(&at(4, "B"), &at(3, "A")).unwrap();
        assert!(id.starts_with("hu-") && id.len() == 7, "{id}");
        let text = fs::read_to_string(root.path().join("T.md")).unwrap();
        assert_eq!(text, format!("---\nprefix: hu\n---\n- [ ] A 🆔 {id} ⏳ 2026-12-02\n- [ ] B ⛔ x9,{id} 📅 2026-12-05\n"));
        // The index read the note again: B is blocked by A.
        let work = store.work();
        let b = work.find("T.md", 4).unwrap();
        assert_eq!(work.blocked_mark(b).as_deref(), Some("🔒 A"));
        // Again changes nothing, a task cannot block itself, and the ID stays when the link goes.
        assert_eq!(store.link_tasks(&at(4, "B"), &at(3, "A")).unwrap(), id);
        assert_eq!(fs::read_to_string(root.path().join("T.md")).unwrap(), text);
        assert_eq!(store.link_tasks(&at(3, "A"), &at(3, "A")), Err(Failure::BlocksItself));
        store.unlink_tasks(&at(4, "B"), &id).unwrap();
        assert!(!store.work().is_blocked(b));
        assert_eq!(store.add_task_id(&at(3, "A")).unwrap(), id);
    }

    /// docs/specs/redesign.md, 6.2: a focus narrows the file tree and the
    /// search's notes; Show All Files lifts it until the focus changes.
    #[test]
    fn a_focus_narrows_the_tree_until_show_all_files() {
        let (store, _root) = store_of(&[
            (".daftar.toml", "[areas.acme]\nname = \"Acme\"\nfolders = [\"Clients/Acme\"]\n"),
            ("Clients/Acme/Plan.md", "x"),
            ("Notes/Loose.md", "x"),
        ]);
        let tops = |store: &VaultStore| store.tree().iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        assert_eq!(tops(&store), ["Clients", "Notes"]);
        assert!(store.in_focus().is_none());
        store.set_focus(Some(Scope::Area("acme".into())));
        assert_eq!(tops(&store), ["Clients"]);
        let holds = store.in_focus().unwrap();
        assert!(holds("Clients/Acme/Plan.md") && !holds("Notes/Loose.md"));
        store.set_all_files(true);
        assert_eq!(tops(&store), ["Clients", "Notes"]);
        store.set_focus(Some(Scope::NoArea));
        assert!(!store.all_files());
        assert_eq!(tops(&store), ["Notes"]);
    }
}
