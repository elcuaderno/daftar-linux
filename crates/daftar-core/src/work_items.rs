//! Work items over the vault's tasks (`docs/specs/work-items.md`): the
//! epics, notes with `type: epic`, and the tasks that belong to each; the
//! `⛔` dependencies between tasks, which make one blocked and another
//! blocking; who a task waits for; and the Ready and Waiting lists. Worked
//! out once from an index, with the vault's statuses given, so a view and a
//! command read the same answer.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::config::ConfigFile;
use crate::day::Day;
use crate::note_parser::Wikilink;
use crate::properties::{PropertyEdit, PropertySheet, PropertyValue};
use crate::task_line::TaskIds;
use crate::task_status::{TaskCategory, TaskStatuses, TaskType};
use crate::tasks_query::QueryTask;
use crate::text::standard_compare;
use crate::vault::{NoteEntry, Vault, VaultIndex, VaultTask};

/// The `[work]` table of the vault's `.daftar.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkSettings {
    /// Where `tasks archive` moves closed work.
    pub archive_folder: String,
    /// A closed tree older than this many days is archived.
    pub archive_after_days: i64,
    /// The notes `tasks archive` reads: right in this folder.
    pub tasks_folder: String,
    /// An epic's statuses, in the board's order, in small letters.
    pub epic_statuses: Vec<String>,
    /// The statuses that close an epic: only those of `epic_statuses`.
    pub epic_closed: Vec<String>,
    /// The audit warns of a reason or a waiting field longer than this.
    pub reason_max: usize,
}

impl Default for WorkSettings {
    fn default() -> Self {
        let words = |list: &[&str]| list.iter().map(ToString::to_string).collect();
        WorkSettings {
            archive_folder: "Tasks/Archive".into(),
            archive_after_days: 90,
            tasks_folder: "Tasks".into(),
            epic_statuses: words(&["backlog", "planned", "active", "done", "dropped"]),
            epic_closed: words(&["done", "dropped"]),
            reason_max: 120,
        }
    }
}

impl WorkSettings {
    /// The settings in use, [file]: each key the vault leaves out, or
    /// writes with a value of the wrong type, is the default.
    pub fn of(file: &ConfigFile) -> WorkSettings {
        let mut settings = WorkSettings::default();
        let folder = |key: &str| file.string(key).map(|f| f.trim().trim_matches('/').to_string()).filter(|f| !f.is_empty());
        if let Some(folder) = folder("work.archive_folder") {
            settings.archive_folder = folder;
        }
        if let Some(folder) = folder("work.tasks_folder") {
            settings.tasks_folder = folder;
        }
        if let Some(days) = file.int("work.archive_after_days").filter(|days| *days >= 0) {
            settings.archive_after_days = days;
        }
        if let Some(max) = file.int("work.reason_max").filter(|max| *max > 0) {
            settings.reason_max = max as usize;
        }
        let words = |key: &str| {
            file.strings(key).map(|list| {
                let mut seen = Vec::new();
                for word in list.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()) {
                    if !seen.contains(&word) {
                        seen.push(word);
                    }
                }
                seen
            })
        };
        if let Some(statuses) = words("work.epic_statuses").filter(|list| !list.is_empty()) {
            settings.epic_statuses = statuses;
        }
        if let Some(closed) = words("work.epic_closed") {
            settings.epic_closed = closed;
        }
        let statuses = settings.epic_statuses.clone();
        settings.epic_closed.retain(|status| statuses.contains(status));
        settings
    }

    /// An epic's status as [written] in its note: one of `epic_statuses`,
    /// in any case, else the first of them.
    pub fn epic_status(&self, written: Option<&str>) -> String {
        let written = written.map_or_default(|w| w.trim().to_lowercase());
        self.epic_statuses.iter().find(|status| **status == written).unwrap_or(&self.epic_statuses[0]).clone()
    }

    pub fn closes(&self, status: &str) -> bool {
        self.epic_closed.iter().any(|closed| closed == status)
    }
}

/// A note whose front matter has `type: epic`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Epic {
    pub path: String,
    /// The note's name.
    pub name: String,
    /// One of `epic_statuses`.
    pub status: String,
    pub target: Option<Day>,
    /// Its `id` property, shown on the card and not checked.
    pub id: Option<String>,
    pub closed: bool,
}

impl Epic {
    /// The context it lives in: its folder's name, "" at the vault's top.
    pub fn context(&self) -> &str {
        self.path.rsplit('/').nth(1).unwrap_or_default()
    }

    /// Whether [note] is an epic: `type: epic`, the key and the value in any case.
    pub fn is_epic(note: &NoteEntry) -> bool {
        property(note, "type").is_some_and(|value| value.trim().eq_ignore_ascii_case("epic"))
    }

    /// [note] with its `status` set to [to], written as the properties form
    /// writes it: one line changes, keeping its key and its quotes, or a
    /// `status` line is added at the end of the front matter. Refused when
    /// the status on disk, read as [settings] read it, is not [from].
    pub fn moved(note: &str, from: &str, to: &str, settings: &WorkSettings) -> Result<String, String> {
        let form = PropertySheet::read(note);
        let sheet = form.sheet().ok_or("the front matter is one the properties form cannot write back as it is")?;
        let key = sheet.properties().iter().find(|p| p.key.trim().eq_ignore_ascii_case("status")).map(|p| p.key.clone());
        let written = key.as_deref().and_then(|key| sheet.value(key)).and_then(|value| value.items().into_iter().next());
        let now = settings.epic_status(written.as_deref());
        if now != from {
            return Err(format!("the epic's status is {now} now, not {from}"));
        }
        if now == to {
            return Ok(note.to_string());
        }
        let edit = match key {
            Some(key) => PropertyEdit::Set(key, PropertyValue::Text(to.to_string())),
            None => PropertyEdit::Add("status".into(), PropertyValue::Text(to.to_string())),
        };
        PropertySheet::edit(note, &edit)
    }
}

/// The first value of [note]'s property [key], the key in any case.
fn property<'a>(note: &'a NoteEntry, key: &str) -> Option<&'a str> {
    note.parsed
        .properties
        .iter()
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        .and_then(|(_, values)| values.first())
        .map(String::as_str)
}

/// The tasks of an epic, counted (`docs/specs/work-items.md`, 5.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub canceled: usize,
    pub open: usize,
    pub blocked: usize,
    pub waiting: usize,
}

