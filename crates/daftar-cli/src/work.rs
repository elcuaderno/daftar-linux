//! Work items on the command line (`docs/specs/work-items.md`): the filters
//! of `tasks` (`--ready`, `--waiting`, `--blocked`, `--epic`, `--id`), its
//! `id`, `block` and `archive`, and `epics`; and the lines the MCP server's
//! `get_task`, `ready_tasks`, `waiting_tasks`, `epic_status` and `epics`
//! answer. Each returns the lines it prints, so the tests run them on a
//! synthetic vault. A write goes through `VaultEdits`, as the app's does.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use clap::Subcommand;
use serde_json::{Value, json};

use daftar_core::{
    Day, ExcludedFiles, RandomNote, ShoppingList, TaskArchive, TaskAt, TaskIds, TaskLine, TaskStatuses, Vault, VaultEdits, VaultIndex,
    VaultTask, WorkItems, WorkSettings,
};

#[derive(Subcommand)]
pub enum Action {
    /// Gives the task on a line an ID (🆔), or prints the one it has:
    /// `daftar-cli tasks id Tasks/Work.md:12`.
    Id {
        /// The note and the line, from 1, as `tasks` prints them.
        task: String,
    },
    /// Makes the task on a line wait on another (⛔): the other gets an ID
    /// when it has none. `daftar-cli tasks block Tasks/Work.md:12 --by hu-k3f9`.
    Block {
        /// The note and the line, from 1, of the task that waits.
        task: String,
        /// The task it waits on: its ID, or its note and line.
        #[arg(long)]
        by: String,
        /// Takes the dependency away instead.
        #[arg(long)]
        remove: bool,
    },
    /// Moves the closed work out of the task notes: each top-level task
    /// whose tree is all closed, the newest ✅ or ❌ more than `--days` days
    /// ago, goes to `<archive_folder>/<note> <year>.md` under the same
    /// headings (`[work]` in the vault's `.daftar.toml`). It never commits.
    Archive {
        /// Days a tree must have been closed; `archive_after_days` (90) at first.
        #[arg(long)]
        days: Option<i64>,
        /// Prints what it would move, and writes nothing.
        #[arg(long)]
        dry_run: bool,
        /// The notes to archive from; else every note right in `tasks_folder`.
        notes: Vec<String>,
    },
}

/// The narrowing of `tasks` by work items: options of their own, so clap
/// builds them in a function of their own, as a debug build's test that
/// builds every command ran out of stack with them inline.
#[derive(Default, clap::Args)]
pub struct Filters {
    /// Only the ones to do now: open, not on hold, not blocked, and not
    /// starting or scheduled after today.
    #[arg(long)]
    pub ready: bool,
    /// Only the ones waiting on someone: on hold, or with `[waiting:: …]`.
    #[arg(long)]
    pub waiting: bool,
    /// Only the ones blocked: open, and waiting (⛔) on an open task.
    #[arg(long)]
    pub blocked: bool,
    /// Only the tasks of this epic note (`type: epic`).
    #[arg(long, add = clap_complete::engine::ArgValueCandidates::new(crate::note_candidates))]
    pub epic: Option<String>,
    /// Only the task with this ID (🆔).
    #[arg(long)]
    pub id: Option<String>,
}

impl Filters {
    /// Whether the filters ask for tasks by name, an ID or an epic, which
    /// the shopping list's items answer to as well.
    pub fn names_tasks(&self) -> bool {
        self.epic.is_some() || self.id.is_some()
    }

    /// Whether [task] passes, as [work] reads it; [ready] is the Ready list.
    fn keeps(&self, work: &WorkItems, task: &VaultTask, epic: Option<&str>, ready: &HashSet<usize>) -> bool {
        let Some(i) = work.find(&task.path, task.task.line) else { return self.is_empty() };
        (!self.ready || ready.contains(&i))
            && (!self.waiting || (work.is_open(i) && (work.kind(i) == daftar_core::TaskType::OnHold || task.task.waiting.is_some())))
            && (!self.blocked || work.is_blocked(i))
            && epic.is_none_or(|epic| work.epic(i).is_some_and(|e| e.path == epic))
            && self.id.as_deref().is_none_or(|id| task.task.id.as_deref() == Some(id))
    }

    fn is_empty(&self) -> bool {
        !self.ready && !self.waiting && !self.blocked && self.epic.is_none() && self.id.is_none()
    }

