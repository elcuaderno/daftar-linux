//! What an edit made outside an editor wrote, kept so it can be taken back
//! (`docs/specs/redesign.md`, section 13), the port of `EditUndo.swift`: a
//! tick, a status, a postpone, a board drop, the task form, a new task, Sort
//! Tasks, an epic's move. It holds the one run of lines the edit changed, as
//! they were and as they became, so an undo writes back bytes the file had
//! and nothing about how a task is written changes. A move or a rename of a
//! note or a folder (`MoveUndo`) and a note sent to the Trash (`TrashUndo`)
//! are kept beside them, in one stack (`Undoable`).
//!
//! An undo follows the rule of every edit (`VaultEdits`): the file is read
//! again, and the lines are put back only when the lines the edit wrote are
//! still exactly there. A note changed since is left as it is.

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use crate::day::Day;
use crate::task_board::Drop;
use crate::task_line::{TaskLine, plain_text};
use crate::task_lists::relative_label;
use crate::task_status::{TaskStatuses, TaskType};
use crate::text::slugs;
use crate::vault::Vault;
use crate::vault_edits::Failure;

/// The longest a task's words are in a notice.
pub const LONGEST: usize = 48;

/// The receipt of one edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditUndo {
    /// The note, as a vault path.
    pub path: String,
    /// The first line the edit changed, from 0.
    pub line: usize,
    /// The lines as they were, each with the `\r` it had.
    pub before: Vec<String>,
    /// The lines the edit left in their place.
    pub after: Vec<String>,
    /// What the toast says: `Completed: Book the train`.
    pub said: String,
    /// What Undo names: `Complete Task`.
    pub action: String,
}

/// What the person did, which the toast and the Undo name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// A click on a task's box.
    Tick,
    /// A status menu.
    Status,
    /// A card dropped on a board column, or Postpone.
    Drop(Drop),
    /// The task form, saved.
    Form,
    /// A new task in the note titled so.
    Added(String),
    /// Sort Tasks in the note titled so.
    Sorted(String),
    /// An epic, by its title, moved to a status, by its column's title.
    EpicMove { epic: String, status: String },
    /// An application, by its company, moved to a stage, by its column's title.
    JobMove { company: String, stage: String },
    /// A time written at the start of a task's text by Plan Day
    /// (`docs/specs/day-planning.md`, 3.5).
    Planned,
    /// The time at the start of a task's text taken away (3.7).
    ClearedTime,
}

impl EditUndo {
    /// The receipt of an edit that took [old] to [new]: the one run of lines
    /// that differs, found from the lines the two share at the start and at
    /// the end. `None` when nothing changed.
    pub fn receipt(path: &str, old: &str, new: &str, what: &What, statuses: &TaskStatuses, today: Day) -> Option<EditUndo> {
        if old == new {
            return None;
        }
        let was: Vec<&str> = old.split('\n').collect();
        let now: Vec<&str> = new.split('\n').collect();
        let mut start = 0;
        while start < was.len() && start < now.len() && was[start] == now[start] {
            start += 1;
        }
        let mut end = 0;
        while end < was.len() - start && end < now.len() - start && was[was.len() - 1 - end] == now[now.len() - 1 - end] {
            end += 1;
        }
        // An edit that only took lines away wrote no line to know its place
        // by: the line above it, or else the one under it, is kept with it.
        if start + end == now.len() {
            if start > 0 {
                start -= 1;
            } else {
                end -= 1;
            }
        }
        let before: Vec<String> = was[start..was.len() - end].iter().map(|l| (*l).to_string()).collect();
        let after: Vec<String> = now[start..now.len() - end].iter().map(|l| (*l).to_string()).collect();
        let (said, action) = Self::label(what, &before, &after, statuses, today);
        Some(EditUndo { path: path.to_string(), line: start, before, after, said, action })
    }