impl Progress {
    /// Done and open: the cancelled ones are out of it.
    pub fn total(&self) -> usize {
        self.done + self.open
    }

    /// Done of the total; `None` when the total is 0.
    pub fn ratio(&self) -> Option<f64> {
        (self.total() > 0).then(|| self.done as f64 / self.total() as f64)
    }
}

/// An epic on the board, with its progress.
#[derive(Debug, Clone, PartialEq)]
pub struct EpicCard {
    pub epic: Epic,
    pub progress: Progress,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpicColumn {
    pub status: String,
    pub cards: Vec<EpicCard>,
}

impl EpicCard {
    /// The epic's panel's first line in the reader (`docs/specs/work-items.md`,
    /// 5.5): `Epic · active · 2/5 done · 1 blocked · 1 waiting · target
    /// 2026-12-20`, a part that is 0 or absent left out.
    pub fn summary(&self) -> String {
        let p = &self.progress;
        let mut parts = vec!["Epic".to_string(), self.epic.status.clone()];
        if p.total() > 0 {
            parts.push(format!("{}/{} done", p.done, p.total()));
        }
        if p.blocked > 0 {
            parts.push(format!("{} blocked", p.blocked));
        }
        if p.waiting > 0 {
            parts.push(format!("{} waiting", p.waiting));
        }
        if let Some(target) = self.epic.target {
            parts.push(format!("target {target}"));
        }
        parts.join(" · ")
    }
}

/// The Epics board: a column for each open status in the settings' order,
/// and the closed ones, which the board folds into one Closed column.
#[derive(Debug, Clone, PartialEq)]
pub struct EpicBoard {
    pub columns: Vec<EpicColumn>,
    pub closed: Vec<EpicColumn>,
}

/// The Ready list's tasks of one heading of one note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyGroup {
    pub path: String,
    pub heading: String,
    /// Indexes into `WorkItems::tasks`.
    pub tasks: Vec<usize>,
}

/// The Waiting list's tasks that wait on one person, team or company.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingGroup {
    /// The `waiting` value as shown, `Someone` for none.
    pub who: String,
    /// Indexes into `WorkItems::tasks`.
    pub tasks: Vec<usize>,
}

/// How much of a blocker's text a blocked task's row shows.
const BLOCKER_CHARS: usize = 40;

/// A heading that is one wikilink and nothing else.
static ONE_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[\[([^\[\]]+)\]\]$").unwrap());
static FIRST_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]]+)\]\]").unwrap());

/// The vault's tasks with what they mean together: epics, dependencies,
/// who each waits for.
#[derive(Debug, Clone)]
pub struct WorkItems {
    statuses: TaskStatuses,
    settings: WorkSettings,
    /// In the vault's order: by path, then line.
    tasks: Vec<VaultTask>,
    epics: BTreeMap<String, Epic>,
    /// The epic each task belongs to, by its path.
    epic_of: Vec<Option<String>>,
    /// Whether the task's own `[epic:: …]` names an epic note.
    field_resolves: Vec<bool>,
    /// The task each one is a sub-task of.
    parent: Vec<Option<usize>>,
    /// The line of the heading each one is under: two headings of the same
    /// text in a note are two places.
    heading: Vec<Option<usize>>,
    /// The tasks with each ID.
    by_id: HashMap<String, Vec<usize>>,
    /// Each task by its path and line.
    at: HashMap<(String, usize), usize>,
    /// The IDs some open task waits on.
    awaited: HashSet<String>,
    /// Each note's area, as a query sees it: its id, name and order.
    area_of: HashMap<String, (String, String, usize)>,
    /// The notes Ready, Waiting and the Epics board list, when a focus
    /// narrows them (`within`); the blocks, epics and progress still read
    /// every note, so a task blocked from another area stays blocked.
    shown: Option<HashSet<String>>,
}

impl WorkItems {
    /// The work of the notes of [index] that [keep] says are shown, read with
    /// the vault's [statuses] and [settings].
    pub fn new(index: &VaultIndex, statuses: &TaskStatuses, settings: &WorkSettings, keep: impl Fn(&str) -> bool) -> WorkItems {
        let mut paths: Vec<&String> = index.notes.keys().filter(|path| keep(path)).collect();
        paths.sort();
        let mut epics = BTreeMap::new();
        for path in &paths {
            let note = &index.notes[*path];
            if !Epic::is_epic(note) {
                continue;
            }
            let status = settings.epic_status(property(note, "status"));
            epics.insert(
                (*path).clone(),
                Epic {
                    path: (*path).clone(),
                    name: note.title(),
                    closed: settings.closes(&status),
                    status,
                    target: property(note, "target").and_then(|t| Day::parse(t.trim())),
                    id: property(note, "id").map(|id| id.trim().to_string()).filter(|id| !id.is_empty()),
                },
            );
        }
        let mut items = WorkItems {
            statuses: statuses.clone(),
            settings: settings.clone(),
            tasks: Vec::new(),
            epics,
            epic_of: Vec::new(),
            field_resolves: Vec::new(),
            parent: Vec::new(),
            heading: Vec::new(),
            by_id: HashMap::new(),
            at: HashMap::new(),
            awaited: HashSet::new(),
            area_of: HashMap::new(),
            shown: None,
        };
        for path in paths {
            let note = &index.notes[path];
            for task in &note.parsed.tasks {
                let i = items.tasks.len();
                let parent = task.parent.and_then(|line| items.at.get(&(path.clone(), line)).copied());
                let own = task.epic.as_deref().map(|field| items.epic_named(index, field, path));
                let epic = own
                    .clone()
                    .flatten()
                    .or_else(|| parent.and_then(|p| items.epic_of[p].clone()))
                    .or_else(|| items.heading_epic(index, note, task.line))
                    .or_else(|| items.epics.contains_key(path).then(|| path.clone()));
                items.field_resolves.push(own.is_none_or(|own| own.is_some()));
                items.epic_of.push(epic);
                items.parent.push(parent);
                items.heading.push(note.parsed.headings.iter().take_while(|h| h.line < task.line).last().map(|h| h.line));
                if let Some(id) = &task.id {
                    items.by_id.entry(id.clone()).or_default().push(i);
                }
                items.at.insert((path.clone(), task.line), i);
                items.tasks.push(VaultTask { path: path.clone(), task: task.clone() });
            }
        }
        let open: Vec<usize> = (0..items.tasks.len()).filter(|&i| items.is_open(i)).collect();
        items.awaited = open.iter().flat_map(|&i| items.tasks[i].task.depends_on.iter().cloned()).collect();
        items
    }