    /// [tasks] narrowed to the ones these filters keep, the Ready list as of [today].
    pub fn apply(&self, index: &VaultIndex, work: &WorkItems, tasks: Vec<VaultTask>, today: Day) -> Result<Vec<VaultTask>, String> {
        if self.is_empty() {
            return Ok(tasks);
        }
        let epic = self.epic.as_deref().map(|note| crate::note_path(index, note)).transpose()?;
        if let Some(path) = &epic
            && !work.epics().contains_key(path)
        {
            return Err(format!("{path} is not an epic: its front matter has no `type: epic`"));
        }
        let ready: HashSet<usize> =
            if self.ready { work.ready(today).into_iter().flat_map(|group| group.tasks).collect() } else { HashSet::new() };
        Ok(tasks.into_iter().filter(|task| self.keeps(work, task, epic.as_deref(), &ready)).collect())
    }
}

/// The work of the vault at [root] as the notes the lists show it.
/// Under `--area`, the lists keep the area's notes, while what blocks a
/// task and an epic's progress are read from every note shown.
pub fn items(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles) -> WorkItems {
    let shown = hidden.unnarrowed();
    let work = WorkItems::new(index, &TaskStatuses::load(root), &WorkSettings::of(&crate::config(root)), |path| !shown.contains(path))
        .with_areas(&daftar_core::Areas::in_vault(root), index);
    if hidden.only.is_some() { work.within(|path| !hidden.contains(path)) } else { work }
}

/// [items] with Ready and Waiting as the lists show them: without the
/// shopping list's note, whose items still block, count in an epic and
/// answer to their ID (`docs/specs/shopping-list.md`, section 1).
pub fn listed(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles) -> WorkItems {
    let work = items(root, index, hidden);
    match ShoppingList::note(&crate::config(root)) {
        Some(note) => work.within(|path| path != note && !hidden.contains(path)),
        None => work,
    }
}

/// The fields `--json` adds to [row], a task's record.
pub fn add_json(work: &WorkItems, task: &VaultTask, row: &mut Value) {
    let i = work.find(&task.path, task.task.line);
    row["id"] = json!(task.task.id);
    row["depends_on"] = json!(task.task.depends_on);
    row["blocked"] = json!(i.is_some_and(|i| work.is_blocked(i)));
    row["waiting"] = json!(task.task.waiting);
    row["epic"] = json!(i.and_then(|i| work.epic(i)).map(|epic| epic.name.clone()));
    row["area"] = json!(work.area_id(&task.path));
}

/// The task `note:line` names (the line from 1), as its note has it now.
pub fn task_at(root: &Path, index: &VaultIndex, spec: &str) -> Result<TaskAt, String> {
    let (note, line) = spec.rsplit_once(':').ok_or_else(|| format!("{spec}: name a task as note:line"))?;
    let line: usize = line.trim().parse().map_err(|_| format!("{spec}: the line is a number, from 1"))?;
    let at = line.checked_sub(1).ok_or("lines count from 1")?;
    let path = crate::note_path(index, note)?;
    let text = fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    let raw = text.split('\n').nth(at).ok_or_else(|| format!("{path} has no line {line}"))?.trim_end_matches('\r');
    let task = TaskLine::parse(raw, at, "").ok_or_else(|| format!("{path}:{line} is not a task"))?;
    Ok(TaskAt { path, line: at, text: task.text })
}

/// A new ID for a task of [path]: its note's `prefix`, drawn again until
/// no task of the vault has it.
pub fn new_id(index: &VaultIndex, path: &str) -> String {
    WorkItems::new_id(index, path, RandomNote::number)
}

/// Gives [task] an ID, or keeps its own; the ID.
pub fn add_id(root: &Path, index: &VaultIndex, task: &TaskAt) -> Result<String, String> {
    VaultEdits::add_task_id(root, task, || new_id(index, &task.path)).map_err(|e| format!("{}:{}: {e}", task.path, task.line + 1))
}

