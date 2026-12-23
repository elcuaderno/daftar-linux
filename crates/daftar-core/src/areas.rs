//! The areas of a vault: one per client, the job search and personal life,
//! each a table `[areas.<id>]` of the vault's `.daftar.toml` that names its
//! task notes and its folders (`docs/specs/redesign.md`, section 2). An area
//! is never written into a note: a note's area is found from its path, and
//! for the job search from the `job_stage` property the index has read.
//!
//! The focus (section 6) is one area, or No area, or nothing: a [Scope]
//! the app keeps per window, never in the vault.
//!
//! An area also names the meetings that are its (`calendars`, `organizers`,
//! `titles`) and the hours its work may take (`hours`, `days`), as
//! `docs/specs/day-planning.md` adds in its sections 1 and 2.

use std::collections::{BTreeSet, HashMap};

use chrono::Datelike;

use crate::calendar_week::Meeting;
use crate::config::{ConfigFile, Value};
use crate::day::Day;
use crate::job_search::JobKeys;
use crate::task_status::{TaskStatuses, TaskType};
use crate::vault::{Vault, VaultIndex, VaultTask};

/// The colours an area may have, each the app's own accent of that name.
pub const COLORS: [&str; 9] = ["red", "orange", "yellow", "green", "aqua", "blue", "purple", "pink", "grey"];

/// The pictures that are a folder's logo, in the order they are looked for.
const LOGOS: [&str; 5] = ["logo.svg", "logo.png", "logo.webp", "logo.jpg", "logo.jpeg"];

/// One `[areas.<id>]` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub id: String,
    /// Shown everywhere; the id when the table names none.
    pub name: String,
    /// Task notes, by vault path with `.md`, compared case-insensitively.
    pub tasks: Vec<String>,
    /// Folders, with no `/` at either end.
    pub folders: Vec<String>,
    /// The job search's notes belong to it.
    pub jobs: bool,
    /// A Lucide icon name.
    pub icon: Option<String>,
    /// One of [COLORS].
    pub color: String,
    pub order: i64,
    /// Calendars, as a week note names them, trimmed (`day-planning.md` §1.1).
    pub calendars: Vec<String>,
    /// Addresses and domains of a meeting's organiser, trimmed.
    pub organizers: Vec<String>,
    /// Words a meeting's title contains, trimmed, none empty.
    pub titles: Vec<String>,
    /// Its working hours, in minutes of the day, joined and in order
    /// (`day-planning.md` §2.1); empty when it has none of its own.
    pub hours: Vec<(u32, u32)>,
    /// The days its hours hold, Monday first.
    pub days: [bool; 7],
    /// The calendar its planned tasks are blocked in, on the phone (§4.1).
    pub block_calendar: Option<String>,
}

/// The days an area's hours hold when it names none: Monday to Friday.
const WEEKDAYS: [bool; 7] = [true, true, true, true, true, false, false];

/// The days as notification rules write them (`more-vault-settings.md` §5).
const DAY_NAMES: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// A range of hours, `HH:MM-HH:MM`, in minutes: the start before the end,
/// within 00:00–24:00; none when it does not fit.
pub fn hours_range(text: &str) -> Option<(u32, u32)> {
    let (start, end) = text.trim().split_once('-')?;
    let minutes = |time: &str| {
        let time = time.trim();
        if time == "24:00" {
            return Some(24 * 60);
        }
        crate::settings::is_time(time).then(|| time[..2].parse::<u32>().unwrap_or(0) * 60 + time[3..].parse::<u32>().unwrap_or(0))
    };
    let (start, end) = (minutes(start)?, minutes(end)?);
    (start < end).then_some((start, end))
}

/// [ranges] joined where they overlap or touch, in order.
pub fn joined(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    let mut joined: Vec<(u32, u32)> = Vec::new();
    for (start, end) in ranges {
        match joined.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => joined.push((start, end)),
        }
    }
    joined
}

impl Area {
    /// Its hours on [day]: none when its `days` do not hold the day, or it has no hours.
    pub fn hours_on(&self, day: Day) -> &[(u32, u32)] {
        if self.days[day.date().weekday().num_days_from_monday() as usize] { &self.hours } else { &[] }
    }

    /// Whether it gives a meeting an area by [name], one of its calendars.
    fn names_calendar(&self, name: &str) -> bool {
        self.calendars.iter().any(|calendar| calendar.eq_ignore_ascii_case(name.trim()))
    }

    fn holds_task_note(&self, path: &str) -> bool {
        self.tasks.iter().any(|note| note.eq_ignore_ascii_case(path))
    }

    /// The logo of its first folder that has one, for its badge.
    pub fn logo(&self, index: &VaultIndex) -> Option<String> {
        self.folders.iter().find_map(|folder| {
            LOGOS.iter().find_map(|logo| {
                let wanted = format!("{folder}/{logo}").to_lowercase();
                index.files.iter().find(|file| file.to_lowercase() == wanted).cloned()
            })
        })
    }
}

/// An area, or No area: what a focus, `--area` and `area is` name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Scope {
    Area(String),
    NoArea,
}

impl Scope {
    /// The id the CLI, the MCP server and the state file write: the area's, or `none`.
    pub fn id(&self) -> &str {
        match self {
            Scope::Area(id) => id,
            Scope::NoArea => "none",
        }
    }

