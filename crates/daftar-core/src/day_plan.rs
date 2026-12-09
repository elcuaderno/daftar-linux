//! Planning the day across calendars (`docs/specs/day-planning.md`,
//! sections 2.3 and 3): the day's budget per area, and the plan that puts
//! the day's tasks into its free time. A plan is a time range written at
//! the start of a task's text, where `TaskTime` reads it, so nothing but
//! the task lines is ever written. No Swift twin of this file came first:
//! the Mac's and the phone's ports follow the same spec.

use std::collections::HashMap;
use std::path::Path;

use crate::areas::{Areas, JobNotes, Scope};
use crate::config::ConfigFile;
use crate::day::Day;
use crate::edit_undo::{EditUndo, What};
use crate::task_board::{Drop, rank};
use crate::task_line::TaskLine;
use crate::task_status::{TaskStatuses, TaskType};
use crate::timeline::{DAY_MINUTES, Entry, TaskTime, Timeline};
use crate::vault::VaultTask;
use crate::vault_edits::{Failure, TaskAt, VaultEdits};
use crate::work_items::WorkItems;

/// `[plan]`: how long a task takes, the time left after a meeting, and
/// the step a planned start is on (section 3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanSettings {
    /// Minutes a task takes when it has no length of its own, 5 to 480.
    pub length: u32,
    /// Minutes left free after each meeting, 0 to 60.
    pub buffer: u32,
    /// A planned start is a multiple of this many minutes past the hour.
    pub step: u32,
}

impl Default for PlanSettings {
    fn default() -> Self {
        PlanSettings { length: 30, buffer: 5, step: 15 }
    }
}

impl PlanSettings {
    /// The steps a start may be on.
    pub const STEPS: [u32; 5] = [5, 10, 15, 20, 30];

    /// The settings in use, [file]; a value out of its range is the default.
    pub fn of(file: &ConfigFile) -> PlanSettings {
        let default = PlanSettings::default();
        let int = |key: &str, low: u32, high: u32, or: u32| {
            file.int(key).and_then(|n| u32::try_from(n).ok()).filter(|n| (low..=high).contains(n)).unwrap_or(or)
        };
        let step = int("plan.step", 0, 60, default.step);
        PlanSettings {
            length: int("plan.length", 5, 480, default.length),
            buffer: int("plan.buffer", 0, 60, default.buffer),
            step: if Self::STEPS.contains(&step) { step } else { default.step },
        }
    }
}

/// One row of the day's budget (section 2.3): an area, or No area, with
/// the minutes its meetings and timed tasks take and its hours on the day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetRow {
    /// The area's id; `None` for No area.
    pub area: Option<String>,
    pub name: String,
    /// Minutes booked inside the day, each minute once.
    pub booked: u32,
    /// The minutes of the area's hours on the day; `None` when it has none.
    pub hours: Option<u32>,
}

impl BudgetRow {
    /// More is booked than the hours hold: written in red.
    pub fn over(&self) -> bool {
        self.hours.is_some_and(|hours| self.booked > hours)
    }

    /// `1h 15m of 3h`, or `1h` with no hours.
    pub fn shown(&self) -> String {
        match self.hours {
            Some(hours) => format!("{} of {}", Timeline::duration(self.booked), Timeline::duration(hours)),
            None => Timeline::duration(self.booked),
        }
    }
}

/// The length of [ranges] with what overlaps counted once.
fn covered(ranges: impl IntoIterator<Item = (u32, u32)>) -> u32 {
    crate::areas::joined(ranges.into_iter().collect()).iter().map(|(start, end)| end - start).sum()
}

/// The day's budget (section 2.3) from [timeline], whose items know their
/// areas (`Timeline::in_areas`): a row for each area with hours on the day
/// or something booked, in the areas' order, then No area when something
/// of it is booked; under a [focus], its row only. A vault with no areas
/// has no budget.
pub fn budget(timeline: &Timeline, areas: &Areas, focus: Option<&Scope>) -> Vec<BudgetRow> {
    if areas.is_empty() {
        return Vec::new();
    }
    let booked = |area: Option<&str>| covered(timeline.items.iter().filter(|i| i.area.as_deref() == area).map(|i| (i.start, i.end)));
    let mut rows: Vec<BudgetRow> = Vec::new();
    for area in areas.list() {
        let hours = covered(area.hours_on(timeline.day).iter().copied());
        let row = BudgetRow {
            area: Some(area.id.clone()),
            name: area.name.clone(),
            booked: booked(Some(&area.id)),
            hours: (hours > 0).then_some(hours),
        };
        if row.booked > 0 || row.hours.is_some() {
            rows.push(row);
        }
    }
    let none = booked(None);
    if none > 0 {
        rows.push(BudgetRow { area: None, name: "No area".into(), booked: none, hours: None });
    }
    match focus {
        Some(scope) => rows.into_iter().filter(|row| scope.holds(row.area.as_deref())).collect(),
        None => rows,
    }
}