    /// [text] with the edit of [undo] taken back; `TextMoved` when the
    /// lines the edit wrote are not exactly where it wrote them (the moved-
    /// line guard): the note changed since, and nothing is to be written.
    pub fn reverted(text: &str, undo: &EditUndo) -> Result<String, Failure> {
        let mut lines: Vec<&str> = text.split('\n').collect();
        let end = undo.line + undo.after.len();
        if undo.after.is_empty() || end > lines.len() || lines[undo.line..end].iter().zip(&undo.after).any(|(a, b)| a != b) {
            return Err(Failure::TextMoved);
        }
        lines.splice(undo.line..end, undo.before.iter().map(String::as_str));
        Ok(lines.join("\n"))
    }

    /// The toast's words and the Undo's name for an edit that took the
    /// lines [before] to [after].
    pub fn label(what: &What, before: &[String], after: &[String], statuses: &TaskStatuses, today: Day) -> (String, String) {
        match what {
            What::Added(note) => return (format!("Added the task to {note}."), "Add Task".into()),
            What::Sorted(note) => return (format!("Sorted the tasks of {note}."), "Sort Tasks".into()),
            What::EpicMove { epic, status } => return (format!("Moved {epic} to {status}."), "Move Epic".into()),
            What::JobMove { company, stage } => return (format!("Moved {company} to {stage}."), "Move Application".into()),
            What::Tick | What::Status | What::Drop(_) | What::Form | What::Planned | What::ClearedTime => {}
        }
        let clean = |line: &String| line.strip_suffix('\r').unwrap_or(line).to_string();
        let was = before.iter().find_map(|l| TaskLine::fields(&clean(l)));
        let lines: Vec<_> = after.iter().filter_map(|l| TaskLine::fields(&clean(l))).collect();
        // A repeating task that was ticked left two lines: the one that changed status is the task.
        let now = lines.iter().find(|f| Some(f.status) != was.as_ref().map(|w| w.status)).or_else(|| lines.first());
        let words = now.or(was.as_ref()).map_or_else(String::new, |f| short(&plain_text(&f.text)));
        let said = |verb: &str| if words.is_empty() { verb.to_string() } else { format!("{verb}: {words}") };
        match what {
            What::Planned => return (said("Planned"), "Plan Day".into()),
            What::ClearedTime => return (said("Cleared the time"), "Clear Time".into()),
            _ => {}
        }
        if let (Some(was), Some(now)) = (&was, now)
            && was.status != now.status
        {
            let status = statuses.status(now.status);
            return match status.kind {
                TaskType::Done => (said("Completed"), "Complete Task".into()),
                TaskType::Cancelled => (said("Cancelled"), "Cancel Task".into()),
                TaskType::Todo if statuses.kind(was.status).is_closed() => (said("Reopened"), "Reopen Task".into()),
                _ => {
                    let name = if status.is_default() && status.kind == TaskType::Todo { "To Do".to_string() } else { status.name };
                    (said(&name), "Change Status".into())
                }
            };
        }
        if let What::Drop(drop) = what {
            match drop {
                Drop::Postpone(_) | Drop::Scheduled(_) => {
                    // Move to Today names the day it set; a postpone, the day the task has now.
                    let day = match drop {
                        Drop::Scheduled(day) => Day::parse(day),
                        _ => now
                            .and_then(|f| f.due.clone().or_else(|| f.scheduled.clone()).or_else(|| f.start.clone()))
                            .and_then(|d| Day::parse(&d)),
                    };
                    let verb =
                        day.map_or_else(|| "Postponed".to_string(), |day| format!("Postponed to {}", relative_label(day, today, false)));
                    return (said(&verb), "Postpone Task".into());
                }
                Drop::Due(day) => {
                    return match day.as_deref().and_then(Day::parse) {
                        Some(day) => (said(&format!("Moved to {}", relative_label(day, today, false))), "Move Task".into()),
                        None => (said("No date"), "Move Task".into()),
                    };
                }
                Drop::Status(..) | Drop::Waiting(..) => {}
            }
        }
        (said("Changed"), "Edit Task".into())
    }
}

fn short(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= LONGEST {
        return text.to_string();
    }
    let cut: String = text.chars().take(LONGEST - 1).collect();
    format!("{}…", cut.trim())
}

/// What a toast offers beside its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    None,
    /// Undo: one click, on something just done.
    Undo,
    /// A choice with consequences.
    Choice,
}