    /// Whether a note of [area] (`None` for No area) is in this scope.
    pub fn holds(&self, area: Option<&str>) -> bool {
        match self {
            Scope::Area(id) => area == Some(id.as_str()),
            Scope::NoArea => area.is_none(),
        }
    }
}

/// What `daftar-cli doctor` says of the areas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AreaProblem {
    /// A table whose id is not `a–z`, `0–9`, `-` and `_`.
    BadId(String),
    /// A table none of `tasks`, `folders`, `jobs`, `calendars`, `organizers`
    /// and `titles` gives anything.
    Empty(String),
    MissingNote {
        area: String,
        path: String,
    },
    MissingFolder {
        area: String,
        path: String,
    },
    /// A task note two areas list: the first by order has it.
    Shared {
        path: String,
        first: String,
        second: String,
    },
}

impl std::fmt::Display for AreaProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AreaProblem::BadId(id) => write!(f, "area \"{id}\": an id has only a-z, 0-9, - and _, so the table is ignored"),
            AreaProblem::Empty(id) => write!(f, "area {id}: nothing in it"),
            AreaProblem::MissingNote { area, path } => write!(f, "area {area}: no note {path}"),
            AreaProblem::MissingFolder { area, path } => write!(f, "area {area}: no folder {path}"),
            AreaProblem::Shared { path, first, second } => {
                write!(f, "area {second}: {path} is in area {first} too, which comes first and has it")
            }
        }
    }
}

/// The vault's areas, by order, then name, then id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Areas {
    list: Vec<Area>,
    /// The tables that are no area: a bad id, or nothing in them.
    ignored: Vec<AreaProblem>,
}

