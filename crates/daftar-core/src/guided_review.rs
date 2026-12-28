//! The guided review: the late tasks one at a time, then the week ahead
//! (`docs/specs/guided-review.md`). Which tasks are late, the days each
//! answer gives, and the week's three priorities. Nothing is stored: a task
//! that was answered is not late any more.

use crate::day::Day;
use crate::task_line::TaskLine;
use crate::task_status::{TaskStatuses, TaskType};
use crate::vault::VaultTask;
use crate::vault_edits::Failure;

/// The days after today that `lightest_day` chooses from.
const WEEK: i64 = 6;
/// The most tasks of the week that may have a priority of `⏫` or `🔺`.
pub const PRIORITIES: usize = 3;
/// From so many days late, the card says so in the warning colour.
pub const LONG_LATE: i64 = 30;

/// A task whose day passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LateTask {
    pub task: VaultTask,
    /// The 📅, else the ⏳.
    pub day: Day,
    pub days_late: i64,
}

pub struct GuidedReview;

impl GuidedReview {
    /// The tasks of [tasks] to decide on [today], the oldest day first, the
    /// ones of the [shopping] list's note left out.
    pub fn late(tasks: &[VaultTask], today: Day, statuses: &TaskStatuses, shopping: Option<&str>) -> Vec<LateTask> {
        let mut late: Vec<LateTask> = tasks
            .iter()
            .filter(|t| shopping != Some(t.path.as_str()))
            .filter(|t| statuses.kind(t.task.status) == TaskType::Todo && t.task.waiting.is_none() && t.task.reason.is_none())
            .filter_map(|t| {
                let day = t.task.day().and_then(Day::parse).filter(|day| *day < today)?;
                Some(LateTask { task: t.clone(), day, days_late: day.days_to(today) })
            })
            .collect();
        late.sort_by(|a, b| (a.day, &a.task.path, a.task.task.line).cmp(&(b.day, &b.task.path, b.task.task.line)));
        late
    }

    /// [raw] with the day that made it late, its 📅 or else its ⏳, set to
    /// [day]; every other byte stays.
    pub fn moved(raw: &str, day: Day) -> Option<String> {
        TaskLine::with_late_day(raw, &day.to_string())
    }

    /// [raw] without its ⏳ and its 📅; `None` for a repeating task, which
    /// needs a day to repeat from.
    pub fn someday(raw: &str) -> Option<String> {
        if TaskLine::fields(raw)?.recurring.is_some() { None } else { TaskLine::without_days(raw) }
    }

    /// Of the six days after [today], the one with the fewest open tasks of
    /// [tasks]; the earliest of those that are equal.
    pub fn lightest_day(tasks: &[VaultTask], today: Day, statuses: &TaskStatuses) -> Day {
        let count = |day: Day| {
            let day = day.to_string();
            tasks.iter().filter(|t| !statuses.kind(t.task.status).is_closed() && t.task.day() == Some(day.as_str())).count()
        };
        (1..=WEEK).map(|n| today.adding_days(n)).min_by_key(|day| (count(*day), *day)).unwrap_or(today)
    }

    pub fn is_priority(task: &VaultTask) -> bool {
        matches!(task.task.priority.as_deref(), Some("⏫" | "🔺"))
    }

    /// Whether another task of [week] may be given a priority.
    pub fn can_choose(week: &[VaultTask]) -> bool {
        week.iter().filter(|task| Self::is_priority(task)).count() < PRIORITIES
    }
}