    /// The epic [field], an `[epic:: …]` value in the note [source], names:
    /// the note its first wikilink goes to, else the epic whose name or
    /// alias it is; none when that is no epic.
    fn epic_named(&self, index: &VaultIndex, field: &str, source: &str) -> Option<String> {
        if let Some(caps) = FIRST_LINK.captures(field) {
            let target = Wikilink::new(&caps[1]).target;
            return index.resolve(&target, source).filter(|path| self.epics.contains_key(path));
        }
        let name = field.trim().to_lowercase();
        self.epics.values().find(|epic| epic.name.to_lowercase() == name).map(|epic| epic.path.clone()).or_else(|| {
            let note = |epic: &&Epic| {
                index.notes.get(&epic.path).is_some_and(|n| n.parsed.aliases.iter().any(|a| a.trim().to_lowercase() == name))
            };
            self.epics.values().find(note).map(|epic| epic.path.clone())
        })
    }

    /// The epic of the nearest heading above [line] in [note], up through
    /// the headings it is under, that is one wikilink to an epic note.
    fn heading_epic(&self, index: &VaultIndex, note: &NoteEntry, line: usize) -> Option<String> {
        let mut level = usize::MAX;
        for heading in note.parsed.headings.iter().rev().filter(|h| h.line < line) {
            if heading.level >= level {
                continue;
            }
            level = heading.level;
            let Some(caps) = ONE_LINK.captures(heading.text.trim()) else { continue };
            let target = Wikilink::new(&caps[1]).target;
            if let Some(path) = index.resolve(&target, &note.path).filter(|path| self.epics.contains_key(path)) {
                return Some(path);
            }
        }
        None
    }

    pub fn settings(&self) -> &WorkSettings {
        &self.settings
    }

    pub fn statuses(&self) -> &TaskStatuses {
        &self.statuses
    }

    /// Every task, in the vault's order.
    pub fn tasks(&self) -> &[VaultTask] {
        &self.tasks
    }

    /// The epics, by path.
    pub fn epics(&self) -> &BTreeMap<String, Epic> {
        &self.epics
    }

    /// The task on [line] (from 0) of [path].
    pub fn find(&self, path: &str, line: usize) -> Option<usize> {
        self.at.get(&(path.to_string(), line)).copied()
    }

    /// The tasks whose `🆔` is [id].
    pub fn with_id(&self, id: &str) -> &[usize] {
        self.by_id.get(id).map_or(&[], Vec::as_slice)
    }