/// A task the plan placed, from `start` to `end` in minutes of the day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub task: VaultTask,
    pub area: Option<String>,
    pub start: u32,
    pub end: u32,
}

impl Placed {
    /// `14:00-15:00`, as it is written at the start of the task's text.
    pub fn range(&self) -> String {
        format!("{}-{}", clock(self.start), clock(self.end))
    }
}

/// A task that fits nowhere on the day, with the length it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit {
    pub task: VaultTask,
    pub area: Option<String>,
    pub minutes: u32,
}

/// The plan of a day: what was placed, in time order, and what does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayPlan {
    pub day: Day,
    pub placed: Vec<Placed>,
    pub unfit: Vec<Unfit>,
}

/// `09:30`.
pub fn clock(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// The tasks a plan of [day] looks at (section 3.1), in the order it
/// places them (section 3.3), from [work]'s tasks: the open ones that are
/// overdue, due or scheduled on the day, or in progress, without a time of
/// their own, not waiting, on hold or blocked, and started by the day;
/// with [scope], only its area's.
pub fn candidates(work: &WorkItems, day: Day, areas: &Areas, jobs: &JobNotes, scope: Option<&Scope>) -> Vec<VaultTask> {
    let today = day.to_string();
    let mut found: Vec<(VaultTask, bool)> = Vec::new();
    for (i, task) in work.tasks().iter().enumerate() {
        let kind = work.kind(i);
        let line = &task.task;
        if kind.is_closed() || kind == TaskType::NonTask || kind == TaskType::OnHold || line.waiting.is_some() || work.is_blocked(i) {
            continue;
        }
        let progress = kind == TaskType::InProgress;
        if !progress && line.day().is_none_or(|at| at > today.as_str()) {
            continue;
        }
        if line.start.as_deref().is_some_and(|start| start > today.as_str()) || TaskTime::parse(&line.text).is_some() {
            continue;
        }
        if scope.is_some_and(|scope| !areas.holds(scope, &task.path, jobs)) {
            continue;
        }
        found.push((task.clone(), progress));
    }
    found.sort_by(|(a, a_progress), (b, b_progress)| {
        let late = |t: &VaultTask| t.task.day().filter(|at| *at < today.as_str()).map(String::from);
        let order = |t: &VaultTask, progress: bool| {
            let late = late(t);
            (rank(t.task.priority.as_deref()), !progress, late.is_none(), late, t.task.due.is_none())
        };
        order(a, *a_progress).cmp(&order(b, *b_progress)).then_with(|| (&a.path, a.task.line).cmp(&(&b.path, b.task.line)))
    });
    found.into_iter().map(|(task, _)| task).collect()
}

/// [minute] rounded up to a multiple of [step].
fn step_up(minute: u32, step: u32) -> u32 {
    minute.div_ceil(step) * step
}

/// Places [tasks], in their order, into the free time of [timeline]'s day
/// (section 3.4). [timeline] holds every meeting and every task with a
/// time on the day, whatever the focus; its working day and now are the
/// plan's. A task goes at the earliest start on [settings]' step, inside
/// its area's hours when the area has hours and else the working day, that
/// leaves its whole length free: `plan.length`, or its own in [lengths]
/// (by `path:line`). A planned task never ends at 24:00, which no time on
/// a task can say.
pub fn plan(
    timeline: &Timeline,
    tasks: &[VaultTask],
    settings: &PlanSettings,
    areas: &Areas,
    jobs: &JobNotes,
    lengths: &HashMap<String, u32, impl std::hash::BuildHasher>,
) -> DayPlan {
    let step = settings.step.max(1);
    let mut busy: Vec<(u32, u32)> = timeline
        .items
        .iter()
        .map(|item| match item.entry {
            Entry::Meeting(_) => (item.start, (item.end + settings.buffer).min(DAY_MINUTES)),
            Entry::Task(..) => (item.start, item.end),
        })
        .collect();
    if let Some(now) = timeline.now {
        busy.push((0, step_up(now, step)));
    }
    let mut placed: Vec<Placed> = Vec::new();
    let mut unfit: Vec<Unfit> = Vec::new();
    for task in tasks {
        let area = areas.area_of_with(&task.path, jobs);
        let within: &[(u32, u32)] = match area {
            Some(area) if !area.hours.is_empty() => area.hours_on(timeline.day),
            _ => &timeline.working,
        };
        let minutes = lengths.get(&task.id()).copied().unwrap_or(settings.length).max(1);
        let start = within.iter().find_map(|&(from, to)| earliest(from, to.min(DAY_MINUTES - 1), minutes, step, &busy));
        let area = area.map(|a| a.id.clone());
        match start {
            Some(start) => {
                busy.push((start, start + minutes));
                placed.push(Placed { task: task.clone(), area, start, end: start + minutes });
            }
            None => unfit.push(Unfit { task: task.clone(), area, minutes }),
        }
    }
    placed.sort_by_key(|p| p.start);
    DayPlan { day: timeline.day, placed, unfit }
}

/// The earliest start on [step] from [from] such that [minutes] end by
/// [to] and share no time with [busy].
fn earliest(from: u32, to: u32, minutes: u32, step: u32, busy: &[(u32, u32)]) -> Option<u32> {
    let mut start = step_up(from, step);
    while start + minutes <= to {
        let end = start + minutes;
        match busy.iter().filter(|(b_start, b_end)| *b_start < end && start < *b_end).map(|(_, b_end)| *b_end).max() {
            Some(taken) => start = step_up(taken, step),
            None => return Some(start),
        }
    }
    None
}

/// The task on [raw] with [start] to [end] written at the start of its
/// text; none when it is no task or has a time already.
pub fn timed_line(raw: &str, start: u32, end: u32) -> Option<String> {
    let at = TaskLine::text_start(raw)?;
    let task = TaskLine::parse(raw, 0, "")?;
    if TaskTime::parse(&task.text).is_some() {
        return None;
    }
    Some(format!("{}{}-{} {}", &raw[..at], clock(start), clock(end), &raw[at..]))
}

/// The task on [raw] with the time at the start of its text taken away
/// (section 3.7); none when it has none.
pub fn untimed_line(raw: &str) -> Option<String> {
    let at = TaskLine::text_start(raw)?;
    let length = TaskTime::length(&raw[at..])?;
    Some(format!("{}{}", &raw[..at], &raw[at + length..]))
}

/// What Apply wrote: the receipt of each line, and the tasks refused
/// because their line moved, with why.
#[derive(Debug, Clone, Default)]
pub struct Written {
    pub receipts: Vec<EditUndo>,
    pub refused: Vec<(Placed, Failure)>,
}

/// Writes each of [placed] at once in the vault at [root] (section 3.5):
/// its range and a space at the start of its text, each through the guard
/// that refuses a line that no longer holds the task; the others are kept.
pub fn write(root: &Path, placed: &[Placed], statuses: &TaskStatuses, today: Day) -> Written {
    let mut written = Written::default();
    for task in placed {
        let mut texts: Option<(String, String)> = None;
        let result = VaultEdits::apply(&task.task.path, root, |text| {
            let new = VaultEdits::edit_line(text, task.task.task.line, &task.task.task.text, |raw| timed_line(raw, task.start, task.end))?;
            if new == text {
                return Err(Failure::TaskMoved);
            }
            texts = Some((text.to_string(), new.clone()));
            Ok(new)
        });
        match (result, texts) {
            (Ok(()), Some((old, new))) => {
                written.receipts.extend(EditUndo::receipt(&task.task.path, &old, &new, &What::Planned, statuses, today));
            }
            (Err(failure), _) => written.refused.push((task.clone(), failure)),
            (Ok(()), None) => written.refused.push((task.clone(), Failure::TaskMoved)),
        }
    }
    written
}

/// [text] with the time at the start of the task [task] (as it was read)
/// taken away; `TaskMoved` when the line no longer holds it or it has no time.
pub fn cleared(text: &str, task: &TaskAt) -> Result<String, Failure> {
    let new = VaultEdits::edit_line(text, task.line, &task.text, untimed_line)?;
    if new == text { Err(Failure::TaskMoved) } else { Ok(new) }
}

/// The first day after [day] that has a working day, within a week: where
/// Does not fit postpones a task to (section 3.5).
pub fn next_working_day(areas: &Areas, day: Day, working: (u32, u32)) -> Day {
    (1..=7).map(|n| day.adding_days(n)).find(|d| !areas.working_day(*d, working).is_empty()).unwrap_or_else(|| day.adding_days(1))
}

/// How Postpone moves [task] to [day]: its due date when it has one, else
/// its scheduled date, so it leaves the plan's day either way.
pub fn postponed_to(task: &VaultTask, day: Day) -> Drop {
    if task.task.due.is_some() { Drop::Due(Some(day.to_string())) } else { Drop::Scheduled(day.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar_week::Meeting;
    use crate::timeline::WORKING_DAY;
    use crate::{OwnSettings, Vault, WorkSettings};
    use chrono::{DateTime, Utc};

    const DAY: &str = "2026-12-09";

    fn at(day: &str, hour: u32, minute: u32) -> DateTime<Utc> {
        Day::parse(day).unwrap().date().and_hms_opt(hour, minute, 0).unwrap().and_utc()
    }

    fn meeting(from: (u32, u32), to: (u32, u32), title: &str, calendar: &str) -> Meeting {
        Meeting {
            day: Day::parse(DAY).unwrap(),
            start: Some(at(DAY, from.0, from.1)),
            end: Some(at(DAY, to.0, to.1)),
            title: title.into(),
            calendars: if calendar.is_empty() { vec![] } else { vec![calendar.into()] },
            join: None,
            tentative: false,
            busy_only: false,
            overlaps: None,
            organizer: None,
        }
    }

    /// A made-up vault with [notes] and its work items.
    struct Fixture {
        root: tempfile::TempDir,
        work: WorkItems,
        jobs: JobNotes,
        areas: Areas,
    }

    fn fixture(notes: &[(&str, &str)], settings: &str) -> Fixture {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in notes {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let index = Vault::index(root.path(), None);
        let statuses = TaskStatuses::from_settings(&OwnSettings::new(settings, None)).unwrap_or_default();
        let work = WorkItems::new(&index, &statuses, &WorkSettings::default(), |_| true);
        Fixture { jobs: JobNotes::of(&index), areas: Areas::of(settings), work, root }
    }

    impl Fixture {
        fn timeline(&self, meetings: &[Meeting], now: Option<DateTime<Utc>>, working: &[(u32, u32)]) -> Timeline {
            Timeline::new(Day::parse(DAY).unwrap(), meetings, self.work.tasks(), &Utc, now, working).in_areas(&self.areas, &self.jobs, None)
        }

        fn planned(&self, timeline: &Timeline, settings: &PlanSettings) -> DayPlan {
            let tasks = candidates(&self.work, timeline.day, &self.areas, &self.jobs, None);
            plan(timeline, &tasks, settings, &self.areas, &self.jobs, &HashMap::new())
        }

        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.root.path().join(path)).unwrap()
        }
    }

    /// Each placed task as `HH:MM-HH:MM text`.
    fn shown(plan: &DayPlan) -> Vec<String> {
        plan.placed.iter().map(|p| format!("{} {}", p.range(), p.task.task.text)).collect()
    }

    const AVEE_HATCHUP: &str = "[areas.avee]\nname = \"Avee Health\"\ntasks = [\"Tasks/Avee.md\"]\ncalendars = [\"work@avee\"]\nhours = [\"17:00-20:00\"]\norder = 1\n\n[areas.hatchup]\nname = \"HatchUp\"\ntasks = [\"Tasks/HatchUp.md\"]\ncalendars = [\"work@hatchup\"]\norder = 2\n";

    #[test]
    fn the_settings_keep_to_their_ranges() {
        assert_eq!(PlanSettings::of(&ConfigFile::new("")), PlanSettings::default());
        let set = PlanSettings::of(&ConfigFile::new("[plan]\nlength = 45\nbuffer = 0\nstep = 10\n"));
        assert_eq!((set.length, set.buffer, set.step), (45, 0, 10));
        let odd = PlanSettings::of(&ConfigFile::new("[plan]\nlength = 2\nbuffer = 61\nstep = 25\n"));
        assert_eq!(odd, PlanSettings::default());
    }

    /// docs/specs/day-planning.md, section 5, test 7.
    #[test]
    fn the_budget_counts_each_area_once() {
        let f = fixture(&[("Tasks/Avee.md", &format!("- [ ] 18:00-18:30 Review 📅 {DAY}\n"))], AVEE_HATCHUP);
        let meetings = [meeting((17, 30), (17, 45), "Sync", "work@avee"), meeting((17, 40), (18, 0), "Daily", "work@avee")];
        let rows = budget(&f.timeline(&meetings, None, &[WORKING_DAY]), &f.areas, None);
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.shown())).collect::<Vec<_>>(), [("Avee Health", "1h of 3h".to_string())]);
        assert!(!rows[0].over());
        // A meeting of no area is No area's, last; a focus keeps its row only.
        let more = [meetings[0].clone(), meetings[1].clone(), meeting((9, 0), (10, 15), "Dentist", "")];
        let line = f.timeline(&more, None, &[WORKING_DAY]);
        let rows = budget(&line, &f.areas, None);
        let expected = [("Avee Health", "1h of 3h".to_string()), ("No area", "1h 15m".to_string())];
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.shown())).collect::<Vec<_>>(), expected);
        assert_eq!(budget(&line, &f.areas, Some(&Scope::NoArea)).len(), 1);
        assert_eq!(budget(&line, &f.areas, Some(&Scope::Area("avee".into())))[0].booked, 60);
        assert!(BudgetRow { area: None, name: "x".into(), booked: 200, hours: Some(180) }.over());
        assert!(budget(&line, &Areas::default(), None).is_empty());
    }

    /// docs/specs/day-planning.md, section 5, test 8.
    #[test]
    fn the_plan_orders_by_priority_then_lateness() {
        let f =
            fixture(&[("Tasks.md", &format!("- [ ] B 📅 {DAY}\n- [ ] A ⏫ 📅 {DAY}\n- [ ] C ⏳ 2026-12-07\n- [ ] D 📅 2026-12-08\n"))], "");
        let line = f.timeline(&[], Some(at(DAY, 8, 0)), &[WORKING_DAY]);
        assert_eq!(
            shown(&f.planned(&line, &PlanSettings::default())),
            ["09:00-09:30 A", "09:30-10:00 C", "10:00-10:30 D", "10:30-11:00 B"]
        );
    }

    /// docs/specs/day-planning.md, section 5, test 9.
    #[test]
    fn the_plan_leaves_a_buffer_after_meetings() {
        let f = fixture(&[("Tasks.md", &format!("- [ ] One 📅 {DAY}\n"))], "");
        let line = f.timeline(&[meeting((9, 0), (9, 50), "Standup", "")], None, &[WORKING_DAY]);
        assert_eq!(shown(&f.planned(&line, &PlanSettings::default())), ["10:00-10:30 One"]);
        let tight = PlanSettings { buffer: 0, step: 5, ..PlanSettings::default() };
        assert_eq!(shown(&f.planned(&line, &tight)), ["09:50-10:20 One"]);
    }

    /// docs/specs/day-planning.md, section 5, test 10.
    #[test]
    fn the_plan_starts_after_now() {
        let f = fixture(&[("Tasks.md", &format!("- [ ] One 📅 {DAY}\n"))], "");
        let today = f.timeline(&[], Some(at(DAY, 13, 7)), &[WORKING_DAY]);
        assert_eq!(shown(&f.planned(&today, &PlanSettings::default())), ["13:15-13:45 One"]);
        let before = f.timeline(&[], Some(at("2026-12-08", 13, 7)), &[WORKING_DAY]);
        assert_eq!(shown(&f.planned(&before, &PlanSettings::default())), ["09:00-09:30 One"]);
    }

    /// docs/specs/day-planning.md, section 5, test 11.
    #[test]
    fn a_task_goes_in_its_areas_hours() {
        let settings = AVEE_HATCHUP.replacen("order = 2\n", "order = 2\nhours = [\"09:00-17:00\"]\n", 1);
        for (first, second) in [("Tasks/Avee.md", "Tasks/HatchUp.md"), ("Tasks/HatchUp.md", "Tasks/Avee.md")] {
            let notes = [(first, format!("- [ ] {first} task 📅 {DAY}\n")), (second, format!("- [ ] {second} task 📅 {DAY}\n"))];
            let notes: Vec<(&str, &str)> = notes.iter().map(|(p, t)| (*p, t.as_str())).collect();
            let f = fixture(&notes, &settings);
            let working = f.areas.working_day(Day::parse(DAY).unwrap(), WORKING_DAY);
            assert_eq!(working, [(540, 1200)]);
            let plan = f.planned(&f.timeline(&[], None, &working), &PlanSettings::default());
            assert_eq!(shown(&plan), ["09:00-09:30 Tasks/HatchUp.md task", "17:00-17:30 Tasks/Avee.md task"]);
            assert_eq!(plan.placed[1].area.as_deref(), Some("avee"));
        }
    }

    /// docs/specs/day-planning.md, section 5, test 12.
    #[test]
    fn a_task_that_fits_nowhere_is_listed() {
        let f = fixture(&[("Tasks.md", &format!("- [ ] Long 📅 {DAY}\n"))], "");
        let line = f.timeline(&[meeting((9, 0), (9, 40), "Call", "")], None, &[(540, 600)]);
        let settings = PlanSettings { length: 60, ..PlanSettings::default() };
        let plan = f.planned(&line, &settings);
        assert!(plan.placed.is_empty());
        assert_eq!(plan.unfit.iter().map(|u| (u.task.task.text.as_str(), u.minutes)).collect::<Vec<_>>(), [("Long", 60)]);
        // A day with no working day places nothing.
        assert!(f.planned(&f.timeline(&[], None, &[]), &PlanSettings::default()).placed.is_empty());
    }

    /// docs/specs/day-planning.md, section 5, test 13.
    #[test]
    fn the_plan_keeps_timed_tasks_and_skips_waiting() {
        let statuses = "[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \" \"\ntype = \"ON_HOLD\"\n";
        let f = fixture(
            &[(
                "Tasks.md",
                &format!(
                    "- [ ] 09:00-10:00 Fixed 📅 {DAY}\n- [ ] Next 📅 {DAY}\n- [w] Wait 📅 {DAY}\n- [ ] Later 🛫 2026-12-10 📅 {DAY}\n- [ ] Asked [waiting:: Sara] 📅 {DAY}\n- [ ] Held ⛔ first 📅 {DAY}\n- [ ] First 🆔 first 📅 2026-12-20\n"
                ),
            )],
            statuses,
        );
        let line = f.timeline(&[], None, &[WORKING_DAY]);
        assert_eq!(shown(&f.planned(&line, &PlanSettings::default())), ["10:00-10:30 Next"]);
    }

    /// docs/specs/day-planning.md, section 5, test 14.
    #[test]
    fn apply_writes_a_range_at_the_start_of_the_text() {
        let original = format!("# Work\n\n- [ ] Write the review ⏫ 📅 {DAY}\r\n");
        let f = fixture(&[("Tasks.md", &original)], "");
        let placed = Placed { task: f.work.tasks()[0].clone(), area: None, start: 840, end: 900 };
        let written = write(f.root.path(), std::slice::from_ref(&placed), &TaskStatuses::default(), Day::parse(DAY).unwrap());
        assert!(written.refused.is_empty());
        let planned = format!("# Work\n\n- [ ] 14:00-15:00 Write the review ⏫ 📅 {DAY}\r\n");
        assert_eq!(f.read("Tasks.md"), planned);
        assert_eq!(written.receipts[0].said, "Planned: 14:00-15:00 Write the review");
        // Undo gives the line back.
        let batch = crate::edit_undo::Batch::planned(written.receipts);
        assert_eq!(batch.said, "Planned 1 task");
        assert_eq!(batch.revert(f.root.path()), (1, vec![]));
        assert_eq!(f.read("Tasks.md"), original);
        // Clear time on the planned line gives it back too.
        std::fs::write(f.root.path().join("Tasks.md"), &planned).unwrap();
        let at = TaskAt { path: "Tasks.md".into(), line: 2, text: "14:00-15:00 Write the review".into() };
        VaultEdits::apply("Tasks.md", f.root.path(), |text| cleared(text, &at)).unwrap();
        assert_eq!(f.read("Tasks.md"), original);
        assert_eq!(VaultEdits::apply("Tasks.md", f.root.path(), |text| cleared(text, &at)), Err(Failure::TaskMoved));
        assert_eq!(untimed_line("- [ ] 9:30 – 10:00 Gym"), Some("- [ ] Gym".into()));
        assert_eq!(untimed_line("- [ ] Gym at 9:30"), None);
        assert_eq!(timed_line("> - [/] 09:00 Busy", 600, 630), None);
        assert_eq!(timed_line("  * [ ] Read", 540, 570).as_deref(), Some("  * [ ] 09:00-09:30 Read"));
    }

    /// docs/specs/day-planning.md, section 5, test 15.
    #[test]
    fn apply_refuses_a_line_that_moved() {
        let f = fixture(&[("Tasks.md", &format!("- [ ] First 📅 {DAY}\n- [ ] Second 📅 {DAY}\n"))], "");
        let plan = f.planned(&f.timeline(&[], None, &[WORKING_DAY]), &PlanSettings::default());
        assert_eq!(plan.placed.len(), 2);
        std::fs::write(f.root.path().join("Tasks.md"), format!("- [ ] First, changed 📅 {DAY}\n- [ ] Second 📅 {DAY}\n")).unwrap();
        let written = write(f.root.path(), &plan.placed, &TaskStatuses::default(), Day::parse(DAY).unwrap());
        assert_eq!(written.refused.iter().map(|(p, _)| p.task.task.text.as_str()).collect::<Vec<_>>(), ["First"]);
        assert_eq!(written.receipts.len(), 1);
        assert_eq!(f.read("Tasks.md"), format!("- [ ] First, changed 📅 {DAY}\n- [ ] 09:30-10:00 Second 📅 {DAY}\n"));
    }

    #[test]
    fn a_length_of_its_own_moves_the_plan() {
        let f = fixture(&[("Tasks.md", &format!("- [ ] One 📅 {DAY}\n- [ ] Two 📅 {DAY}\n"))], "");
        let line = f.timeline(&[], None, &[WORKING_DAY]);
        let tasks = candidates(&f.work, line.day, &f.areas, &f.jobs, None);
        let lengths = HashMap::from([(tasks[0].id(), 60)]);
        let plan = plan(&line, &tasks, &PlanSettings::default(), &f.areas, &f.jobs, &lengths);
        assert_eq!(shown(&plan), ["09:00-10:00 One", "10:00-10:30 Two"]);
        // A plan never ends at 24:00.
        let late = plan_late(&f);
        assert_eq!(shown(&late), ["23:00-23:30 One"]);
        assert_eq!(late.unfit.len(), 1);
    }

    fn plan_late(f: &Fixture) -> DayPlan {
        let line = f.timeline(&[], None, &[(1380, 1440)]);
        let tasks = candidates(&f.work, line.day, &f.areas, &f.jobs, None);
        plan(&line, &tasks, &PlanSettings::default(), &f.areas, &f.jobs, &HashMap::new())
    }

    #[test]
    fn does_not_fit_moves_to_the_next_working_day() {
        let areas = Areas::of("[areas.a]\ntasks = [\"a.md\"]\nhours = [\"09:00-17:00\"]\n");
        // Friday 11 December 2026: the next working day is Monday.
        assert_eq!(next_working_day(&areas, Day::parse("2026-12-11").unwrap(), WORKING_DAY).to_string(), "2026-12-14");
        assert_eq!(next_working_day(&Areas::default(), Day::parse("2026-12-11").unwrap(), WORKING_DAY).to_string(), "2026-12-12");
        let f = fixture(&[("Tasks.md", &format!("- [ ] Due 📅 {DAY}\n- [ ] Set ⏳ {DAY}\n"))], "");
        let monday = Day::parse("2026-12-14").unwrap();
        assert_eq!(postponed_to(&f.work.tasks()[0], monday), Drop::Due(Some("2026-12-14".into())));
        assert_eq!(postponed_to(&f.work.tasks()[1], monday), Drop::Scheduled("2026-12-14".into()));
    }
}