fn valid_id(id: &str) -> bool {
    id.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

impl Areas {
    /// The areas of [vault], the text of `.daftar.toml`: its shared section
    /// only, so a table under `[linux]`, `[macos]` or `[android]` is no area.
    pub fn of(vault: &str) -> Areas {
        let mut tables: Vec<(String, HashMap<String, Value>)> = Vec::new();
        for (key, value) in ConfigFile::new(vault).keys() {
            let Some(rest) = key.strip_prefix("areas.") else { continue };
            let Some(dot) = crate::config::last_dot(rest) else { continue };
            let (id, name) = (crate::config::unquoted(&rest[..dot]).to_string(), rest[dot + 1..].trim().to_string());
            let at = if let Some(at) = tables.iter().position(|(t, _)| *t == id) {
                at
            } else {
                tables.push((id, HashMap::new()));
                tables.len() - 1
            };
            if let Some(value) = value {
                tables[at].1.entry(name).or_insert(value);
            }
        }
        let mut areas = Areas::default();
        for (id, keys) in tables {
            if !valid_id(&id) {
                areas.ignored.push(AreaProblem::BadId(id));
                continue;
            }
            let text = |key: &str| match keys.get(key) {
                Some(Value::String(text)) => Some(text.trim().to_string()),
                _ => None,
            };
            let list = |key: &str| match keys.get(key) {
                Some(Value::Strings(list)) => list.clone(),
                _ => Vec::new(),
            };
            let tasks: Vec<String> = list("tasks").into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
            let mut folders: Vec<String> = Vec::new();
            for folder in list("folders") {
                let folder = folder.trim().trim_matches('/').to_string();
                if !folder.is_empty() && !folders.contains(&folder) {
                    folders.push(folder);
                }
            }
            let jobs = matches!(keys.get("jobs"), Some(Value::Bool(true)));
            let words =
                |key: &str| -> Vec<String> { list(key).into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect() };
            let (calendars, organizers, titles) = (words("calendars"), words("organizers"), words("titles"));
            if tasks.is_empty() && folders.is_empty() && !jobs && calendars.is_empty() && organizers.is_empty() && titles.is_empty() {
                areas.ignored.push(AreaProblem::Empty(id));
                continue;
            }
            let color = text("color").map(|c| c.to_lowercase()).filter(|c| COLORS.contains(&c.as_str())).unwrap_or_else(|| "grey".into());
            let order = match keys.get("order") {
                Some(Value::Int(n)) if (-1000..=1000).contains(n) => *n,
                _ => 0,
            };
            let hours = joined(list("hours").iter().filter_map(|range| hours_range(range)).collect());
            let mut days = [false; 7];
            for word in list("days") {
                if let Some(at) = DAY_NAMES.iter().position(|d| d.eq_ignore_ascii_case(word.trim())) {
                    days[at] = true;
                }
            }
            if !days.contains(&true) {
                days = WEEKDAYS;
            }
            areas.list.push(Area {
                name: text("name").filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone()),
                id,
                tasks,
                folders,
                jobs,
                icon: text("icon").filter(|i| !i.is_empty()),
                color,
                order,
                calendars,
                organizers,
                titles,
                hours,
                days,
                block_calendar: text("block_calendar").filter(|c| !c.is_empty()),
            });
        }
        areas.list.sort_by(|a, b| {
            a.order.cmp(&b.order).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then_with(|| a.id.cmp(&b.id))
        });
        areas
    }

    /// The areas of the vault at [root], read from its `.daftar.toml`; none when it has none.
    /// In a vault with an agent's scope on it, an area names only the notes
    /// and folders the scope shows, and one with none of them is left out.
    pub fn in_vault(root: &std::path::Path) -> Areas {
        let mut areas = std::fs::read_to_string(root.join(".daftar.toml")).map_or_else(|_| Areas::default(), |text| Areas::of(&text));
        let confines = crate::Confines::of(root);
        if confines.any() {
            for area in &mut areas.list {
                area.tasks.retain(|path| confines.hold(path));
                area.folders.retain(|path| confines.show_folder(path));
            }
            areas.list.retain(|area| !area.tasks.is_empty() || !area.folders.is_empty());
        }
        areas
    }

    pub fn list(&self) -> &[Area] {
        &self.list
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&Area> {
        self.list.iter().find(|a| a.id == id)
    }

    /// The ids, by order.
    pub fn ids(&self) -> Vec<String> {
        self.list.iter().map(|a| a.id.clone()).collect()
    }

    /// The name of [scope]: the area's, or `No area`.
    pub fn name_of(&self, scope: &Scope) -> String {
        match scope {
            Scope::Area(id) => self.get(id).map_or_else(|| id.clone(), |a| a.name.clone()),
            Scope::NoArea => "No area".into(),
        }
    }

    /// The scope a person typed: an area's id or name, in any case, or
    /// `none`; else the words that say there is none, which the CLI and
    /// the MCP server print as they are.
    pub fn scope(&self, typed: &str) -> Result<Scope, String> {
        if self.is_empty() {
            return Err("the vault has no [areas]".into());
        }
        let typed = typed.trim();
        if typed.eq_ignore_ascii_case("none") || typed.eq_ignore_ascii_case("no area") {
            return Ok(Scope::NoArea);
        }
        let lower = typed.to_lowercase();
        self.list
            .iter()
            .find(|a| a.id == lower)
            .or_else(|| self.list.iter().find(|a| a.name.to_lowercase() == lower))
            .map(|a| Scope::Area(a.id.clone()))
            .ok_or_else(|| {
                let mut ids = self.ids();
                ids.push("none".into());
                format!("no area \"{typed}\": {}", ids.join(", "))
            })
    }

    /// A focus kept from before, by id: dropped when the vault no longer has it.
    pub fn kept(&self, id: &str) -> Option<Scope> {
        if self.is_empty() {
            return None;
        }
        match id {
            "none" => Some(Scope::NoArea),
            id => self.get(id).map(|a| Scope::Area(a.id.clone())),
        }
    }

    /// The area a meeting belongs to (`day-planning.md` §1.2): the first
    /// whose `titles` its title holds, else the one whose `organizers` name
    /// its organiser (an address before a domain), else the first that
    /// names one of its calendars; `None` is No area. A busy-only meeting
    /// matches by its calendar only.
    pub fn meeting_area(&self, meeting: &Meeting) -> Option<&Area> {
        if !meeting.busy_only {
            let title = meeting.title.to_lowercase();
            if let Some(area) = self.list.iter().find(|a| a.titles.iter().any(|t| title.contains(&t.to_lowercase()))) {
                return Some(area);
            }
            let organizer = meeting.organizer.as_deref().map(|o| o.trim().to_lowercase()).filter(|o| o.contains('@'));
            if let Some(organizer) = organizer {
                let addressed =
                    self.list.iter().find(|a| a.organizers.iter().any(|o| o.contains('@') && o.eq_ignore_ascii_case(&organizer)));
                if let Some(area) = addressed {
                    return Some(area);
                }
                let domain = organizer.rsplit_once('@').map_or("", |(_, domain)| domain);
                let under = |name: &String| {
                    let name = name.trim_start_matches('.').to_lowercase();
                    !name.contains('@') && (domain == name || domain.ends_with(&format!(".{name}")))
                };
                if let Some(area) = self.list.iter().find(|a| a.organizers.iter().any(under)) {
                    return Some(area);
                }
            }
        }
        self.list.iter().find(|a| meeting.calendars.iter().any(|c| a.names_calendar(c)))
    }

    /// Whether some area has hours of its own: then the working day is theirs.
    pub fn have_hours(&self) -> bool {
        self.list.iter().any(|a| !a.hours.is_empty())
    }

    /// The working day of [day] (`day-planning.md` §2.2): the hours of every
    /// area whose `days` hold it, joined, when some area has hours; else
    /// [working], `calendar.working_day`. Empty is a day with no working day.
    pub fn working_day(&self, day: Day, working: (u32, u32)) -> Vec<(u32, u32)> {
        if !self.have_hours() {
            return vec![working];
        }
        joined(self.list.iter().flat_map(|a| a.hours_on(day).iter().copied()).collect())
    }

    /// The area a note at [path] belongs to (section 2.2), the index giving
    /// the job search's notes; `None` is No area.
    pub fn area_of(&self, path: &str, index: &VaultIndex) -> Option<&Area> {
        self.area_of_with(path, &JobNotes::of(index))
    }

    /// As `area_of`, with the job search's notes found once for many paths.
    pub fn area_of_with(&self, path: &str, jobs: &JobNotes) -> Option<&Area> {
        if let Some(area) = self.list.iter().find(|a| a.holds_task_note(path)) {
            return Some(area);
        }
        let mut best: Option<(&Area, usize)> = None;
        for area in &self.list {
            for folder in &area.folders {
                if path.starts_with(folder.as_str())
                    && path[folder.len()..].starts_with('/')
                    && best.is_none_or(|(_, len)| folder.len() > len)
                {
                    best = Some((area, folder.len()));
                }
            }
        }
        if let Some((area, _)) = best {
            return Some(area);
        }
        let jobs_area = self.list.iter().find(|a| a.jobs)?;
        jobs.holds(path).then_some(jobs_area)
    }

    /// The area of a file that is no note (a picture, a `.base`): by its folder only.
    pub fn area_of_file(&self, path: &str, jobs: &JobNotes) -> Option<&Area> {
        if Vault::is_note(path) {
            return self.area_of_with(path, jobs);
        }
        let mut best: Option<(&Area, usize)> = None;
        for area in &self.list {
            for folder in &area.folders {
                if path.starts_with(folder.as_str())
                    && path[folder.len()..].starts_with('/')
                    && best.is_none_or(|(_, len)| folder.len() > len)
                {
                    best = Some((area, folder.len()));
                }
            }
        }
        best.map(|(area, _)| area)
    }

    /// Every file of [index] in [scope]: what `--area` keeps.
    pub fn files_in(&self, scope: &Scope, index: &VaultIndex) -> std::collections::HashSet<String> {
        let jobs = JobNotes::of(index);
        index.files.iter().filter(|path| scope.holds(self.area_of_file(path, &jobs).map(|a| a.id.as_str()))).cloned().collect()
    }

    /// What the file tree shows under a focus on [scope] (section 6.2):
    /// the files in it, and the empty folders inside the area's folders,
    /// so the area's folders show whole; the folders on the way to them
    /// come with the files. For No area, the empty folders in no area's
    /// folder.
    pub fn tree_within(
        &self,
        scope: &Scope,
        files: &BTreeSet<String>,
        empty_folders: &BTreeSet<String>,
        jobs: &JobNotes,
    ) -> (BTreeSet<String>, BTreeSet<String>) {
        let kept: BTreeSet<String> =
            files.iter().filter(|path| scope.holds(self.area_of_file(path, jobs).map(|a| a.id.as_str()))).cloned().collect();
        let inside = |folder: &str, of: &Area| of.folders.iter().any(|f| folder == f || folder.starts_with(&format!("{f}/")));
        let folders = empty_folders
            .iter()
            .filter(|folder| match scope {
                Scope::Area(id) => self.get(id).is_some_and(|area| inside(folder, area)),
                Scope::NoArea => !self.list.iter().any(|area| inside(folder, area)),
            })
            .cloned()
            .collect();
        (kept, folders)
    }

    /// The id of [path]'s area, or `None`.
    pub fn id_of(&self, path: &str, jobs: &JobNotes) -> Option<String> {
        self.area_of_with(path, jobs).map(|a| a.id.clone())
    }

    /// Whether [path] is in [scope].
    pub fn holds(&self, scope: &Scope, path: &str, jobs: &JobNotes) -> bool {
        scope.holds(self.area_of_with(path, jobs).map(|a| a.id.as_str()))
    }

    /// The tasks of [tasks] in [scope].
    pub fn narrowed(&self, scope: &Scope, tasks: &[VaultTask], index: &VaultIndex) -> Vec<VaultTask> {
        let jobs = JobNotes::of(index);
        let mut paths: HashMap<&str, bool> = HashMap::new();
        tasks.iter().filter(|t| *paths.entry(t.path.as_str()).or_insert_with(|| self.holds(scope, &t.path, &jobs))).cloned().collect()
    }

    /// Each area's open tasks (open by its type, and not `NON_TASK`), then
    /// No area's: the counts of the Areas rows and of `daftar-cli areas`.
    pub fn open_counts(&self, tasks: &[VaultTask], index: &VaultIndex, statuses: &TaskStatuses) -> (Vec<usize>, usize) {
        let jobs = JobNotes::of(index);
        let mut counts = vec![0; self.list.len()];
        let mut none = 0;
        let mut paths: HashMap<&str, Option<usize>> = HashMap::new();
        for task in tasks {
            let kind = statuses.kind(task.task.status);
            if kind.is_closed() || kind == TaskType::NonTask {
                continue;
            }
            let at = *paths
                .entry(task.path.as_str())
                .or_insert_with(|| self.area_of_with(&task.path, &jobs).and_then(|a| self.list.iter().position(|b| b.id == a.id)));
            match at {
                Some(at) => counts[at] += 1,
                None => none += 1,
            }
        }
        (counts, none)
    }

    /// What `doctor` names: the tables that are no area, a note or a folder
    /// an area names that is not in the vault, and a task note two areas list.
    pub fn problems(&self, index: &VaultIndex) -> Vec<AreaProblem> {
        let mut problems = self.ignored.clone();
        let mut folders: BTreeSet<String> = index.empty_folders.clone();
        for path in index.files.iter().chain(index.empty_folders.iter()) {
            let mut rest = path.as_str();
            while let Some((parent, _)) = rest.rsplit_once('/') {
                folders.insert(parent.to_string());
                rest = parent;
            }
        }
        for area in &self.list {
            for note in &area.tasks {
                if !index.files.iter().any(|f| f.eq_ignore_ascii_case(note)) {
                    problems.push(AreaProblem::MissingNote { area: area.id.clone(), path: note.clone() });
                }
            }
            for folder in &area.folders {
                if !folders.contains(folder) {
                    problems.push(AreaProblem::MissingFolder { area: area.id.clone(), path: folder.clone() });
                }
            }
        }
        for (at, area) in self.list.iter().enumerate() {
            for later in &self.list[at + 1..] {
                for note in &later.tasks {
                    if area.holds_task_note(note) {
                        problems.push(AreaProblem::Shared { path: note.clone(), first: area.id.clone(), second: later.id.clone() });
                    }
                }
            }
        }
        problems
    }
}

/// The job search's notes, found once from the index (section 2.2, step 3):
/// every note with a non-empty `job_stage`, and every folder whose folder
/// note has one.
#[derive(Debug, Clone, Default)]
pub struct JobNotes {
    applications: BTreeSet<String>,
    folders: BTreeSet<String>,
}

impl JobNotes {
    pub fn of(index: &VaultIndex) -> JobNotes {
        let key = JobKeys::default().stage;
        let mut jobs = JobNotes::default();
        for (path, note) in &index.notes {
            let staged = note.parsed.properties.iter().any(|(k, v)| k.eq_ignore_ascii_case(&key) && v.iter().any(|s| !s.trim().is_empty()));
            if !staged {
                continue;
            }
            jobs.applications.insert(path.clone());
            if let Some((folder, file)) = path.rsplit_once('/') {
                let name = folder.rsplit('/').next().unwrap_or(folder);
                if file.strip_suffix(".md") == Some(name) {
                    jobs.folders.insert(folder.to_string());
                }
            }
        }
        jobs
    }

    /// Whether [path] is an application, or is under the folder of one that is its folder note.
    pub fn holds(&self, path: &str) -> bool {
        if self.applications.contains(path) {
            return true;
        }
        let mut rest = path;
        while let Some((parent, _)) = rest.rsplit_once('/') {
            if self.folders.contains(parent) {
                return true;
            }
            rest = parent;
        }
        false
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{OwnSettings, Vault};

    /// The areas of the vault in `docs/specs/redesign.md`, section 2.4.
    pub(crate) const VAULT_AREAS: &str = "[areas.hatchup]\nname = \"HatchUp\"\ntasks = [\"Tasks/HatchUp.md\"]\nfolders = [\"Companies/Hatchup\"]\norder = 1\n\n[areas.avee]\nname = \"Avee Health\"\ntasks = [\"Tasks/Avee Health.md\"]\nfolders = [\"Companies/Avee Health\"]\norder = 2\n\n[areas.baly]\nname = \"Baly\"\ntasks = [\"Tasks/Baly.md\"]\nfolders = [\"Companies/Baly\"]\norder = 3\n\n[areas.rahacloud]\nname = \"RahaCloud\"\ntasks = [\"Tasks/RahaCloud.md\"]\nfolders = [\"Companies/Raha Cloud\"]\norder = 4\n\n[areas.bitbarg]\nname = \"Bitbarg\"\ntasks = [\"Tasks/Bitbarg.md\"]\nfolders = [\"Companies/Bitbarg\"]\norder = 5\n\n[areas.snapp]\nname = \"Snapp\"\ntasks = [\"Tasks/Snapp!.md\"]\nfolders = [\"Companies/Snapp\"]\norder = 6\n\n[areas.jobs]\nname = \"Job search\"\ntasks = [\"Tasks/Interviews.md\"]\njobs = true\nicon = \"briefcase\"\ncolor = \"green\"\norder = 7\n\n[areas.personal]\nname = \"Personal\"\ntasks = [\"Tasks/Personal.md\", \"Tasks/Loans.md\", \"Tasks/Shopping.md\"]\nicon = \"house\"\ncolor = \"pink\"\norder = 8\n";

    fn vault(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        root
    }

    fn id_of(areas: &Areas, path: &str, index: &VaultIndex) -> Option<String> {
        areas.area_of(path, index).map(|a| a.id.clone())
    }

    #[test]
    fn areas_are_read_from_the_settings() {
        let areas = Areas::of(
            "[areas.hatchup]\nname = \"HatchUp\"\ntasks = [\"Tasks/HatchUp.md\"]\nfolders = [\"/Companies/Hatchup/\"]\ncolor = \"teal\"\norder = 2\n\n[areas.jobs]\njobs = true\norder = 1\n",
        );
        assert_eq!(areas.ids(), ["jobs", "hatchup"]);
        let hatchup = areas.get("hatchup").unwrap();
        assert_eq!((hatchup.folders.as_slice(), hatchup.color.as_str()), (["Companies/Hatchup".to_string()].as_slice(), "grey"));
        assert_eq!(areas.get("jobs").unwrap().name, "jobs");
        for none in [
            "[areas.\"Avee Health\"]\ntasks = [\"Tasks/Avee Health.md\"]\n",
            "[areas.empty]\nname = \"Empty\"\n",
            "[areas.root]\nfolders = [\"\"]\n",
            "",
        ] {
            assert!(Areas::of(none).is_empty(), "{none}");
        }
        assert_eq!(Areas::of("[areas.\"Avee Health\"]\ntasks = [\"x.md\"]\n").ignored, [AreaProblem::BadId("Avee Health".into())]);
        // An area whose note is not there yet is an area with nothing open.
        let root = vault(&[("Tasks/Other.md", "- [ ] x\n")]);
        let index = Vault::index(root.path(), None);
        let bitbarg = Areas::of("[areas.bitbarg]\ntasks = [\"Tasks/Nope.md\"]\n");
        assert_eq!(bitbarg.ids(), ["bitbarg"]);
        let tasks: Vec<VaultTask> = index.tasks();
        assert_eq!(bitbarg.open_counts(&tasks, &index, &TaskStatuses::default()), (vec![0], 1));
        assert_eq!(bitbarg.problems(&index), [AreaProblem::MissingNote { area: "bitbarg".into(), path: "Tasks/Nope.md".into() }]);
        assert_eq!(bitbarg.problems(&index)[0].to_string(), "area bitbarg: no note Tasks/Nope.md");
        // Areas are the shared section's only.
        assert!(Areas::of("[macos.areas.x]\ntasks = [\"Tasks/X.md\"]\n").is_empty());
        assert!(Areas::of("[linux.areas.x]\ntasks = [\"Tasks/X.md\"]\n").is_empty());
        // Bad values are the defaults.
        let odd = Areas::of("[areas.a]\njobs = \"yes\"\ntasks = [\"a.md\"]\norder = 5000\nname = \"  \"\ncolor = \"Pink\"\n");
        let a = &odd.list()[0];
        assert_eq!((a.jobs, a.order, a.name.as_str(), a.color.as_str()), (false, 0, "a", "pink"));
    }

    #[test]
    fn a_note_belongs_to_its_task_file_then_its_folder() {
        let root = vault(&[]);
        let index = Vault::index(root.path(), None);
        let areas = Areas::of(VAULT_AREAS);
        assert_eq!(id_of(&areas, "Tasks/HatchUp.md", &index).as_deref(), Some("hatchup"));
        assert_eq!(id_of(&areas, "Companies/Hatchup/Bayat Staff Panel.md", &index).as_deref(), Some("hatchup"));
        assert_eq!(id_of(&areas, "tasks/snapp!.md", &index).as_deref(), Some("snapp"));
        for none in ["Companies/HatchupX/a.md", "Tasks/Teaching.md", "Tasks/Elaheh Interviews.md"] {
            assert_eq!(id_of(&areas, none, &index), None, "{none}");
        }
        assert_eq!(id_of(&areas, "Tasks/Loans.md", &index).as_deref(), Some("personal"));
    }

    #[test]
    fn the_job_search_takes_applications_and_their_folders() {
        let root = vault(&[
            ("Companies/Langfuse/Langfuse.md", "---\njob_stage: rejected\n---\n"),
            ("Companies/Langfuse/Interview Preparation.md", "# Prep\n"),
            ("Companies/Acme.md", "---\njob_stage: applied\n---\n"),
            ("Companies/Other.md", "# Other\n"),
            ("Companies/Snapp/Snapp.md", "---\njob_stage: applied\n---\n"),
        ]);
        let index = Vault::index(root.path(), None);
        let areas = Areas::of(VAULT_AREAS);
        assert_eq!(id_of(&areas, "Companies/Langfuse/Langfuse.md", &index).as_deref(), Some("jobs"));
        assert_eq!(id_of(&areas, "Companies/Langfuse/Interview Preparation.md", &index).as_deref(), Some("jobs"));
        assert_eq!(id_of(&areas, "Companies/Acme.md", &index).as_deref(), Some("jobs"));
        assert_eq!(id_of(&areas, "Companies/Other.md", &index), None);
        assert_eq!(id_of(&areas, "Companies/Snapp/Snapp.md", &index).as_deref(), Some("snapp"));
    }

    #[test]
    fn the_most_specific_folder_wins() {
        let root = vault(&[("Tasks/X.md", "- [ ] x\n")]);
        let index = Vault::index(root.path(), None);
        let areas = Areas::of("[areas.a]\nfolders = [\"Companies\"]\n\n[areas.b]\nfolders = [\"Companies/Snapp\"]\n");
        assert_eq!(id_of(&areas, "Companies/Snapp/x.md", &index).as_deref(), Some("b"));
        assert_eq!(id_of(&areas, "Companies/Baly/x.md", &index).as_deref(), Some("a"));
        let tasks = Areas::of(
            "[areas.a]\nfolders = [\"Companies\"]\ntasks = [\"Companies/Snapp/Tasks.md\"]\n\n[areas.b]\nfolders = [\"Companies/Snapp\"]\n",
        );
        assert_eq!(id_of(&tasks, "Companies/Snapp/Tasks.md", &index).as_deref(), Some("a"));
        let shared = Areas::of("[areas.a]\ntasks = [\"Tasks/X.md\"]\norder = 1\n\n[areas.b]\ntasks = [\"Tasks/X.md\"]\norder = 2\n");
        assert_eq!(id_of(&shared, "Tasks/X.md", &index).as_deref(), Some("a"));
        assert_eq!(shared.problems(&index), [AreaProblem::Shared { path: "Tasks/X.md".into(), first: "a".into(), second: "b".into() }]);
    }

    #[test]
    fn a_task_is_in_its_notes_area() {
        let root =
            vault(&[("Tasks/HatchUp.md", "- [ ] T [epic:: [[Personal Epic]]]\n"), ("Personal/Personal Epic.md", "---\ntype: epic\n---\n")]);
        let index = Vault::index(root.path(), None);
        let areas = Areas::of("[areas.hatchup]\ntasks = [\"Tasks/HatchUp.md\"]\n\n[areas.personal]\nfolders = [\"Personal\"]\n");
        let tasks = index.tasks();
        assert_eq!(areas.narrowed(&Scope::Area("hatchup".into()), &tasks, &index).len(), 1);
        assert_eq!(id_of(&areas, "Personal/Personal Epic.md", &index).as_deref(), Some("personal"));
    }

    #[test]
    fn the_focus_narrows_tasks() {
        let root = vault(&[("Tasks/HatchUp.md", "- [ ] h\n"), ("Tasks/Personal.md", "- [ ] p\n"), ("Tasks/Teaching.md", "- [ ] t\n")]);
        let index = Vault::index(root.path(), None);
        let areas = Areas::of(VAULT_AREAS);
        let tasks = index.tasks();
        let texts = |scope: &Scope| -> Vec<String> { areas.narrowed(scope, &tasks, &index).into_iter().map(|t| t.task.text).collect() };
        assert_eq!(texts(&Scope::Area("hatchup".into())), ["h"]);
        assert_eq!(texts(&Scope::NoArea), ["t"]);
        assert_eq!(tasks.len(), 3);
        let own = OwnSettings::new("", None);
        let statuses = TaskStatuses::from_settings(&own).unwrap_or_default();
        let (counts, none) = areas.open_counts(&tasks, &index, &statuses);
        assert_eq!((counts[0], counts[7], none), (1, 1, 1));
    }

    #[test]
    fn a_forgotten_area_clears_the_focus() {
        let areas = Areas::of(VAULT_AREAS);
        assert_eq!(areas.kept("bayat"), None);
        assert_eq!(areas.kept("hatchup"), Some(Scope::Area("hatchup".into())));
        assert_eq!(areas.kept("none"), Some(Scope::NoArea));
        assert_eq!(Areas::of("").kept("hatchup"), None);
    }

    #[test]
    fn a_scope_is_typed_as_an_id_or_a_name() {
        let areas = Areas::of(VAULT_AREAS);
        assert_eq!(areas.scope("HatchUp"), Ok(Scope::Area("hatchup".into())));
        assert_eq!(areas.scope("avee health"), Ok(Scope::Area("avee".into())));
        assert_eq!(areas.scope("none"), Ok(Scope::NoArea));
        assert_eq!(
            areas.scope("nope"),
            Err("no area \"nope\": hatchup, avee, baly, rahacloud, bitbarg, snapp, jobs, personal, none".into())
        );
        assert_eq!(Areas::of("").scope("hatchup"), Err("the vault has no [areas]".into()));
        assert_eq!(areas.name_of(&Scope::NoArea), "No area");
    }

    #[test]
    fn a_badge_is_the_first_folders_logo() {
        let root = vault(&[("Companies/Hatchup/Logo.PNG", ""), ("Companies/Hatchup/logo.svg", ""), ("Companies/Hatchup/x.md", "")]);
        let index = Vault::index(root.path(), None);
        let areas = Areas::of(VAULT_AREAS);
        assert_eq!(areas.get("hatchup").unwrap().logo(&index).as_deref(), Some("Companies/Hatchup/logo.svg"));
        assert_eq!(areas.get("personal").unwrap().logo(&index), None);
    }

    /// docs/specs/redesign.md, 6.2: the file tree under a focus holds the
    /// area's notes, the folders on the way to them and the area's folders
    /// whole; No area the rest.
    #[test]
    fn the_tree_under_a_focus_holds_the_areas_notes() {
        let root = vault(&[
            ("Tasks/HatchUp.md", "- [ ] Ship"),
            ("Tasks/Personal.md", "- [ ] Shop"),
            ("Companies/Hatchup/Hatchup.md", "x"),
            ("Companies/Hatchup/logo.png", "png"),
            ("Companies/Baly/Baly.md", "x"),
            ("Notes/Loose.md", "x"),
        ]);
        std::fs::create_dir_all(root.path().join("Companies/Hatchup/Calls")).unwrap();
        std::fs::create_dir_all(root.path().join("Drafts")).unwrap();
        let index = Vault::index(root.path(), None);
        let areas = Areas::of(VAULT_AREAS);
        let jobs = JobNotes::of(&index);
        let (files, folders) = areas.tree_within(&Scope::Area("hatchup".into()), &index.files, &index.empty_folders, &jobs);
        assert_eq!(files.iter().collect::<Vec<_>>(), ["Companies/Hatchup/Hatchup.md", "Companies/Hatchup/logo.png", "Tasks/HatchUp.md"]);
        assert_eq!(folders.iter().collect::<Vec<_>>(), ["Companies/Hatchup/Calls"]);
        let tree = Vault::tree(&files, &folders);
        assert_eq!(tree.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Companies", "Tasks"]);
        let (files, folders) = areas.tree_within(&Scope::NoArea, &index.files, &index.empty_folders, &jobs);
        assert_eq!(files.iter().collect::<Vec<_>>(), ["Notes/Loose.md"]);
        assert_eq!(folders.iter().collect::<Vec<_>>(), ["Drafts"]);
    }

    fn meeting(title: &str, calendars: &[&str], organizer: Option<&str>) -> Meeting {
        Meeting {
            day: Day::parse("2026-12-09").unwrap(),
            start: None,
            end: None,
            title: title.into(),
            calendars: calendars.iter().map(|c| (*c).to_string()).collect(),
            join: None,
            tentative: false,
            busy_only: title == "Busy",
            overlaps: None,
            organizer: organizer.map(String::from),
        }
    }

    fn meeting_area(areas: &Areas, meeting: &Meeting) -> Option<String> {
        areas.meeting_area(meeting).map(|a| a.id.clone())
    }

    /// docs/specs/day-planning.md, section 5, test 1.
    #[test]
    fn a_meeting_takes_the_area_of_its_title_first() {
        let areas = Areas::of(
            "[areas.hatchup]\nname = \"HatchUp\"\ntitles = [\"standup\"]\norder = 1\n\n[areas.personal]\ncalendars = [\"parham.alvani@gmail.com\"]\norder = 2\n",
        );
        let personal = ["parham.alvani@gmail.com"];
        assert_eq!(meeting_area(&areas, &meeting("Standup Daily", &personal, None)).as_deref(), Some("hatchup"));
        assert_eq!(meeting_area(&areas, &meeting("Lunch", &personal, None)).as_deref(), Some("personal"));
        // A busy-only meeting matches by its calendar only.
        let titled = Areas::of("[areas.a]\ntitles = [\"busy\"]\n\n[areas.b]\ncalendars = [\"work\"]\n");
        assert_eq!(meeting_area(&titled, &meeting("Busy", &["work"], None)).as_deref(), Some("b"));
    }

    /// docs/specs/day-planning.md, section 5, test 2.
    #[test]
    fn an_address_beats_a_domain() {
        let areas = Areas::of(
            "[areas.a]\norganizers = [\"hatchup.capital\"]\norder = 1\n\n[areas.b]\norganizers = [\"coordinator@hatchup.capital\"]\norder = 2\n",
        );
        let by = |organizer: &str| meeting_area(&areas, &meeting("Call", &[], Some(organizer)));
        assert_eq!(by("coordinator@hatchup.capital").as_deref(), Some("b"));
        assert_eq!(by("Coordinator@HatchUp.capital").as_deref(), Some("b"));
        assert_eq!(by("ali@hatchup.capital").as_deref(), Some("a"));
        assert_eq!(by("x@mail.hatchup.capital").as_deref(), Some("a"));
        assert_eq!(by("x@nothatchup.capital"), None);
    }

    /// docs/specs/day-planning.md, section 5, test 3.
    #[test]
    fn organizer_me_matches_only_by_calendar() {
        let avee = Areas::of("[areas.avee]\norganizers = [\"avee.health\"]\n");
        let mine = meeting("Sync", &["parham@avee.health"], Some("me"));
        assert_eq!(meeting_area(&avee, &mine), None);
        assert_eq!(meeting_area(&avee, &meeting("Sync", &["parham@avee.health"], None)), None);
        let by_calendar = Areas::of("[areas.avee]\norganizers = [\"avee.health\"]\ncalendars = [\"Parham@Avee.Health \"]\n");
        assert_eq!(meeting_area(&by_calendar, &mine).as_deref(), Some("avee"));
        // A meeting on two calendars takes the first area that names either.
        let two = Areas::of("[areas.a]\ncalendars = [\"b@x\"]\norder = 1\n\n[areas.b]\ncalendars = [\"a@x\"]\norder = 2\n");
        assert_eq!(meeting_area(&two, &meeting("Both", &["a@x", "b@x"], None)).as_deref(), Some("a"));
    }

    /// docs/specs/day-planning.md, section 5, test 4.
    #[test]
    fn an_area_with_only_calendar_keys_is_an_area() {
        let areas = Areas::of("[areas.teaching]\ntitles = [\"class\"]\n");
        assert_eq!(areas.ids(), ["teaching"]);
        assert_eq!(meeting_area(&areas, &meeting("Internet Engineering class", &[], None)).as_deref(), Some("teaching"));
        let root = vault(&[]);
        assert!(areas.problems(&Vault::index(root.path(), None)).is_empty());
        // Hours alone give an area nothing, and an empty word is no word.
        assert!(Areas::of("[areas.x]\nhours = [\"09:00-17:00\"]\ntitles = [\" \"]\n").is_empty());
    }

    /// docs/specs/day-planning.md, section 5, test 5.
    #[test]
    fn the_working_day_is_the_union_of_the_hours() {
        let areas = Areas::of(
            "[areas.avee]\ntasks = [\"Tasks/Avee.md\"]\nhours = [\"17:00-20:00\"]\n\n[areas.hatchup]\ntasks = [\"Tasks/HatchUp.md\"]\nhours = [\"09:00-13:00\", \"12:30-17:00\"]\ndays = [\"Mon\", \"tue\", \"wed\", \"thu\", \"fri\", \"someday\"]\n",
        );
        let wednesday = Day::parse("2026-12-09").unwrap();
        assert_eq!(areas.working_day(wednesday, (480, 960)), [(540, 1200)]);
        assert_eq!(areas.working_day(Day::parse("2026-12-12").unwrap(), (480, 960)), []);
        assert_eq!(Areas::of(VAULT_AREAS).working_day(wednesday, (480, 960)), [(480, 960)]);
        assert_eq!(areas.get("hatchup").unwrap().hours, [(540, 1020)]);
        // A range that does not fit is left out; an empty `days` is Monday to Friday.
        let odd = Areas::of("[areas.x]\ntasks = [\"x.md\"]\nhours = [\"18:00-09:00\", \"9-17\", \"22:00-24:00\"]\ndays = []\n");
        let x = odd.get("x").unwrap();
        assert_eq!((x.hours.as_slice(), x.days), ([(1320, 1440)].as_slice(), WEEKDAYS));
        assert_eq!(hours_range("10:00-10:00"), None);
    }
}