/// The one task with the ID [id], refused when none or two have it.
pub fn task_with_id(root: &Path, index: &VaultIndex, id: &str) -> Result<TaskAt, String> {
    let mut found: Vec<(String, usize)> = index
        .notes
        .values()
        .flat_map(|note| note.parsed.tasks.iter().filter(|t| t.id.as_deref() == Some(id)).map(|t| (note.path.clone(), t.line)))
        .collect();
    found.sort();
    match found.as_slice() {
        [] => Err(format!("no task has the ID {id}")),
        [(path, line)] => {
            let text = fs::read_to_string(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
            let raw = text.split('\n').nth(*line).unwrap_or_default().trim_end_matches('\r');
            let task = TaskLine::parse(raw, *line, "").filter(|t| t.id.as_deref() == Some(id));
            let task = task.ok_or_else(|| format!("{path}:{} no longer has the ID {id}; list the tasks again", line + 1))?;
            Ok(TaskAt { path: path.clone(), line: *line, text: task.text })
        }
        many => Err(format!(
            "the ID {id} is on more than one task: {}",
            many.iter().map(|(path, line)| format!("{path}:{}", line + 1)).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// The task [by] names: an ID, or `note:line`.
fn named_task(root: &Path, index: &VaultIndex, by: &str) -> Result<TaskAt, String> {
    if TaskIds::is_id(by.trim()) { task_with_id(root, index, by.trim()) } else { task_at(root, index, by) }
}

/// Makes [blocked] wait on the task [by] names, or with [remove] no longer;
/// the line [blocked] is on after.
pub fn block(root: &Path, index: &VaultIndex, blocked: &TaskAt, by: &str, remove: bool) -> Result<String, String> {
    let at = |task: &TaskAt| format!("{}:{}", task.path, task.line + 1);
    if remove {
        let id = if TaskIds::is_id(by.trim()) {
            by.trim().to_string()
        } else {
            let blocker = task_at(root, index, by)?;
            let text = fs::read_to_string(root.join(&blocker.path)).unwrap_or_default();
            let raw = text.split('\n').nth(blocker.line).unwrap_or_default().trim_end_matches('\r');
            TaskLine::parse(raw, blocker.line, "")
                .and_then(|t| t.id)
                .ok_or_else(|| format!("{} has no ID, so nothing waits on it", at(&blocker)))?
        };
        VaultEdits::unlink_tasks(root, blocked, &id).map_err(|e| format!("{}: {e}", at(blocked)))?;
    } else {
        return link(root, index, blocked, &named_task(root, index, by)?);
    }
    Ok(line_now(root, blocked))
}

/// Makes [blocked] wait on [blocker]; the line [blocked] is on after.
pub fn link(root: &Path, index: &VaultIndex, blocked: &TaskAt, blocker: &TaskAt) -> Result<String, String> {
    VaultEdits::link_tasks(root, blocked, blocker, || new_id(index, &blocker.path))
        .map_err(|e| format!("{}:{}: {e}", blocked.path, blocked.line + 1))?;
    Ok(line_now(root, blocked))
}

/// `path:line`, a tab, and the line [task] is on as its note has it now.
fn line_now(root: &Path, task: &TaskAt) -> String {
    let text = fs::read_to_string(root.join(&task.path)).unwrap_or_default();
    format!("{}:{}\t{}", task.path, task.line + 1, text.split('\n').nth(task.line).unwrap_or_default().trim_end_matches('\r'))
}

/// The epics as `epics` lists them, a line each in the board's order:
/// status, target, done/total, blocked, waiting, path; the closed ones
/// with [all]. With [json], one array.
pub fn epics(work: &WorkItems, all: bool, json: bool) -> Vec<String> {
    let board = work.board();
    let columns = board.columns.iter().chain(board.closed.iter().filter(|_| all));
    let cards: Vec<_> = columns.flat_map(|column| column.cards.iter()).collect();
    if json {
        let rows: Vec<Value> = cards
            .iter()
            .map(|card| {
                let (epic, p) = (&card.epic, &card.progress);
                json!({
                    "path": epic.path, "name": epic.name, "status": epic.status, "closed": epic.closed,
                    "target": epic.target.map(|d| d.to_string()), "id": epic.id, "context": epic.context(),
                    "done": p.done, "canceled": p.canceled, "open": p.open, "total": p.total(),
                    "blocked": p.blocked, "waiting": p.waiting, "progress": p.ratio(),
                })
            })
            .collect();
        return vec![Value::Array(rows).to_string()];
    }
    cards
        .iter()
        .map(|card| {
            let (epic, p) = (&card.epic, &card.progress);
            let target = epic.target.map_or_else(|| "-".to_string(), |d| d.to_string());
            format!("{}\t{target}\t{}/{}\t{} blocked\t{} waiting\t{}", epic.status, p.done, p.total(), p.blocked, p.waiting, epic.path)
        })
        .collect()
}

/// A task's line as the lists print it, with what holds it: `🔒` and its
/// first open blocker (`+N` more), and its epic.
fn line(work: &WorkItems, i: usize) -> String {
    let task = &work.tasks()[i];
    let mut line = crate::task_line(task);
    if let Some(mark) = work.blocked_mark(i) {
        line.push(' ');
        line.push_str(&mark);
    }
    if let Some(epic) = work.epic(i) {
        line.push_str(&format!(" ◆ {}", epic.name));
    }
    line
}

/// The Ready list: `## note › heading`, then its tasks; [limit] tasks at most.
pub fn ready(work: &WorkItems, today: Day, limit: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut left = limit;
    for group in work.ready(today) {
        if left == 0 {
            break;
        }
        let heading = if group.heading.is_empty() { String::new() } else { format!(" › {}", group.heading) };
        lines.push(format!("## {}{heading}", Vault::title(&group.path)));
        for &i in group.tasks.iter().take(left) {
            lines.push(line(work, i));
        }
        left = left.saturating_sub(group.tasks.len());
    }
    lines
}

/// The Waiting list: `## who`, then the tasks waiting on them.
pub fn waiting(work: &WorkItems) -> Vec<String> {
    let mut lines = Vec::new();
    for group in work.waiting() {
        lines.push(format!("## {}", group.who));
        lines.extend(group.tasks.iter().map(|&i| line(work, i)));
    }
    lines
}

/// Everything about the task with the ID [id]: where it is, its line, its
/// status, dates and fields, what it waits on and what waits on it.
pub fn get_task(work: &WorkItems, root: &Path, id: &str) -> Result<Vec<String>, String> {
    let found = work.with_id(id);
    let &i = match found {
        [] => return Err(format!("no task has the ID {id}")),
        [one] => one,
        many => {
            let places: Vec<String> = many.iter().map(|&i| format!("{}:{}", work.tasks()[i].path, work.tasks()[i].task.line + 1)).collect();
            return Err(format!("the ID {id} is on more than one task: {}", places.join(", ")));
        }
    };
    let task = &work.tasks()[i];
    let t = &task.task;
    let status = work.statuses().status(t.status);
    let text = fs::read_to_string(root.join(&task.path)).unwrap_or_default();
    let mut lines = vec![
        format!("{}:{}", task.path, t.line + 1),
        format!("line: {}", text.split('\n').nth(t.line).unwrap_or_default().trim_end_matches('\r')),
        format!("text: {}", t.text),
        format!(
            "status: [{}] {} ({}, {})",
            status.symbol,
            status.name,
            status.kind.type_name(),
            status.category.map_or("none", daftar_core::TaskCategory::name)
        ),
    ];
    for (name, value) in [
        ("created", &t.created),
        ("start", &t.start),
        ("scheduled", &t.scheduled),
        ("due", &t.due),
        ("done", &t.done),
        ("cancelled", &t.cancelled),
        ("recurring", &t.recurring),
        ("reason", &t.reason),
        ("waiting", &t.waiting),
    ] {
        if let Some(value) = value {
            lines.push(format!("{name}: {value}"));
        }
    }
    if let Some(epic) = work.epic(i) {
        lines.push(format!("epic: {} ({})", epic.name, epic.path));
    }
    for dependency in &t.depends_on {
        let blockers = work.with_id(dependency);
        if blockers.is_empty() {
            lines.push(format!("depends on: {dependency}\t(no task has it)"));
        }
        for &b in blockers {
            let blocker = &work.tasks()[b];
            let name = work.statuses().status(blocker.task.status).name;
            lines.push(format!(
                "depends on: {dependency}\t{}:{}\t[{}] {} ({name})",
                blocker.path,
                blocker.task.line + 1,
                blocker.task.status,
                blocker.task.text
            ));
        }
    }
    for b in work.blocked_by(i) {
        let blocked = &work.tasks()[b];
        lines.push(format!("blocks: {}:{}\t[{}] {}", blocked.path, blocked.task.line + 1, blocked.task.status, blocked.task.text));
    }
    Ok(lines)
}

/// An epic's properties and progress, its open tasks with their IDs, and
/// the blocked ones with what blocks them.
pub fn epic_status(work: &WorkItems, path: &str) -> Result<Vec<String>, String> {
    let epic = work.epics().get(path).ok_or_else(|| format!("{path} is not an epic: its front matter has no `type: epic`"))?;
    let p = work.progress(path);
    let mut lines = vec![epic.path.clone(), format!("status: {}{}", epic.status, if epic.closed { " (closed)" } else { "" })];
    if let Some(target) = epic.target {
        lines.push(format!("target: {target}"));
    }
    if let Some(id) = &epic.id {
        lines.push(format!("id: {id}"));
    }
    let percent = p.ratio().map_or_else(String::new, |r| format!(" ({:.0}%)", r * 100.0));
    lines.push(format!(
        "progress: {}/{} done{percent}, {} canceled, {} blocked, {} waiting",
        p.done,
        p.total(),
        p.canceled,
        p.blocked,
        p.waiting
    ));
    let open: Vec<usize> = work.epic_tasks(path).into_iter().filter(|&i| work.is_open(i)).collect();
    lines.push(String::new());
    lines.push("## Open".into());
    for &i in &open {
        let id = work.tasks()[i].task.id.as_deref().map_or_else(String::new, |id| format!(" 🆔 {id}"));
        lines.push(format!("{}{id}", crate::task_line(&work.tasks()[i])));
    }
    let blocked: Vec<usize> = open.into_iter().filter(|&i| work.is_blocked(i)).collect();
    if !blocked.is_empty() {
        lines.push(String::new());
        lines.push("## Blocked".into());
        for i in blocked {
            lines.push(crate::task_line(&work.tasks()[i]));
            for b in work.blockers(i) {
                let blocker = &work.tasks()[b];
                lines.push(format!("\tby {}:{}\t[{}] {}", blocker.path, blocker.task.line + 1, blocker.task.status, blocker.task.text));
            }
        }
    }
    Ok(lines)
}

/// `tasks archive`: the trees each note moves to its archive notes, as
/// `path:line`, the archive note and the tree's first line; written unless
/// [dry_run]. A note that changed on disk meanwhile is skipped, with a
/// message on stderr, and nothing of it is written.
pub fn archive(
    root: &Path,
    index: &VaultIndex,
    hidden: &ExcludedFiles,
    notes: &[String],
    days: Option<i64>,
    dry_run: bool,
    today: Day,
) -> Result<Vec<String>, String> {
    let settings = WorkSettings::of(&crate::config(root));
    let statuses = TaskStatuses::load(root);
    let days = days.unwrap_or(settings.archive_after_days);
    let archive_folder = format!("{}/", settings.archive_folder);
    let mut paths: Vec<String> = if notes.is_empty() {
        let folder = format!("{}/", settings.tasks_folder);
        index
            .notes
            .keys()
            .filter(|path| path.strip_prefix(&folder).is_some_and(|name| !name.contains('/')) && !hidden.contains(path))
            .cloned()
            .collect()
    } else {
        notes.iter().map(|note| crate::note_path(index, note)).collect::<Result<_, _>>()?
    };
    paths.retain(|path| !path.starts_with(&archive_folder));
    paths.sort();
    let mut lines = Vec::new();
    for path in paths {
        let text = fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        let plan = TaskArchive::plan(&text, today, days, &statuses);
        if plan.trees.is_empty() {
            continue;
        }
        let name = Vault::title(&path);
        let mut by_archive: BTreeMap<String, Vec<&daftar_core::ArchivedTree>> = BTreeMap::new();
        for tree in &plan.trees {
            by_archive.entry(TaskArchive::path(&settings.archive_folder, &name, tree.year)).or_default().push(tree);
        }
        let shown: Vec<String> = plan
            .trees
            .iter()
            .map(|tree| {
                let to = TaskArchive::path(&settings.archive_folder, &name, tree.year);
                format!("{path}:{}\t{to}\t{}", tree.line + 1, tree.lines[0].trim())
            })
            .collect();
        if dry_run {
            lines.extend(shown);
            continue;
        }
        if fs::read_to_string(root.join(&path)).ok().as_deref() != Some(text.as_str()) {
            err!("daftar-cli: {path} changed while it was read; skipped, nothing of it written");
            continue;
        }
        // Each archive note written, with what it held before (none when it
        // was made): when a later one fails, they are put back, so nothing
        // of this note is in two places and a run after the fix adds nothing twice.
        let mut done: Vec<(&String, Option<String>)> = Vec::new();
        let mut failed = None;
        for (to, trees) in &by_archive {
            let written = if root.join(to).is_file() {
                let mut before = String::new();
                VaultEdits::apply(to, root, |now| {
                    before = now.to_string();
                    Ok(TaskArchive::merged(Some(now), &name, trees))
                })
                .map(|()| Some(before))
                .map_err(|e| e.to_string())
            } else {
                VaultEdits::create(to, root, &TaskArchive::merged(None, &name, trees)).map(|()| None).map_err(|e| e.to_string())
            };
            match written {
                Ok(before) => done.push((to, before)),
                Err(e) => {
                    failed = Some(format!("{to}: {e}"));
                    break;
                }
            }
        }
        if let Some(failed) = failed {
            let mut kept = Vec::new();
            for (to, before) in done.into_iter().rev() {
                let undone = match before {
                    Some(before) => VaultEdits::apply(to, root, |_| Ok(before)),
                    None => VaultEdits::delete(to, root),
                };
                if let Err(e) = undone {
                    kept.push(format!("{to} ({e})"));
                }
            }
            return Err(if kept.is_empty() {
                format!("{failed}; nothing of {path} was archived")
            } else {
                format!("{failed}; {path} is unchanged, but its trees are still in {}, so remove them there by hand", kept.join(", "))
            });
        }
        let written =
            VaultEdits::apply(&path, root, |now| if now == text { Ok(plan.source.clone()) } else { Err(daftar_core::Failure::TextMoved) });
        match written {
            Ok(()) => lines.extend(shown),
            Err(e) => err!("daftar-cli: {path}: {e}; its trees are in the archive and still in the note, so remove them by hand"),
        }
    }
    Ok(lines)
}

/// The audit's warnings of work items (`docs/specs/work-items.md`, 11), as
/// `(path, line from 1, rule, message)`, in the vault's order. [root] is
/// read for an epic's `status` line.
pub fn problems(work: &WorkItems, root: &Path) -> Vec<(String, usize, &'static str, String)> {
    let mut found = Vec::new();
    let tasks = work.tasks();
    let place = |i: usize| format!("{}:{}", tasks[i].path, tasks[i].task.line + 1);
    let mut push = |i: usize, rule: &'static str, what: String| found.push((tasks[i].path.clone(), tasks[i].task.line + 1, rule, what));
    let max = work.settings().reason_max;
    for (i, task) in tasks.iter().enumerate() {
        let t = &task.task;
        if let Some(id) = &t.id {
            let others: Vec<String> = work.with_id(id).iter().filter(|&&o| o != i).map(|&o| place(o)).collect();
            if !others.is_empty() {
                push(i, "task-id-duplicate", format!("🆔 {id} is on {} too: a ⛔ to it names more than one task", others.join(", ")));
            }
        }
        for dependency in t.depends_on.iter().filter(|d| !work.has_id(d)) {
            push(i, "task-depends-unknown", format!("⛔ {dependency}: no task has this ID, so it blocks nothing"));
        }
        if !work.is_open(i)
            && let Some(child) = (i + 1..tasks.len()).find(|&c| work.parent(c) == Some(i) && work.is_open(c))
        {
            push(i, "task-closed-parent", format!("closed, but its sub-task on line {} is open", tasks[child].task.line + 1));
        }
        if let Some(epic) = t.epic.as_deref().filter(|_| !work.epic_field_resolves(i)) {
            push(i, "task-epic-not-epic", format!("[epic:: {epic}] names no epic note (one with `type: epic`)"));
        }
        for (name, value) in [("reason", &t.reason), ("waiting", &t.waiting)] {
            let length = value.as_deref().map_or(0, |v| v.chars().count());
            if length > max {
                push(i, "task-field-long", format!("the {name} is {length} characters, more than {max} (`reason_max` of `[work]`)"));
            }
        }
    }
    for cycle in cycles(work) {
        let ids: Vec<&str> = cycle.iter().filter_map(|&i| tasks[i].task.id.as_deref()).collect();
        push(cycle[0], "task-depends-cycle", format!("depends on itself through ⛔: {}", ids.join(" → ")));
    }
    let first = &work.settings().epic_statuses[0];
    for epic in work.epics().values().filter(|epic| !epic.closed && epic.status != *first) {
        if work.epic_tasks(&epic.path).into_iter().any(|i| work.is_open(i)) {
            continue;
        }
        let text = fs::read_to_string(root.join(&epic.path)).unwrap_or_default();
        let line = daftar_core::JobSearch::property_line(&text, "status");
        found.push((
            epic.path.clone(),
            line,
            "epic-active-empty",
            format!("{}, but none of its tasks is open: add one, or close it", epic.status),
        ));
    }
    found
}

/// The cycles of `⛔` among the tasks, each the tasks of one strongly
/// connected part, its first task in the vault's order first.
fn cycles(work: &WorkItems) -> Vec<Vec<usize>> {
    let tasks = work.tasks();
    let edges: Vec<Vec<usize>> =
        tasks.iter().map(|t| t.task.depends_on.iter().flat_map(|id| work.with_id(id).iter().copied()).collect()).collect();
    // Tarjan's algorithm, with a stack of its own rather than recursion.
    let n = tasks.len();
    let (mut index, mut low, mut on) = (vec![usize::MAX; n], vec![0; n], vec![false; n]);
    let (mut stack, mut next, mut found) = (Vec::new(), 0, Vec::new());
    for start in 0..n {
        if index[start] != usize::MAX {
            continue;
        }
        let mut walk: Vec<(usize, usize)> = vec![(start, 0)];
        while let Some(&(node, edge)) = walk.last() {
            if edge == 0 {
                index[node] = next;
                low[node] = next;
                next += 1;
                stack.push(node);
                on[node] = true;
            }
            if let Some(&to) = edges[node].get(edge) {
                walk.last_mut().unwrap().1 += 1;
                if index[to] == usize::MAX {
                    walk.push((to, 0));
                } else if on[to] {
                    low[node] = low[node].min(index[to]);
                }
                continue;
            }
            walk.pop();
            if let Some(&(parent, _)) = walk.last() {
                low[parent] = low[parent].min(low[node]);
            }
            if low[node] == index[node] {
                let mut part = Vec::new();
                while let Some(member) = stack.pop() {
                    on[member] = false;
                    part.push(member);
                    if member == node {
                        break;
                    }
                }
                if part.len() > 1 || edges[node].contains(&node) {
                    part.sort_unstable();
                    found.push(part);
                }
            }
        }
    }
    found.sort();
    found
}

/// `tasks id`, `tasks block` and `tasks archive`.
pub fn run(action: Action, root: &Path, hidden: &ExcludedFiles) -> Result<Vec<String>, String> {
    let index = Vault::index(root, None);
    match action {
        Action::Id { task } => {
            let task = task_at(root, &index, &task)?;
            Ok(vec![add_id(root, &index, &task)?])
        }
        Action::Block { task, by, remove } => {
            let task = task_at(root, &index, &task)?;
            Ok(vec![block(root, &index, &task, &by, remove)?])
        }
        Action::Archive { days, dry_run, notes } => archive(root, &index, hidden, &notes, days, dry_run, Day::today()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = root.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        root
    }

    const CTX: &str = "# Ctx\n\n## A\n\n- [x] old ✅ 2026-01-10\n    - [x] sub ✅ 2026-01-09\n- [x] recent ✅ 2026-11-20\n- [x] mixed ✅ 2026-01-10\n    - [ ] open sub\n\n## B\n\n- [-] dropped ❌ 2025-12-30\n";

    #[test]
    fn the_archive_moves_old_closed_trees() {
        let root = vault(&[("Tasks/Ctx.md", CTX), ("Tasks/Deep/Other.md", "- [x] deep ✅ 2020-01-01\n")]);
        let today = Day::parse("2026-12-01").unwrap();
        let run = |dry_run: bool| {
            let index = Vault::index(root.path(), None);
            archive(root.path(), &index, &ExcludedFiles::default(), &[], None, dry_run, today).unwrap()
        };
        let planned = run(true);
        assert_eq!(
            planned,
            [
                "Tasks/Ctx.md:5\tTasks/Archive/Ctx 2026.md\t- [x] old ✅ 2026-01-10",
                "Tasks/Ctx.md:13\tTasks/Archive/Ctx 2025.md\t- [-] dropped ❌ 2025-12-30",
            ]
        );
        // A dry run writes nothing.
        assert_eq!(fs::read_to_string(root.path().join("Tasks/Ctx.md")).unwrap(), CTX);
        assert!(!root.path().join("Tasks/Archive").exists());
        assert_eq!(run(false), planned);
        let read = |path: &str| fs::read_to_string(root.path().join(path)).unwrap();
        assert_eq!(
            read("Tasks/Ctx.md"),
            "# Ctx\n\n## A\n\n- [x] recent ✅ 2026-11-20\n- [x] mixed ✅ 2026-01-10\n    - [ ] open sub\n\n## B\n"
        );
        assert_eq!(
            read("Tasks/Archive/Ctx 2026.md"),
            "---\narchived_from: \"[[Ctx]]\"\n---\n\n# Ctx\n\n## A\n\n- [x] old ✅ 2026-01-10\n    - [x] sub ✅ 2026-01-09\n"
        );
        assert!(read("Tasks/Archive/Ctx 2025.md").starts_with("---\narchived_from: \"[[Ctx]]\"\n---\n\n# Ctx\n\n## B\n\n- [-] dropped"));
        // A subfolder's note is not read, and a second run finds nothing.
        assert_eq!(read("Tasks/Deep/Other.md"), "- [x] deep ✅ 2020-01-01\n");
        assert!(run(false).is_empty());
    }

    #[test]
    fn an_archive_note_that_fails_leaves_none_written() {
        // The 2026 archive note cannot be made: a folder has its name.
        let root = vault(&[("Tasks/Ctx.md", CTX), ("Tasks/Archive/Ctx 2026.md/keep", "")]);
        let today = Day::parse("2026-12-01").unwrap();
        let index = Vault::index(root.path(), None);
        let error = archive(root.path(), &index, &ExcludedFiles::default(), &[], None, false, today).unwrap_err();
        assert!(error.contains("nothing of Tasks/Ctx.md was archived"), "{error}");
        assert_eq!(fs::read_to_string(root.path().join("Tasks/Ctx.md")).unwrap(), CTX);
        assert!(!root.path().join("Tasks/Archive/Ctx 2025.md").exists());
        // An archive note that was there gets back what it held.
        fs::write(root.path().join("Tasks/Archive/Ctx 2025.md"), "kept\n").unwrap();
        archive(root.path(), &index, &ExcludedFiles::default(), &[], None, false, today).unwrap_err();
        assert_eq!(fs::read_to_string(root.path().join("Tasks/Archive/Ctx 2025.md")).unwrap(), "kept\n");
    }

    #[test]
    fn ids_dependencies_and_lists() {
        let root = vault(&[
            (
                "Tasks/Work.md",
                "---\nprefix: HU\n---\n## [[Bayat]]\n\n- [ ] Ship ⏳ 2026-11-20\n- [ ] Release\n- [w] Wait [waiting:: Arian]\n",
            ),
            ("Bayat.md", "---\ntype: epic\nstatus: active\ntarget: 2026-12-20\n---\n"),
        ]);
        let index = Vault::index(root.path(), None);
        let id = add_id(root.path(), &index, &task_at(root.path(), &index, "Tasks/Work.md:6").unwrap()).unwrap();
        assert!(id.starts_with("hu-"), "{id}");
        let index = Vault::index(root.path(), None);
        let release = task_at(root.path(), &index, "Tasks/Work:7").unwrap();
        let after = block(root.path(), &index, &release, &id, false).unwrap();
        assert_eq!(after, format!("Tasks/Work.md:7\t- [ ] Release ⛔ {id}"));
        let index = Vault::index(root.path(), None);
        let work = items(root.path(), &index, &ExcludedFiles::default());
        let lines = get_task(&work, root.path(), &id).unwrap();
        assert!(lines.contains(&"epic: Bayat (Bayat.md)".to_string()), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("blocks: Tasks/Work.md:7")), "{lines:?}");
        assert!(get_task(&work, root.path(), "nope").is_err());
        let status = epic_status(&work, "Bayat.md").unwrap();
        assert!(status.contains(&"progress: 0/3 done (0%), 0 canceled, 1 blocked, 0 waiting".to_string()), "{status:?}");
        assert_eq!(epics(&work, false, false), ["active\t2026-12-20\t0/3\t1 blocked\t0 waiting\tBayat.md"]);
        let today = Day::parse("2026-12-01").unwrap();
        let ready = ready(&work, today, 10);
        assert_eq!(ready[0], "## Work › [[Bayat]]");
        // Release is blocked; `[w]` is no status of this vault, so to do, and ready.
        assert_eq!(ready[1..], ["Tasks/Work.md:6\t[ ] Ship ⏳ 2026-11-20 ◆ Bayat", "Tasks/Work.md:8\t[w] Wait 👤 Arian ◆ Bayat"]);
        assert_eq!(waiting(&work)[0], "## Arian");
        // Taken away by the blocker's line.
        block(root.path(), &index, &release, "Tasks/Work.md:6", true).unwrap();
        assert!(fs::read_to_string(root.path().join("Tasks/Work.md")).unwrap().contains("- [ ] Release\n"));
        // Two tasks with one ID are refused, naming both.
        fs::write(root.path().join("Twice.md"), format!("- [ ] Copy 🆔 {id}\n")).unwrap();
        let index = Vault::index(root.path(), None);
        let refused = task_with_id(root.path(), &index, &id).unwrap_err();
        assert!(refused.contains("Tasks/Work.md:6") && refused.contains("Twice.md:1"), "{refused}");
    }
}