    /// Whether some task of the vault has the ID [id].
    pub fn has_id(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    pub fn kind(&self, i: usize) -> TaskType {
        self.statuses.kind(self.tasks[i].task.status)
    }

    pub fn is_open(&self, i: usize) -> bool {
        !self.kind(i).is_closed()
    }

    /// The open tasks [i] waits on, in the vault's order: none when it is closed.
    pub fn blockers(&self, i: usize) -> Vec<usize> {
        if !self.is_open(i) {
            return Vec::new();
        }
        let mut found: Vec<usize> =
            self.tasks[i].task.depends_on.iter().flat_map(|id| self.with_id(id)).copied().filter(|&b| self.is_open(b)).collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// What a blocked task's row says of what holds it (`docs/specs/work-items.md`,
    /// 4.1): `🔒` and its first open blocker's text, cut at 40 characters
    /// with `…`, and `+N` for the other open blockers; `None` when nothing
    /// holds it.
    pub fn blocked_mark(&self, i: usize) -> Option<String> {
        self.blocked_text(i).map(|text| format!("🔒 {text}"))
    }

    /// [blocked_mark] without its lock, which the reader's page draws
    /// itself (`blockedMark` in the Mac's `WorkItems.swift`).
    pub fn blocked_text(&self, i: usize) -> Option<String> {
        let blockers = self.blockers(i);
        let text = &self.tasks[*blockers.first()?].task.text;
        let cut = if text.chars().count() > BLOCKER_CHARS { "…" } else { "" };
        let mut mark = format!("{}{cut}", text.chars().take(BLOCKER_CHARS).collect::<String>());
        if blockers.len() > 1 {
            mark.push_str(&format!(" +{}", blockers.len() - 1));
        }
        Some(mark)
    }

    /// A new ID for a task of the note at [path] (`docs/specs/work-items.md`,
    /// 3.2): the note's `prefix`, drawn by [random] again until no task of
    /// [index] has it.
    pub fn new_id(index: &VaultIndex, path: &str, random: impl FnMut(usize) -> usize) -> String {
        let taken: HashSet<&str> = index.notes.values().flat_map(|note| note.parsed.tasks.iter().filter_map(|t| t.id.as_deref())).collect();
        let prefix = index.notes.get(path).and_then(|note| TaskIds::prefix(&note.parsed.properties));
        TaskIds::draw(prefix.as_deref(), |id| taken.contains(id), random)
    }

    /// Open, and waiting on an open task.
    pub fn is_blocked(&self, i: usize) -> bool {
        !self.blockers(i).is_empty()
    }

    /// Open, and an open task waits on it.
    pub fn is_blocking(&self, i: usize) -> bool {
        self.is_open(i) && self.tasks[i].task.id.as_ref().is_some_and(|id| self.awaited.contains(id))
    }

    /// The open tasks that wait on [i].
    pub fn blocked_by(&self, i: usize) -> Vec<usize> {
        let Some(id) = self.tasks[i].task.id.as_ref().filter(|_| self.is_open(i)) else { return Vec::new() };
        (0..self.tasks.len()).filter(|&t| self.is_open(t) && self.tasks[t].task.depends_on.contains(id)).collect()
    }

    /// The epic [i] belongs to.
    pub fn epic(&self, i: usize) -> Option<&Epic> {
        self.epic_of[i].as_ref().and_then(|path| self.epics.get(path))
    }

    /// Whether [i]'s own `[epic:: …]` field, when it has one, names an epic note.
    pub fn epic_field_resolves(&self, i: usize) -> bool {
        self.field_resolves[i]
    }

    /// The task [i] is a sub-task of.
    pub fn parent(&self, i: usize) -> Option<usize> {
        self.parent[i]
    }

    /// The tasks of the epic at [path], in the vault's order.
    pub fn epic_tasks(&self, path: &str) -> Vec<usize> {
        (0..self.tasks.len()).filter(|&i| self.epic_of[i].as_deref() == Some(path)).collect()
    }

    /// The epic at [path]'s tasks, counted.
    pub fn progress(&self, path: &str) -> Progress {
        let mut progress = Progress::default();
        for i in self.epic_tasks(path) {
            let status = self.statuses.status(self.tasks[i].task.status);
            match status.category {
                Some(TaskCategory::Completed) => progress.done += 1,
                Some(TaskCategory::Canceled) => progress.canceled += 1,
                _ if !status.kind.is_closed() => {
                    progress.open += 1;
                    if self.is_blocked(i) {
                        progress.blocked += 1;
                    }
                    if status.kind == TaskType::OnHold {
                        progress.waiting += 1;
                    }
                }
                _ => {}
            }
        }
        progress
    }

    /// The epics as a board: a column for each status in the settings'
    /// order, the closed ones apart. In a column the soonest target first,
    /// those with none after, then by name, then by path.
    pub fn board(&self) -> EpicBoard {
        let mut board = EpicBoard { columns: Vec::new(), closed: Vec::new() };
        for status in &self.settings.epic_statuses {
            let mut cards: Vec<EpicCard> = self
                .epics
                .values()
                .filter(|epic| epic.status == *status && self.is_shown(&epic.path))
                .map(|epic| EpicCard { epic: epic.clone(), progress: self.progress(&epic.path) })
                .collect();
            cards.sort_by(|a, b| {
                let target = |card: &EpicCard| card.epic.target.map_or((1, None), |day| (0, Some(day)));
                target(a)
                    .cmp(&target(b))
                    .then_with(|| standard_compare(&a.epic.name, &b.epic.name))
                    .then_with(|| a.epic.path.cmp(&b.epic.path))
            });
            let column = EpicColumn { status: status.clone(), cards };
            if self.settings.closes(status) {
                board.closed.push(column);
            } else {
                board.columns.push(column);
            }
        }
        board
    }

    /// The tasks to do now: open, not on hold, not blocked, and with no
    /// start or scheduled day after [today]. By note, then heading; in a
    /// heading by due day (none last), priority, then line.
    pub fn ready(&self, today: Day) -> Vec<ReadyGroup> {
        let due = |day: Option<&String>| day.and_then(|d| Day::parse(d)).is_none_or(|d| d <= today);
        let mut picked: Vec<usize> = (0..self.tasks.len())
            .filter(|&i| {
                let task = &self.tasks[i].task;
                self.is_open(i)
                    && self.is_shown(&self.tasks[i].path)
                    && self.kind(i) != TaskType::OnHold
                    && !self.is_blocked(i)
                    && due(task.start.as_ref())
                    && due(task.scheduled.as_ref())
            })
            .collect();
        picked.sort_by(|&a, &b| {
            let (x, y) = (&self.tasks[a], &self.tasks[b]);
            x.path.cmp(&y.path).then_with(|| self.heading[a].cmp(&self.heading[b])).then_with(|| {
                let day = |t: &VaultTask| t.task.due.clone().unwrap_or_else(|| "9999".into());
                day(x).cmp(&day(y)).then_with(|| rank(x).cmp(&rank(y))).then_with(|| x.task.line.cmp(&y.task.line))
            })
        });
        // By note, then a note's headings in the order they come in it.
        let mut groups: Vec<ReadyGroup> = Vec::new();
        let mut last: Option<(&str, Option<usize>)> = None;
        for i in picked {
            let task = &self.tasks[i];
            let place = (task.path.as_str(), self.heading[i]);
            match groups.last_mut() {
                Some(group) if last == Some(place) => group.tasks.push(i),
                _ => groups.push(ReadyGroup { path: task.path.clone(), heading: task.task.section.clone(), tasks: vec![i] }),
            }
            last = Some(place);
        }
        groups
    }

    /// The first day after [today] an open task that is not on hold starts
    /// or is scheduled (`🛫`, `⏳`): when Ready has its next task.
    pub fn next_start(&self, today: Day) -> Option<Day> {
        (0..self.tasks.len())
            .filter(|&i| self.is_open(i) && self.is_shown(&self.tasks[i].path) && self.kind(i) != TaskType::OnHold)
            .flat_map(|i| {
                let task = &self.tasks[i].task;
                [task.start.as_deref(), task.scheduled.as_deref()]
            })
            .filter_map(|day| day.and_then(Day::parse))
            .filter(|day| *day > today)
            .min()
    }

    /// The tasks waiting on someone: open, and on hold or with a `waiting`
    /// field. By who (in any case, a wikilink by its text), `Someone` for
    /// none and last; in a group the oldest `⏳` first, then by place.
    pub fn waiting(&self) -> Vec<WaitingGroup> {
        let mut groups: BTreeMap<String, WaitingGroup> = BTreeMap::new();
        for i in 0..self.tasks.len() {
            let task = &self.tasks[i].task;
            if !self.is_open(i) || !self.is_shown(&self.tasks[i].path) || (self.kind(i) != TaskType::OnHold && task.waiting.is_none()) {
                continue;
            }
            let who = task.waiting.as_deref().map(Self::waiting_name);
            // Someone sorts last, after every name.
            let key = who.as_ref().map_or_else(|| "\u{10ffff}".to_string(), |who| who.to_lowercase());
            groups
                .entry(key)
                .or_insert_with(|| WaitingGroup { who: who.unwrap_or_else(|| "Someone".into()), tasks: Vec::new() })
                .tasks
                .push(i);
        }
        let mut groups: Vec<WaitingGroup> = groups.into_values().collect();
        for group in &mut groups {
            group.tasks.sort_by(|&a, &b| {
                let day = |i: usize| self.tasks[i].task.scheduled.clone().unwrap_or_else(|| "9999".into());
                day(a).cmp(&day(b)).then(a.cmp(&b))
            });
        }
        groups
    }

    /// Who a `waiting` value names, as shown: a value that is one wikilink
    /// by its text (its alias, else its target), else the value as written.
    pub fn waiting_name(value: &str) -> String {
        match ONE_LINK.captures(value.trim()) {
            Some(caps) => {
                let link = Wikilink::new(&caps[1]);
                link.alias.unwrap_or_else(|| Vault::title(&link.target))
            }
            None => value.trim().to_string(),
        }
    }

    /// The same items, whose queries know each note's area (`area is`,
    /// `group by area`, `task.area`).
    #[must_use]
    pub fn with_areas(mut self, areas: &crate::areas::Areas, index: &VaultIndex) -> WorkItems {
        let jobs = crate::areas::JobNotes::of(index);
        let mut seen: HashSet<&str> = HashSet::new();
        for task in &self.tasks {
            if !seen.insert(task.path.as_str()) {
                continue;
            }
            if let Some(area) = areas.area_of_with(&task.path, &jobs) {
                let rank = areas.list().iter().position(|a| a.id == area.id).unwrap_or(0);
                self.area_of.insert(task.path.clone(), (area.id.clone(), area.name.clone(), rank));
            }
        }
        self
    }

    /// The same items, with Ready, Waiting, the next start and the Epics
    /// board narrowed to the notes [keep] says (a focus, `--area`): what
    /// blocks a task, an epic's progress and the queries still read every
    /// note the items were made from.
    #[must_use]
    pub fn within(mut self, keep: impl Fn(&str) -> bool) -> WorkItems {
        let shown = self.tasks.iter().map(|t| &t.path).chain(self.epics.keys()).filter(|path| keep(path)).cloned().collect();
        self.shown = Some(shown);
        self
    }

    fn is_shown(&self, path: &str) -> bool {
        self.shown.as_ref().is_none_or(|shown| shown.contains(path))
    }

    /// The id of the area of the note at [path], when `with_areas` gave the areas.
    pub fn area_id(&self, path: &str) -> Option<&str> {
        self.area_of.get(path).map(|(id, _, _)| id.as_str())
    }

    /// [i] as a query sees it, with its blocks and epic.
    pub fn query_task(&self, i: usize) -> QueryTask {
        let task = &self.tasks[i];
        let status = self.statuses.status(task.task.status);
        QueryTask {
            state: status.kind,
            symbol: status.symbol,
            status_name: status.name,
            category: status.category,
            blocked: self.is_blocked(i),
            blocking: self.is_blocking(i),
            epic: self.epic(i).map(|epic| epic.name.clone()),
            area: self.area_of.get(&task.path).cloned(),
            ..QueryTask::from(task)
        }
    }

    /// [task] as a query sees it: with its blocks and epic when it is one
    /// of these tasks.
    pub fn query_view(&self, task: &VaultTask) -> QueryTask {
        self.find(&task.path, task.task.line).map_or_else(|| QueryTask::from(task), |i| self.query_task(i))
    }
}

fn rank(task: &VaultTask) -> u8 {
    match task.task.priority.as_deref() {
        Some("🔺") => 0,
        Some("⏫") => 1,
        Some("🔼") => 2,
        Some("🔽") => 4,
        Some("⏬") => 5,
        _ => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OwnSettings, TaskLine, TasksQuery, VaultEdits};

    fn vault(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        root
    }

    /// The four statuses every vault has and `[w]`, on hold.
    fn statuses() -> TaskStatuses {
        let own =
            OwnSettings::new("[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n", None);
        TaskStatuses::from_settings(&own).unwrap()
    }

    fn items(root: &tempfile::TempDir) -> WorkItems {
        WorkItems::new(&Vault::index(root.path(), None), &statuses(), &WorkSettings::default(), |_| true)
    }

    fn named(items: &WorkItems, text: &str) -> usize {
        items.tasks().iter().position(|t| t.task.text == text).unwrap_or_else(|| panic!("no task {text}"))
    }

    fn texts(items: &WorkItems, list: &[usize]) -> Vec<String> {
        list.iter().map(|&i| items.tasks()[i].task.text.clone()).collect()
    }

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    #[test]
    fn the_settings_are_the_work_table() {
        assert_eq!(WorkSettings::of(&ConfigFile::new("")), WorkSettings::default());
        let file = ConfigFile::new(
            "[work]\narchive_folder = \"Old/\"\narchive_after_days = 30\nepic_statuses = [\"Idea\", \"doing\", \"shipped\"]\nepic_closed = [\"shipped\", \"gone\"]\nreason_max = \"long\"\n",
        );
        let settings = WorkSettings::of(&file);
        assert_eq!(settings.archive_folder, "Old");
        assert_eq!(settings.archive_after_days, 30);
        assert_eq!(settings.epic_statuses, ["idea", "doing", "shipped"]);
        // A closed status that is no status is left out; a value of the wrong type is the default.
        assert_eq!(settings.epic_closed, ["shipped"]);
        assert_eq!(settings.reason_max, 120);
        assert_eq!(settings.epic_status(Some(" Doing ")), "doing");
        assert_eq!(settings.epic_status(Some("later")), "idea");
    }

    #[test]
    fn blocked_and_blocking() {
        let note = "- [ ] A 🆔 a1\n- [ ] B ⛔ a1, zz\n- [x] C 🆔 c1\n- [ ] D ⛔ c1\n";
        let root = vault(&[("T.md", note)]);
        let work = items(&root);
        let (a, b, c, d) = (named(&work, "A"), named(&work, "B"), named(&work, "C"), named(&work, "D"));
        assert!(work.is_blocked(b) && work.blockers(b) == [a]);
        assert!(work.is_blocking(a) && work.blocked_by(a) == [b]);
        assert!(!work.is_blocked(d) && !work.is_blocking(c) && !work.is_blocked(a));
        // Ticking A lets B start.
        VaultEdits::apply("T.md", root.path(), |text| VaultEdits::toggle_task(text, 0, ' ', Some("A"), day("2026-12-01"))).unwrap();
        let work = items(&root);
        assert!(!work.is_blocked(named(&work, "B")) && !work.is_blocking(named(&work, "A")));
    }

    #[test]
    fn a_blocked_rows_mark_names_its_first_open_blocker() {
        let long = "Write the long migration plan for the staging cluster";
        let note = format!("- [ ] {long} 🆔 a1\n- [ ] B 🆔 b1\n- [ ] C ⛔ a1,b1\n- [ ] D ⛔ b1\n- [x] E 🆔 e1\n- [ ] F ⛔ e1\n");
        let root = vault(&[("T.md", &note)]);
        let work = items(&root);
        assert_eq!(work.blocked_mark(named(&work, "C")).as_deref(), Some("🔒 Write the long migration plan for the st… +1"));
        assert_eq!(work.blocked_mark(named(&work, "D")).as_deref(), Some("🔒 B"));
        assert_eq!(work.blocked_mark(named(&work, "F")), None);
        assert_eq!(work.blocked_text(named(&work, "D")).as_deref(), Some("B"));
        assert_eq!(work.blocked_text(named(&work, "F")), None);
    }

    #[test]
    fn a_new_id_is_drawn_until_no_task_has_it() {
        let root = vault(&[("T.md", "---\nprefix: \"HU!\"\n---\n- [ ] A 🆔 hu-2222\n"), ("U.md", "- [ ] B\n")]);
        let index = Vault::index(root.path(), None);
        // The first draw is taken: the second is used.
        let mut draws = [0, 0, 0, 0, 1, 1, 1, 1].into_iter();
        assert_eq!(WorkItems::new_id(&index, "T.md", |_| draws.next().unwrap()), "hu-3333");
        let id = WorkItems::new_id(&index, "U.md", crate::RandomNote::number);
        assert!(id.len() == 6 && id.chars().all(|c| TaskIds::ALPHABET.contains(c)), "{id}");
    }

    #[test]
    fn an_epics_summary_leaves_out_what_is_none() {
        let root = vault(&[
            ("E.md", "---\ntype: epic\nstatus: active\ntarget: 2026-12-20\n---\n- [x] a\n- [ ] b ⛔ c1\n- [w] c 🆔 c1\n"),
            ("Empty.md", "---\ntype: epic\n---\n"),
        ]);
        let board = items(&root).board();
        let card = |name: &str| board.columns.iter().flat_map(|c| c.cards.iter()).find(|c| c.epic.name == name).unwrap().summary();
        assert_eq!(card("E"), "Epic · active · 1/3 done · 1 blocked · 1 waiting · target 2026-12-20");
        assert_eq!(card("Empty"), "Epic · backlog");
    }

    #[test]
    fn the_epic_comes_from_field_parent_heading_or_note() {
        let tasks = "## [[E1]]\n\n- [ ] a\n    - [ ] b\n- [ ] c [epic:: [[E2]]]\n    - [ ] d\n\n## [[E1]] and more\n\n- [ ] e\n\n## [[NotAnEpic]]\n\n- [ ] f\n\n### Under it\n\n- [ ] g [epic:: E1]\n- [ ] h [epic:: NotAnEpic]\n";
        let root = vault(&[
            ("E1.md", "---\ntype: epic\n---\n# E1\n"),
            ("E2.md", "---\nType: \"Epic\"\n---\n# E2\n\n- [ ] inside\n"),
            ("NotAnEpic.md", "# Not\n"),
            ("Tasks/T.md", tasks),
        ]);
        let work = items(&root);
        let epic = |text: &str| work.epic(named(&work, text)).map(|e| e.name.clone());
        for (text, wanted) in [("a", "E1"), ("b", "E1"), ("c", "E2"), ("d", "E2"), ("inside", "E2"), ("g", "E1")] {
            assert_eq!(epic(text).as_deref(), Some(wanted), "{text}");
        }
        for text in ["e", "f", "h"] {
            assert_eq!(epic(text), None, "{text}");
        }
        assert!(!work.epic_field_resolves(named(&work, "h")) && work.epic_field_resolves(named(&work, "c")));
        assert_eq!(work.parent(named(&work, "b")), Some(named(&work, "a")));
        assert_eq!(work.parent(named(&work, "c")), None);
    }

    #[test]
    fn a_plain_list_item_ends_a_tasks_tree() {
        let note = "- [x] a\n- plain\n    - [ ] b\n- [ ] c\n    - plain under c\n        - [ ] d\n    words of c\n    - [ ] e\n\n## H\n\n    - [ ] f\n";
        let root = vault(&[("T.md", note)]);
        let work = items(&root);
        let parent = |text: &str| work.parent(named(&work, text)).map(|p| work.tasks()[p].task.text.clone());
        assert_eq!(parent("b"), None);
        assert_eq!(parent("d").as_deref(), Some("c"));
        assert_eq!(parent("e").as_deref(), Some("c"));
        // A heading ends every tree above it.
        assert_eq!(parent("f"), None);
    }

    #[test]
    fn an_epics_progress_leaves_canceled_out() {
        let note = "---\ntype: epic\nstatus: active\n---\n- [x] one\n- [x] two\n- [-] three\n- [ ] four\n- [w] five\n- [ ] six ⛔ g1\n";
        let root = vault(&[("E.md", note), ("Other.md", "- [ ] seven 🆔 g1\n"), ("Only.md", "---\ntype: epic\n---\n- [-] gone\n")]);
        let progress = items(&root).progress("E.md");
        assert_eq!(
            (progress.done, progress.canceled, progress.open, progress.total(), progress.waiting, progress.blocked),
            (2, 1, 3, 5, 1, 1)
        );
        assert_eq!(progress.ratio(), Some(0.4));
        let only = items(&root).progress("Only.md");
        assert_eq!((only.total(), only.ratio()), (0, None));
    }

    #[test]
    fn the_epics_board_has_a_column_per_status() {
        let root = vault(&[
            ("Ctx/Later.md", "---\ntype: epic\nstatus: active\n---\n"),
            ("Ctx/Soon.md", "---\ntype: epic\nstatus: active\ntarget: 2026-12-20\nid: EP-1\n---\n"),
            ("Ctx/Odd.md", "---\ntype: epic\nstatus: Shipped\n---\n"),
            ("Ctx/Over.md", "---\ntype: epic\nstatus: done\n---\n"),
        ]);
        let board = items(&root).board();
        assert_eq!(board.columns.iter().map(|c| c.status.as_str()).collect::<Vec<_>>(), ["backlog", "planned", "active"]);
        assert_eq!(board.closed.iter().map(|c| c.status.as_str()).collect::<Vec<_>>(), ["done", "dropped"]);
        let names = |column: &EpicColumn| column.cards.iter().map(|c| c.epic.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&board.columns[2]), ["Soon", "Later"]);
        assert_eq!(names(&board.columns[0]), ["Odd"]);
        assert_eq!(names(&board.closed[0]), ["Over"]);
        let soon = &board.columns[2].cards[0].epic;
        assert_eq!((soon.context(), soon.id.as_deref(), soon.target), ("Ctx", Some("EP-1"), Some(day("2026-12-20"))));
        assert!(board.closed[0].cards[0].epic.closed);
    }

    #[test]
    fn a_move_writes_only_the_status_line() {
        let settings = WorkSettings::default();
        let note = "---\ntype: epic\nstatus: \"active\"\n---\n# E\nstatus: active\n";
        let moved = Epic::moved(note, "active", "done", &settings).unwrap();
        assert_eq!(moved, "---\ntype: epic\nstatus: \"done\"\n---\n# E\nstatus: active\n");
        assert!(Epic::moved(&moved, "active", "planned", &settings).is_err());
        assert_eq!(
            Epic::moved("---\ntype: epic\n---\n", "backlog", "planned", &settings).unwrap(),
            "---\ntype: epic\nstatus: planned\n---\n"
        );
        assert_eq!(Epic::moved(note, "active", "active", &settings).unwrap(), note);
    }

    #[test]
    fn ready_keeps_two_headings_of_one_text_apart() {
        let note = "## Bayat\n\n### Todo\n\n- [ ] a 📅 2026-12-10\n\n## Huma\n\n### Todo\n\n- [ ] b 📅 2026-12-02\n";
        let root = vault(&[("T.md", note)]);
        let work = items(&root);
        let groups: Vec<(String, Vec<String>)> =
            work.ready(day("2026-12-01")).iter().map(|g| (g.heading.clone(), texts(&work, &g.tasks))).collect();
        assert_eq!(groups, [("Todo".to_string(), vec!["a".to_string()]), ("Todo".to_string(), vec!["b".to_string()])]);
    }

    #[test]
    fn ready_and_waiting() {
        let note = "- [ ] a\n- [ ] b ⏳ 2026-12-02\n- [ ] c 🛫 2026-11-30\n- [w] d\n- [ ] e [waiting:: Arian]\n- [ ] f ⛔ g1\n- [ ] g 🆔 g1\n- [w] h [waiting:: [[People/arian|Arian]]] ⏳ 2026-11-01\n- [x] i [waiting:: Arian]\n";
        let root = vault(&[("T.md", note)]);
        let work = items(&root);
        let ready = work.ready(day("2026-12-01"));
        assert_eq!(ready.len(), 1);
        assert_eq!(texts(&work, &ready[0].tasks), ["a", "c", "e", "g"]);
        let waiting = work.waiting();
        let groups: Vec<(String, Vec<String>)> = waiting.iter().map(|g| (g.who.clone(), texts(&work, &g.tasks))).collect();
        assert_eq!(groups, [("Arian".to_string(), vec!["h".to_string(), "e".to_string()]), ("Someone".to_string(), vec!["d".to_string()])]);
        assert_eq!(WorkItems::waiting_name("[[Teams/Infra]]"), "Infra");
    }

    #[test]
    fn queries_for_the_new_fields() {
        let root = vault(&[
            ("Seven.md", "- [ ] A 🆔 a1\n- [ ] B ⛔ a1, zz\n- [x] C 🆔 c1\n- [ ] D ⛔ c1\n"),
            ("E1.md", "---\ntype: epic\n---\n"),
            ("E2.md", "---\ntype: epic\n---\n"),
            ("Tasks/T.md", "## [[E1]]\n\n- [ ] a\n    - [ ] b\n- [ ] c [epic:: [[E2]]]\n    - [ ] d\n\n## [[E1]] and more\n\n- [ ] e\n"),
            (
                "Thirteen.md",
                "- [ ] a\n- [ ] b ⏳ 2026-12-02\n- [ ] c 🛫 2026-11-30\n- [w] d\n- [ ] e [waiting:: Arian]\n- [ ] f ⛔ g1\n- [ ] g 🆔 g1\n",
            ),
        ]);
        let work = items(&root);
        let run = |source: &str, path: Option<&str>| -> Vec<String> {
            let query = TasksQuery::parse(source, None);
            assert!(query.not_understood.is_empty(), "{:?}", query.not_understood);
            let tasks: Vec<VaultTask> = work.tasks().iter().filter(|t| path.is_none_or(|p| t.path == p)).cloned().collect();
            query.run(tasks, day("2026-12-01"), |t| work.query_view(t)).into_iter().map(|t| t.task.text).collect()
        };
        let set = |mut list: Vec<String>| {
            list.sort();
            list
        };
        assert_eq!(set(run("is blocked", None)), ["B", "f"]);
        assert_eq!(set(run("has id", None)), ["A", "C", "g"]);
        assert_eq!(set(run("is blocking", None)), ["A", "g"]);
        assert_eq!(run("waiting includes arian", None), ["e"]);
        assert_eq!(set(run("epic includes E1", None)), ["a", "b"]);
        assert_eq!(set(run("status.category is started", None)), ["d"]);
        assert_eq!(set(run("status.type is on_hold", None)), ["d"]);
        assert_eq!(set(run("id is A1\nnot done", None)), ["A"]);
        assert_eq!(set(run("has waiting", None)), ["e"]);
        assert_eq!(set(run("filter by function task.isBlocked && task.dependsOn.includes('zz')", None)), ["B"]);
        assert_eq!(set(run("filter by function task.epic === 'E2'", None)), ["c", "d"]);
        assert_eq!(set(run("filter by function task.status.category === 'completed'", None)), ["C"]);
        let query = TasksQuery::parse("group by epic", None);
        let mut groups: Vec<String> = work.tasks().iter().map(|t| query.groups(&work.query_view(t))[0].clone()).collect();
        groups.sort();
        groups.dedup();
        assert_eq!(groups, ["E1", "E2", "No epic"]);
        let waiting = TasksQuery::parse("group by waiting", None);
        let thirteen: Vec<String> =
            work.tasks().iter().filter(|t| t.path == "Thirteen.md").map(|t| waiting.groups(&work.query_view(t))[0].clone()).collect();
        assert!(thirteen.contains(&"Arian".to_string()) && thirteen.contains(&"Someone".to_string()));
    }

    /// Made-up task lines, from pieces put together by a fixed sequence:
    /// reading them, the epic, blocked, and writing a field or a
    /// dependency never fail, and a write changes its line alone.
    #[test]
    fn made_up_task_lines_never_fail() {
        const PIECES: [&str; 24] = [
            "- [ ] ",
            "    - [w] ",
            "> - [x] ",
            "a",
            "[[E]]",
            "[epic:: ",
            "[waiting:: ",
            "[reason:: ",
            "]",
            "]]",
            "[",
            "⛔ ",
            "🆔 ",
            "a1",
            ",",
            " ",
            "📅 2026-12-0",
            "1",
            "🔁 every week",
            "::",
            "é",
            "^b",
            "\t",
            "[epic:: [[E]]]",
        ];
        let mut seed: u64 = 7;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut lines = Vec::new();
        for _ in 0..600 {
            let count = 1 + next(10);
            lines.push((0..count).map(|_| PIECES[next(PIECES.len())]).collect::<String>());
        }
        for raw in &lines {
            let _ = TaskLine::parse(raw, 0, "");
            for change in [
                TaskLine::with_dependency(raw, "a1"),
                TaskLine::without_dependency(raw, "a1"),
                TaskLine::with_id(raw, "hu-2345"),
                TaskLine::with_status_waiting(raw, '/', None, Some("x ] y"), "2026-12-01").and_then(|l| l.last().cloned()),
                TaskLine::fields(raw).and_then(|mut f| {
                    f.epic = Some("[[E".into());
                    TaskLine::edited(raw, &f)
                }),
            ]
            .into_iter()
            .flatten()
            {
                assert!(!change.contains('\n'), "{raw:?} became {change:?}");
            }
            let text = format!("# H\n{raw}\n- [ ] after\n");
            if let Ok(after) = VaultEdits::edit_line(&text, 1, raw, |r| TaskLine::with_dependency(r, "zz")) {
                let (before, after): (Vec<&str>, Vec<&str>) = (text.split('\n').collect(), after.split('\n').collect());
                assert_eq!(before.len(), after.len());
                assert!(before.iter().zip(&after).enumerate().all(|(i, (b, a))| i == 1 || b == a));
            }
        }
        let note: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let root = vault(&[("E.md", "---\ntype: epic\n---\n"), ("T.md", &note)]);
        let work = items(&root);
        for i in 0..work.tasks().len() {
            let _ = (work.epic(i), work.is_blocked(i), work.is_blocking(i), work.query_task(i));
        }
        let _ = (work.ready(day("2026-12-01")), work.waiting(), work.board());
    }

    /// docs/specs/redesign.md, section 6.2: a focus narrows what Ready,
    /// Waiting and the Epics board list, not what blocks a task, so a task
    /// waiting on one of another area is not ready under the focus.
    #[test]
    fn a_focus_narrows_the_lists_but_not_the_blocks() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("Tasks")).unwrap();
        std::fs::create_dir_all(root.path().join("Epics")).unwrap();
        std::fs::write(root.path().join("Tasks/HatchUp.md"), "- [ ] blocked ⛔ x1\n- [ ] free\n- [ ] w [waiting:: Arian]\n").unwrap();
        std::fs::write(root.path().join("Tasks/Personal.md"), "- [ ] blocker 🆔 x1\n- [ ] q [waiting:: Bob] [epic:: [[Launch]]]\n")
            .unwrap();
        std::fs::write(root.path().join("Epics/Launch.md"), "---\ntype: epic\nstatus: active\n---\n").unwrap();
        let index = Vault::index(root.path(), None);
        let all = WorkItems::new(&index, &TaskStatuses::default(), &WorkSettings::default(), |_| true);
        let focused = all.clone().within(|path| path == "Tasks/HatchUp.md");
        let today = Day::parse("2026-12-01").unwrap();
        let ready: Vec<&str> =
            focused.ready(today).iter().flat_map(|g| g.tasks.iter()).map(|&i| focused.tasks()[i].task.text.as_str()).collect();
        assert_eq!(ready, ["free", "w"]);
        let waiting: Vec<String> = focused.waiting().into_iter().map(|g| g.who).collect();
        assert_eq!(waiting, ["Arian"]);
        assert!(focused.board().columns.iter().all(|c| c.cards.is_empty()));
        let launch = all.board().columns.iter().flat_map(|c| c.cards.clone()).find(|c| c.epic.name == "Launch").unwrap();
        assert_eq!(launch.progress.open, 1);
        // Made over the area's notes alone, the blocker would be lost.
        let alone = WorkItems::new(&index, &TaskStatuses::default(), &WorkSettings::default(), |path| path == "Tasks/HatchUp.md");
        assert_eq!(alone.ready(today).iter().map(|g| g.tasks.len()).sum::<usize>(), 3);
    }

    /// docs/specs/redesign.md, section 16.2: a query reads a task's area.
    #[test]
    fn the_query_knows_areas() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("Tasks")).unwrap();
        for (name, text) in [("HatchUp", "- [ ] h\n"), ("Personal", "- [ ] p\n"), ("Teaching", "- [ ] t\n")] {
            std::fs::write(root.path().join(format!("Tasks/{name}.md")), text).unwrap();
        }
        let index = Vault::index(root.path(), None);
        let areas = crate::areas::Areas::of(crate::areas::tests::VAULT_AREAS);
        let work = WorkItems::new(&index, &TaskStatuses::default(), &WorkSettings::default(), |_| true).with_areas(&areas, &index);
        let run = |source: &str| -> Vec<String> {
            let query = TasksQuery::parse(source, None);
            assert!(query.not_understood.is_empty(), "{source}");
            query
                .run(work.tasks().to_vec(), Day::parse("2026-12-01").unwrap(), |t| work.query_view(t))
                .into_iter()
                .map(|t| t.task.text)
                .collect()
        };
        assert_eq!(run("area is hatchup"), ["h"]);
        assert_eq!(run("area is not none"), ["h", "p"]);
        assert_eq!(run("area is Personal"), ["p"]);
        assert_eq!(run("filter by function task.area === 'hatchup'"), ["h"]);
        let query = TasksQuery::parse("group by area", None);
        let groups: Vec<String> = query
            .run(work.tasks().to_vec(), Day::parse("2026-12-01").unwrap(), |t| work.query_view(t))
            .iter()
            .map(|t| query.groups(&work.query_view(t))[0].clone())
            .collect();
        assert_eq!(groups, ["HatchUp", "Personal", "No area"]);
    }
}