/// [text] with the task on [line], still the one [expected] names, changed.
/// `None` from [change] is a refusal here, unlike `VaultEdits::edit_line`.
pub fn answered(text: &str, line: usize, expected: &str, change: impl FnOnce(&str) -> Option<String>) -> Result<String, Failure> {
    let mut refused = false;
    let changed = crate::VaultEdits::edit_line(text, line, expected, |raw| {
        let line = change(raw);
        refused = line.is_none();
        line
    })?;
    if refused { Err(Failure::TaskMoved) } else { Ok(changed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> Day {
        Day::parse("2026-12-27").unwrap()
    }

    fn tasks(lines: &[&str]) -> Vec<VaultTask> {
        let parsed = lines.iter().enumerate();
        parsed.map(|(at, raw)| VaultTask { path: "Tasks/Work.md".into(), task: TaskLine::parse(raw, at, "").unwrap() }).collect()
    }

    fn statuses() -> TaskStatuses {
        TaskStatuses::from_json(
            r#"{"statusSettings":{"coreStatuses":[],"customStatuses":[{"symbol":"w","name":"Waiting","nextStatusSymbol":"x","type":"ON_HOLD"}]}}"#,
        )
    }

    #[test]
    fn the_late_tasks_are_the_ones_to_decide() {
        let tasks = tasks(&[
            "- [ ] A 📅 2026-12-10",
            "- [ ] B ⏳ 2026-11-01",
            "- [ ] C ⏳ 2026-12-01 📅 2027-01-05",
            "- [/] D 📅 2026-12-10",
            "- [w] E ⏳ 2026-12-01",
            "- [ ] F [waiting:: Sara] ⏳ 2026-12-01",
            "- [ ] G [reason:: no parts] ⏳ 2026-12-01",
            "- [x] H 📅 2026-12-10 ✅ 2026-12-10",
            "- [ ] I 📅 2026-12-27",
        ]);
        let late = GuidedReview::late(&tasks, today(), &statuses(), None);
        let said: Vec<(&str, i64)> = late.iter().map(|t| (t.task.task.text.as_str(), t.days_late)).collect();
        assert_eq!(said, [("B", 56), ("A", 17)]);
    }

    #[test]
    fn a_day_changes_only_the_late_field() {
        let day = Day::parse("2026-12-30").unwrap();
        assert_eq!(
            GuidedReview::moved("- [ ] Call ⏫ ⏳ 2026-12-06 📅 2026-12-10 ^c", day).as_deref(),
            Some("- [ ] Call ⏫ ⏳ 2026-12-06 📅 2026-12-30 ^c")
        );
        // Two spaces, and a tag after the days: every other byte stays.
        assert_eq!(GuidedReview::moved("* [ ] Call  me ⏳ 2026-12-06 #home", day).as_deref(), Some("* [ ] Call  me ⏳ 2026-12-30 #home"));
        assert_eq!(GuidedReview::moved("- [ ] Call on 2026-12-06", day), None);
        assert_eq!(GuidedReview::moved("- [ ] Call ⏳ 2026-12-06", day).as_deref(), Some("- [ ] Call ⏳ 2026-12-30"));
    }

    #[test]
    fn someday_takes_the_days_off() {
        let raw = "- [ ] Call ➕ 2026-12-01 ⏳ 2026-12-06 📅 2026-12-10";
        assert_eq!(GuidedReview::someday(raw).as_deref(), Some("- [ ] Call ➕ 2026-12-01"));
        assert_eq!(GuidedReview::someday("- [ ] Water 🔁 every week ⏳ 2026-12-06"), None);
    }

    #[test]
    fn the_lightest_day_is_the_earliest_of_the_fewest() {
        let mut lines = vec![
            "- [ ] A ⏳ 2026-12-28",
            "- [ ] B 📅 2026-12-28",
            "- [ ] C ⏳ 2026-12-29",
            "- [ ] D ⏳ 2026-12-31",
            "- [ ] E ⏳ 2027-01-02",
            "- [ ] F ⏳ 2027-01-02",
            "- [ ] G ⏳ 2027-01-02",
        ];
        assert_eq!(GuidedReview::lightest_day(&tasks(&lines), today(), &statuses()).to_string(), "2026-12-30");
        lines.push("- [ ] H ⏳ 2026-12-30");
        assert_eq!(GuidedReview::lightest_day(&tasks(&lines), today(), &statuses()).to_string(), "2027-01-01");
        assert_eq!(GuidedReview::lightest_day(&[], today(), &statuses()).to_string(), "2026-12-28");
    }

    #[test]
    fn the_shopping_list_is_not_late() {
        let mut tasks = tasks(&["- [ ] Bread ⏳ 2026-12-01"]);
        tasks[0].path = "Tasks/Shopping.md".into();
        assert_eq!(GuidedReview::late(&tasks, today(), &statuses(), None).len(), 1);
        assert!(GuidedReview::late(&tasks, today(), &statuses(), Some("Tasks/Shopping.md")).is_empty());
    }

    #[test]
    fn three_priorities_at_most() {
        let mut week =
            tasks(&["- [ ] A ⏫ 📅 2026-12-28", "- [ ] B 🔺 📅 2026-12-28", "- [ ] C ⏫ 📅 2026-12-29", "- [ ] D 📅 2026-12-29"]);
        assert!(!GuidedReview::can_choose(&week));
        week[0].task.priority = None;
        assert!(GuidedReview::can_choose(&week));
    }

    #[test]
    fn a_task_that_moved_is_refused() {
        let text = "- [ ] Call Sara ⏳ 2026-12-06\n";
        let change = |raw: &str| GuidedReview::someday(raw);
        assert_eq!(answered(text, 0, "Call Sara", change).as_deref(), Ok("- [ ] Call Sara\n"));
        assert_eq!(answered(text, 0, "Call Reza", change), Err(Failure::TaskMoved));
    }
}