/// How long a toast stays, in seconds: long enough to read at an easy
/// pace, five at least, eight for a [failure] or one that offers Undo,
/// twenty for one that offers a choice, and never more than twenty.
pub fn seconds(text: &str, failure: bool, offer: Offer) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a toast's words are few")]
    let words = text.split_whitespace().count() as f64;
    let mut seconds = (4.0 + words * 0.3).max(5.0);
    if failure || offer == Offer::Undo {
        seconds = seconds.max(8.0);
    }
    if offer == Offer::Choice {
        seconds = 20.0;
    }
    seconds.min(20.0)
}

/// What a move or a rename of a note or a folder did, kept so it can be
/// taken back (`docs/specs/redesign.md`, 13.3), the port of the Mac's
/// `MoveUndo`: where each file went, and the text before and after of
/// every note whose links it rewrote. An undo moves each file back by a
/// plain rename and writes the notes' texts back, only when every file is
/// where the move left it, every old place is free, and every note it
/// rewrote is as it left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveUndo {
    /// Old path to new path: one for a note, many for a folder.
    pub moves: BTreeMap<String, String>,
    /// The notes whose links followed, by their path after the move: the
    /// text before and after.
    pub touched: BTreeMap<String, (String, String)>,
    /// The folder moved, old and new; `None` for a file.
    pub folder: Option<(String, String)>,
    pub said: String,
    pub action: String,
}

impl MoveUndo {
    /// The receipt of a move of [from] to [to], a folder when [folder].
    pub fn new(
        from: &str,
        to: &str,
        folder: bool,
        moves: BTreeMap<String, String>,
        touched: BTreeMap<String, (String, String)>,
    ) -> MoveUndo {
        let notes = touched.keys().filter(|path| !moves.values().any(|moved| moved == *path)).count();
        let (said, action) = Self::words(from, to, folder, notes);
        MoveUndo { moves, touched, folder: folder.then(|| (from.to_string(), to.to_string())), said, action }
    }

    /// The words of a move of [from] to [to]: a rename when the folder is
    /// the same, a move else; [notes] is how many other notes' links followed.
    pub fn words(from: &str, to: &str, folder: bool, notes: usize) -> (String, String) {
        let name = |path: &str| if Vault::is_note(path) { Vault::title(path) } else { last(path).to_string() };
        let follow = match notes {
            0 => String::new(),
            1 => " 1 note's links follow.".into(),
            n => format!(" {n} notes' links follow."),
        };
        if parent(from) == parent(to) {
            return (format!("Renamed {} to {}.", name(from), name(to)), if folder { "Rename Folder" } else { "Rename Note" }.into());
        }
        let into = match parent(to) {
            "" => "the vault",
            folder => last(folder),
        };
        (format!("Moved {} to {into}.{follow}", name(to)), if folder { "Move Folder" } else { "Move Note" }.into())
    }

    /// Why the move cannot go back, as the toast says it; `None` when it
    /// can. [exists] says whether a vault path is a file or a folder now,
    /// and [text] what a note holds now. An old place that differs from the
    /// new one only by case is the file itself on a disk that folds case,
    /// not a file in the way.
    pub fn refusal(&self, exists: impl Fn(&str) -> bool, text: impl Fn(&str) -> Option<String>) -> Option<String> {
        let taken = |old: &str, new: &str| exists(old) && slugs::fold(old) != slugs::fold(new);
        if let Some((from, to)) = &self.folder {
            let name = last(to);
            if !exists(to) {
                return Some(format!("{name} is not there any more; nothing was undone."));
            }
            if taken(from, to) {
                return Some(format!("{name} could not go back: {from} is taken; nothing was undone."));
            }
        }
        for (old, new) in &self.moves {
            if !exists(new) {
                return Some(format!("{} is not there any more; nothing was undone.", Vault::title(new)));
            }
            if self.folder.is_none() && taken(old, new) {
                return Some(format!("{} could not go back: {old} is taken; nothing was undone.", Vault::title(new)));
            }
        }
        self.touched
            .iter()
            .find(|(path, (_, after))| text(path).as_ref() != Some(after))
            .map(|(path, _)| format!("{} changed since; nothing was undone.", Vault::title(path)))
    }

