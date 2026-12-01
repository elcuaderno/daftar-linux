//! Upcoming: what comes in the next seven days (`docs/specs/redesign.md`,
//! section 5). The open tasks whose day (📅, else ⏳) is from tomorrow to
//! the seventh day after today, one group a day. The overdue and slipped
//! tasks are Today's, so a task is never on both pages. The app's page and
//! `daftar-cli tasks --upcoming` list them.

use crate::day::Day;
use crate::due_tasks::AHEAD_DAYS;
use crate::task_line::TaskLine;
use crate::vault::VaultTask;

/// One day of Upcoming that has a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingDay {
    pub day: Day,
    /// `Tomorrow`, else the weekday and the date: `Thursday, 3 December`.
    pub title: String,
    /// The tasks with 📅 that day first, then those with only ⏳; then by
    /// priority, the note's path and the line.
    pub tasks: Vec<VaultTask>,
}

/// The next seven days, each day that has a task in date order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Upcoming {
    pub days: Vec<UpcomingDay>,
}

impl Upcoming {
    /// The open ones of [tasks] (as the vault's statuses type them) whose
    /// day is after [today] and no later than `AHEAD_DAYS` after it. A
    /// repeating task is the occurrence its line writes; nothing is
    /// computed ahead.
    pub fn new(tasks: &[VaultTask], today: Day) -> Upcoming {
        let (first, last) = (today.adding_days(1).to_string(), Self::last_day(today).to_string());
        let mut open: Vec<&VaultTask> = tasks
            .iter()
            .filter(|t| !TaskLine::is_closed(t.task.status))
            .filter(|t| t.task.day().is_some_and(|d| d >= first.as_str() && d <= last.as_str()))
            .collect();
        open.sort_by(|a, b| {
            let dated = |t: &VaultTask| t.task.due.is_none();
            a.task
                .day()
                .cmp(&b.task.day())
                .then_with(|| dated(a).cmp(&dated(b)))
                .then_with(|| crate::task_board::rank(a.task.priority.as_deref()).cmp(&crate::task_board::rank(b.task.priority.as_deref())))
                .then_with(|| (&a.path, a.task.line).cmp(&(&b.path, b.task.line)))
        });
        let mut days: Vec<UpcomingDay> = Vec::new();
        for task in open {
            let Some(day) = task.task.day().and_then(Day::parse) else { continue };
            match days.last_mut() {
                Some(last) if last.day == day => last.tasks.push(task.clone()),
                _ => days.push(UpcomingDay { day, title: Self::title(day, today), tasks: vec![task.clone()] }),
            }
        }
        Upcoming { days }
    }

    /// The last day Upcoming shows: the seventh after [today].
    pub fn last_day(today: Day) -> Day {
        today.adding_days(AHEAD_DAYS)
    }

    /// A day's title: `Tomorrow` the day after [today], else `Thursday, 3 December`.
    pub fn title(day: Day, today: Day) -> String {
        if day == today.adding_days(1) {
            return "Tomorrow".into();
        }
        day.date().format("%A, %-d %B").to_string()
    }

    /// How many tasks the days hold.
    pub fn count(&self) -> usize {
        self.days.iter().map(|d| d.tasks.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasks(lines: &[&str]) -> Vec<VaultTask> {
        lines
            .iter()
            .enumerate()
            .map(|(line, text)| VaultTask { path: "Tasks/Personal.md".into(), task: TaskLine::parse(text, line, "").unwrap() })
            .collect()
    }

    fn today() -> Day {
        Day::parse("2026-12-01").unwrap()
    }

    #[test]
    fn upcoming_is_the_next_seven_days() {
        let upcoming = Upcoming::new(
            &tasks(&[
                "- [ ] a 📅 2026-11-30",
                "- [ ] b ⏳ 2026-11-28",
                "- [ ] c ⏳ 2026-11-25 📅 2026-12-04",
                "- [ ] d 📅 2026-12-01",
                "- [ ] e ⏳ 2026-12-02",
                "- [ ] f 📅 2026-12-08",
                "- [ ] g 📅 2026-12-09",
                "- [x] h 📅 2026-12-03 ✅ 2026-11-30",
                "- [w] i [waiting:: Arian] ⏳ 2026-12-03",
                "- [ ] j 🛫 2026-12-05",
            ]),
            today(),
        );
        let days: Vec<(String, &str, Vec<&str>)> = upcoming
            .days
            .iter()
            .map(|d| (d.day.to_string(), d.title.as_str(), d.tasks.iter().map(|t| t.task.text.as_str()).collect()))
            .collect();
        assert_eq!(
            days,
            [
                ("2026-12-02".to_string(), "Tomorrow", vec!["e"]),
                ("2026-12-03".to_string(), "Thursday, 3 December", vec!["i"]),
                ("2026-12-04".to_string(), "Friday, 4 December", vec!["c"]),
                ("2026-12-08".to_string(), "Tuesday, 8 December", vec!["f"]),
            ]
        );
        assert_eq!(upcoming.count(), 4);
    }

    #[test]
    fn inside_a_day_the_due_tasks_come_first() {
        let upcoming = Upcoming::new(
            &tasks(&["- [ ] p ⏳ 2026-12-02", "- [ ] q 📅 2026-12-02", "- [ ] r 🔼 📅 2026-12-02", "- [ ] s ⏫ ⏳ 2026-12-02"]),
            today(),
        );
        let texts: Vec<&str> = upcoming.days[0].tasks.iter().map(|t| t.task.text.as_str()).collect();
        assert_eq!(texts, ["r", "q", "s", "p"]);
    }

    #[test]
    fn nothing_coming_is_no_day() {
        let upcoming = Upcoming::new(&tasks(&["- [ ] Later 📅 2027-01-01", "- [ ] Undated"]), today());
        assert!(upcoming.is_empty());
        assert_eq!(upcoming.count(), 0);
        assert_eq!(Upcoming::last_day(today()).to_string(), "2026-12-08");
    }
}