    /// The moves the other way: new path to old.
    pub fn reversed(&self) -> BTreeMap<String, String> {
        self.moves.iter().map(|(old, new)| (new.clone(), old.clone())).collect()
    }
}

/// A note sent to the Trash, kept so it can be taken back
/// (`docs/specs/redesign.md`, 13.3): its bytes, its path and its bookmark,
/// read before the trash, and when the Trash took it, to find its copy by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashUndo {
    pub path: String,
    pub bytes: Vec<u8>,
    pub bookmarked: bool,
    pub at: SystemTime,
}

impl TrashUndo {
    /// The largest note a trash keeps in memory to take back: a larger one
    /// asks first and has no Undo.
    pub const LARGEST: u64 = 16 * 1024 * 1024;
    pub const ACTION: &str = "Move to Trash";

    /// The words of a trash of [path] that [links] notes link to.
    pub fn words(path: &str, links: usize) -> String {
        let mut said = format!("Moved {} to the Trash.", Vault::title(path));
        match links {
            0 => {}
            1 => said.push_str(" 1 note links here; their links show as missing."),
            n => said.push_str(&format!(" {n} notes link here; their links show as missing.")),
        }
        said
    }

    /// Why it cannot come back, when a file is at its path again.
    pub fn refusal(path: &str, taken: bool) -> Option<String> {
        taken.then(|| format!("{path} is there again; nothing was undone."))
    }
}

/// The receipts of the lines one action wrote at once: a day's plan,
/// one time on each task (`docs/specs/day-planning.md`, 3.5). Undo takes
/// them back newest first, each through the moved-line guard, and keeps
/// what it took back when another line is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    /// In the order they were written.
    pub receipts: Vec<EditUndo>,
    /// What the toast says: `Planned 5 tasks`.
    pub said: String,
    /// What Undo names: `Plan Day`.
    pub action: String,
}

impl Batch {
    /// The batch of a day's plan: `Planned 1 task`, `Planned 5 tasks`.
    pub fn planned(receipts: Vec<EditUndo>) -> Batch {
        let said = match receipts.len() {
            1 => "Planned 1 task".to_string(),
            n => format!("Planned {n} tasks"),
        };
        Batch { receipts, said, action: "Plan Day".into() }
    }

    /// Takes each receipt back in the vault at [root], the newest first:
    /// the notes refused (`TextMoved`, gone or unreadable), each once by
    /// its path, and how many lines went back.
    pub fn revert(&self, root: &std::path::Path) -> (usize, Vec<(String, Failure)>) {
        let (mut undone, mut refused) = (0, Vec::<(String, Failure)>::new());
        for receipt in self.receipts.iter().rev() {
            match crate::VaultEdits::apply(&receipt.path, root, |text| EditUndo::reverted(text, receipt)) {
                Ok(()) => undone += 1,
                Err(failure) => {
                    if !refused.iter().any(|(path, _)| *path == receipt.path) {
                        refused.push((receipt.path.clone(), failure));
                    }
                }
            }
        }
        (undone, refused)
    }
}

/// One edit made outside an editor that can be taken back: lines of a
/// note, the lines of several at once, a move or a rename, or a note sent
/// to the Trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undoable {
    Lines(EditUndo),
    Batch(Batch),
    Move(MoveUndo),
    Trash(TrashUndo),
}

impl Undoable {
    /// What Undo names: `Complete Task`, `Move Note`.
    pub fn action(&self) -> &str {
        match self {
            Undoable::Lines(edit) => &edit.action,
            Undoable::Batch(batch) => &batch.action,
            Undoable::Move(edit) => &edit.action,
            Undoable::Trash(_) => TrashUndo::ACTION,
        }
    }

    /// The vault paths it is about: a line edit's note, a move's every
    /// path before and after and the notes it rewrote, a trashed note's.
    pub fn paths(&self) -> BTreeSet<&str> {
        match self {
            Undoable::Lines(edit) => BTreeSet::from([edit.path.as_str()]),
            Undoable::Batch(batch) => batch.receipts.iter().map(|r| r.path.as_str()).collect(),
            Undoable::Move(edit) => edit
                .moves
                .iter()
                .flat_map(|(old, new)| [old.as_str(), new.as_str()])
                .chain(edit.touched.keys().map(String::as_str))
                .collect(),
            Undoable::Trash(edit) => BTreeSet::from([edit.path.as_str()]),
        }
    }
}

impl From<EditUndo> for Undoable {
    fn from(edit: EditUndo) -> Undoable {
        Undoable::Lines(edit)
    }
}

/// The receipts of a window, the newest last, at most [EditUndo::DEPTH].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoStack {
    receipts: Vec<Undoable>,
}

impl EditUndo {
    /// How many receipts are kept.
    pub const DEPTH: usize = 30;
}

impl UndoStack {
    pub fn push(&mut self, receipt: impl Into<Undoable>) {
        self.receipts.push(receipt.into());
        if self.receipts.len() > EditUndo::DEPTH {
            self.receipts.remove(0);
        }
    }

    /// The newest receipt, taken off.
    pub fn pop(&mut self) -> Option<Undoable> {
        self.receipts.pop()
    }

    pub fn last(&self) -> Option<&Undoable> {
        self.receipts.last()
    }

    pub fn len(&self) -> usize {
        self.receipts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.receipts.is_empty()
    }

    /// Drops the receipts that name any of [paths]: after a refusal, what
    /// was written before it there was written under it.
    pub fn forget<'a>(&mut self, paths: impl IntoIterator<Item = &'a str>) {
        let paths: BTreeSet<&str> = paths.into_iter().collect();
        self.receipts.retain(|r| r.paths().is_disjoint(&paths));
    }

    pub fn clear(&mut self) {
        self.receipts.clear();
    }
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task_board::Postpone;
    use crate::{OwnSettings, QuickCapture, TaskSorter, VaultEdits};

    const NOTE: &str = "# Work\n\n- [ ] Book the train 📅 2026-10-26\n- [ ] Water the plants 🔁 every week 📅 2026-10-26\n- [/] Write the report\n\nThe end.\n";

    fn today() -> Day {
        Day::parse("2026-10-26").unwrap()
    }

    fn ticked(text: &str, line: usize) -> String {
        VaultEdits::toggle_task(
            text,
            line,
            TaskLine::parse(text.split('\n').nth(line).unwrap().trim_end_matches('\r'), line, "").unwrap().status,
            None,
            today(),
        )
        .unwrap()
    }

    fn receipt(old: &str, new: &str, what: &What) -> Option<EditUndo> {
        EditUndo::receipt("Work.md", old, new, what, &TaskStatuses::default(), today())
    }

    #[test]
    fn a_tick_is_taken_back_to_the_same_bytes() {
        let new = ticked(NOTE, 2);
        let undo = receipt(NOTE, &new, &What::Tick).unwrap();
        assert_eq!(undo.line, 2);
        assert_eq!(undo.before, ["- [ ] Book the train 📅 2026-10-26"]);
        assert_eq!(undo.after, ["- [x] Book the train 📅 2026-10-26 ✅ 2026-10-26"]);
        assert_eq!((undo.said.as_str(), undo.action.as_str()), ("Completed: Book the train", "Complete Task"));
        assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), NOTE);
    }

    #[test]
    fn a_repeating_task_that_became_two_lines_is_one_again() {
        let new = ticked(NOTE, 3);
        let undo = receipt(NOTE, &new, &What::Tick).unwrap();
        assert_eq!((undo.before.len(), undo.after.len()), (1, 2));
        assert_eq!(undo.said, "Completed: Water the plants");
        assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), NOTE);
    }

    #[test]
    fn nothing_changed_is_no_receipt() {
        assert_eq!(receipt(NOTE, NOTE, &What::Tick), None);
    }

    #[test]
    fn a_note_with_carriage_returns_keeps_them() {
        let old = NOTE.replace('\n', "\r\n");
        let new = ticked(&old, 3);
        let undo = receipt(&old, &new, &What::Tick).unwrap();
        assert!(undo.after.iter().all(|l| l.ends_with('\r')));
        assert_eq!(undo.said, "Completed: Water the plants");
        assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), old);
    }

    #[test]
    fn a_line_edited_in_between_is_refused() {
        let new = ticked(NOTE, 2);
        let undo = receipt(NOTE, &new, &What::Tick).unwrap();
        let later = new.replace("Book the train", "Book the night train");
        assert_eq!(EditUndo::reverted(&later, &undo), Err(Failure::TextMoved));
        assert_eq!(EditUndo::reverted(NOTE, &undo), Err(Failure::TextMoved));
        assert_eq!(EditUndo::reverted("", &undo), Err(Failure::TextMoved));
    }

    #[test]
    fn a_line_added_above_is_refused() {
        let new = ticked(NOTE, 2);
        let undo = receipt(NOTE, &new, &What::Tick).unwrap();
        assert_eq!(EditUndo::reverted(&format!("A new first line\n{new}"), &undo), Err(Failure::TextMoved));
    }

    #[test]
    fn a_change_elsewhere_in_the_note_is_kept() {
        let new = ticked(NOTE, 2);
        let undo = receipt(NOTE, &new, &What::Tick).unwrap();
        let later = new.replace("The end.", "The end, written since.");
        assert_eq!(EditUndo::reverted(&later, &undo).unwrap(), NOTE.replace("The end.", "The end, written since."));
    }

    #[test]
    fn a_new_task_goes_again() {
        let new = QuickCapture::append_at_heading_line("- [ ] Call the bank ➕ 2026-10-26", NOTE, Some(0));
        let undo = receipt(NOTE, &new, &What::Added("Work".into())).unwrap();
        assert_eq!((undo.said.as_str(), undo.action.as_str()), ("Added the task to Work.", "Add Task"));
        assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), NOTE);
        for old in ["", "One line"] {
            let new = QuickCapture::append_at_heading_line("- [ ] Call the bank", old, None);
            let undo = receipt(old, &new, &What::Added("Work".into())).unwrap();
            assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), old);
        }
    }

    #[test]
    fn sorted_tasks_go_back_to_their_order() {
        let old = "## A\n\n- [ ] one\n- [x] two ✅ 2026-10-20\n- [ ] three\n- [-] four\n\ntext\n";
        let new = TaskSorter::sort(old).unwrap();
        let undo = receipt(old, &new, &What::Sorted("Work".into())).unwrap();
        assert_eq!(undo.said, "Sorted the tasks of Work.");
        assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), old);
    }

    #[test]
    fn lines_only_taken_away_keep_a_line_to_know_the_place_by() {
        for (old, new) in [("a\nb\nc", "a\nc"), ("a\nb", "b"), ("a\nb", "a"), ("a\nb\n", ""), ("a\na\na", "a")] {
            let undo = receipt(old, new, &What::Form).unwrap();
            assert!(!undo.after.is_empty(), "{old:?}");
            assert_eq!(EditUndo::reverted(new, &undo).unwrap(), old, "{old:?}");
        }
        let bare =
            EditUndo { path: "x.md".into(), line: 0, before: vec!["a".into()], after: vec![], said: String::new(), action: String::new() };
        assert_eq!(EditUndo::reverted("b", &bare), Err(Failure::TextMoved));
    }

    #[test]
    fn each_edit_says_what_it_did() {
        let task = TaskLine::parse("- [ ] Book the train 📅 2026-10-26", 2, "").unwrap();
        let label = |what: What, new: String, statuses: &TaskStatuses| -> (String, String) {
            let undo = EditUndo::receipt("Work.md", NOTE, &new, &what, statuses, today()).unwrap();
            assert_eq!(EditUndo::reverted(&new, &undo).unwrap(), NOTE);
            (undo.said, undo.action)
        };
        let defaults = TaskStatuses::default();
        let moved = |drop: Drop| VaultEdits::move_task(NOTE, 2, &task, &drop, today()).unwrap();
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let drop = Drop::Status('x', None);
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("Completed: Book the train", "Complete Task"));
        let drop = Drop::Status('-', Some("No train".into()));
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("Cancelled: Book the train", "Cancel Task"));
        let drop = Drop::Status('/', None);
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("In Progress: Book the train", "Change Status"));
        let drop = Drop::Postpone(Postpone::TwoDays);
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("Postponed to Wed: Book the train", "Postpone Task"));
        let drop = Drop::Scheduled("2026-10-28".into());
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("Postponed to Wed: Book the train", "Postpone Task"));
        let drop = Drop::Due(Some("2026-10-27".into()));
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("Moved to tomorrow: Book the train", "Move Task"));
        let drop = Drop::Due(None);
        assert_eq!(label(What::Drop(drop.clone()), moved(drop), &defaults), pair("No date: Book the train", "Move Task"));
        let own = OwnSettings::new("[tasks.statuses.review]\nsymbol = \"r\"\nname = \"In Review\"\ntype = \"IN_PROGRESS\"\n", None);
        let review = TaskStatuses::from_settings(&own).unwrap();
        let new = VaultEdits::set_task_status(NOTE, 2, &task, 'r', None, None, today()).unwrap();
        assert_eq!(label(What::Status, new, &review), pair("In Review: Book the train", "Change Status"));
        // A done task ticked again is open again.
        let done = ticked(NOTE, 2);
        let open = ticked(&done, 2);
        assert_eq!(receipt(&done, &open, &What::Tick).unwrap().said, "Reopened: Book the train");
        // The form, with no status change.
        let fields = TaskLine::fields("- [ ] Book the train 📅 2026-10-26").unwrap();
        let mut changed = fields.clone();
        changed.priority = Some("⏫".into());
        let new = VaultEdits::edit_task(NOTE, 2, &fields, &changed).unwrap();
        assert_eq!(label(What::Form, new, &defaults), pair("Changed: Book the train", "Edit Task"));
        // The moves that are no task's.
        let epic = What::EpicMove { epic: "Pathinnova".into(), status: "Done".into() };
        let old = "---\ntype: epic\nstatus: active\n---\n# Pathinnova\n";
        let undo = EditUndo::receipt("Pathinnova.md", old, &old.replace("active", "done"), &epic, &defaults, today()).unwrap();
        assert_eq!((undo.said.as_str(), undo.action.as_str()), ("Moved Pathinnova to Done.", "Move Epic"));
    }

    #[test]
    fn a_long_task_is_cut_in_the_notice() {
        let long = format!("- [ ] {}[[Some Note|its label]]", "word ".repeat(30));
        let new = ticked(&long, 0);
        let said = receipt(&long, &new, &What::Tick).unwrap().said;
        assert!(said.starts_with("Completed: word word") && said.ends_with('…'));
        assert!(said.chars().count() <= "Completed: ".len() + LONGEST);
    }

    #[test]
    fn a_notice_stays_as_long_as_it_takes_to_read() {
        assert!((seconds("Pulled", false, Offer::None) - 5.0).abs() < f64::EPSILON);
        assert!((seconds("Completed: Book the train", false, Offer::Undo) - 8.0).abs() < f64::EPSILON);
        assert!((seconds("Nothing was written.", true, Offer::None) - 8.0).abs() < f64::EPSILON);
        assert!((seconds(&"word ".repeat(500), false, Offer::None) - 20.0).abs() < f64::EPSILON);
        assert!((seconds("Nothing was pushed.", true, Offer::Choice) - 20.0).abs() < f64::EPSILON);
        let mut last = 0.0;
        for words in 1..=80 {
            let now = seconds(&"word ".repeat(words), false, Offer::None);
            assert!(now >= last);
            last = now;
        }
    }

    #[test]
    fn no_more_edits_are_kept_than_the_depth() {
        let mut stack = UndoStack::default();
        for line in 0..31 {
            stack.push(EditUndo {
                path: "a.md".into(),
                line,
                before: vec![],
                after: vec!["x".into()],
                said: String::new(),
                action: String::new(),
            });
        }
        assert_eq!(stack.len(), 30);
        assert!(matches!(stack.pop(), Some(Undoable::Lines(EditUndo { line: 30, .. }))));
        stack.forget(["a.md"]);
        assert!(stack.is_empty());
    }
}
