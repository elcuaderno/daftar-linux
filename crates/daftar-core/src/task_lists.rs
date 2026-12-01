//! The open tasks of a day in Today's groups, the port of `TaskLists.groups`
//! with the shorter Today of `docs/specs/redesign.md`, section 7: Do today
//! (the overdue, the day's own and the ones in progress) and Slipped and
//! waiting. A task is in one group only.

use std::collections::BTreeMap;

use crate::day::Day;
use crate::task_status::{TaskStatuses, TaskType};
use crate::vault::VaultTask;
use crate::work_items::WorkItems;

/// Today's groups, each in the board's order (by day, then priority, then
/// where the task is) but Waiting, which is grouped by who.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Groups {
    /// A 📅 due day before today.
    pub overdue: Vec<VaultTask>,
    /// The day (📅, else ⏳) is today.
    pub today: Vec<VaultTask>,
    /// An `IN_PROGRESS` status, dated or not, that is not overdue or due today.
    pub in_progress: Vec<VaultTask>,
    /// A passed ⏳ with no 📅, not in progress, not on hold, with no
    /// `waiting` field and no reason.
    pub slipped: Vec<VaultTask>,
    /// On hold, or with a `waiting` field or a reason, with no day after
    /// today, and not in Do today: by who, `Someone` last, the oldest ⏳ first.
    pub waiting: Vec<(String, Vec<VaultTask>)>,
    /// The days up to the horizon after today.
    pub upcoming: Vec<VaultTask>,
    /// Done in the seven days to today.
    pub done_this_week: usize,
}

/// Which part of Do today a task is in, for its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoToday {
    /// `3d late`, in red.
    Overdue(i64),
    Due,
    /// The purple half circle.
    InProgress,
}

impl DoToday {
    /// The mark in front of the task's text: `3d late` for an overdue one.
    pub fn mark(self) -> Option<String> {
        match self {
            DoToday::Overdue(days) => Some(format!("{days}d late")),
            DoToday::Due | DoToday::InProgress => None,
        }
    }
}

impl Groups {
    /// The groups of [tasks] for [today], with the [days] after it as upcoming.
    pub fn new(tasks: &[VaultTask], today: Day, days: i64, statuses: &TaskStatuses) -> Groups {
        let (day, horizon, week_ago) = (today.to_string(), today.adding_days(days).to_string(), today.adding_days(-6).to_string());
        let mut groups = Groups::default();
        let mut waiting: Vec<VaultTask> = Vec::new();
        for task in tasks {
            let kind = statuses.kind(task.task.status);
            if kind.is_closed() {
                if kind == TaskType::Done && task.task.done.as_deref().is_some_and(|d| d >= week_ago.as_str() && d <= day.as_str()) {
                    groups.done_this_week += 1;
                }
                continue;
            }
            if kind == TaskType::NonTask {
                continue;
            }
            let at = task.task.day();
            let due_passed = task.task.due.as_deref().is_some_and(|d| d < day.as_str());
            if due_passed {
                groups.overdue.push(task.clone());
            } else if at == Some(day.as_str()) {
                groups.today.push(task.clone());
            } else if kind == TaskType::InProgress {
                groups.in_progress.push(task.clone());
            } else if kind == TaskType::OnHold || task.task.waiting.is_some() || task.task.reason.is_some() {
                if at.is_none_or(|d| d <= day.as_str()) {
                    waiting.push(task.clone());
                } else if at.is_some_and(|d| d <= horizon.as_str()) {
                    groups.upcoming.push(task.clone());
                }
            } else if let Some(at) = at {
                if at < day.as_str() {
                    groups.slipped.push(task.clone());
                } else if at <= horizon.as_str() {
                    groups.upcoming.push(task.clone());
                }
            }
        }
        for list in [&mut groups.overdue, &mut groups.today, &mut groups.in_progress, &mut groups.slipped, &mut groups.upcoming] {
            list.sort_by(crate::task_board::open);
        }
        let mut by_who: BTreeMap<String, (String, Vec<VaultTask>)> = BTreeMap::new();
        for task in waiting {
            let who = task.task.waiting.as_deref().map(WorkItems::waiting_name);
            // Someone sorts last, after every name.
            let key = who.as_ref().map_or_else(|| "\u{10ffff}".to_string(), |who| who.to_lowercase());
            by_who.entry(key).or_insert_with(|| (who.unwrap_or_else(|| "Someone".into()), Vec::new())).1.push(task);
        }
        groups.waiting = by_who.into_values().collect();
        for (_, tasks) in &mut groups.waiting {
            tasks.sort_by(|a, b| {
                let day = |t: &VaultTask| t.task.scheduled.clone().unwrap_or_else(|| "9999".into());
                day(a).cmp(&day(b)).then_with(|| (&a.path, a.task.line).cmp(&(&b.path, b.task.line)))
            });
        }
        groups
    }

    /// Do today in its order: the overdue, the day's own, then the ones in
    /// progress, each with the mark of its part.
    pub fn do_today(&self, today: Day) -> Vec<(VaultTask, DoToday)> {
        let late = |t: &VaultTask| {
            let due = t.task.due.as_deref().and_then(Day::parse).unwrap_or(today);
            DoToday::Overdue(due.days_to(today))
        };
        self.overdue
            .iter()
            .map(|t| (t.clone(), late(t)))
            .chain(self.today.iter().map(|t| (t.clone(), DoToday::Due)))
            .chain(self.in_progress.iter().map(|t| (t.clone(), DoToday::InProgress)))
            .collect()
    }

    /// The tasks waiting, over every who.
    pub fn waiting_count(&self) -> usize {
        self.waiting.iter().map(|(_, tasks)| tasks.len()).sum()
    }

    /// Nothing overdue, due today or in progress.
    pub fn is_calm(&self) -> bool {
        self.overdue.is_empty() && self.today.is_empty() && self.in_progress.is_empty()
    }
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A day as a row or a notice says it, the port of `RelativeDay.label`:
/// `today`, `tomorrow`, `Thu` for a day of the coming week, `12 Dec` after
/// it (with the year when it is not this one); `yesterday`, `5 days late`
/// for a [due] day that passed and `5 days ago` for any other.
pub fn relative_label(day: Day, today: Day, due: bool) -> String {
    use chrono::Datelike;
    let days = today.days_to(day);
    match days {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        2..=6 => WEEKDAYS[day.date().weekday().num_days_from_monday() as usize].into(),
        7.. => {
            let text = day.date().format("%-d %b").to_string();
            if day.date().year() == today.date().year() { text } else { format!("{text} {}", day.date().year()) }
        }
        _ => format!("{}{}", span(-days), if due { " late" } else { " ago" }),
    }
}

/// `5 days`, `3 weeks`, `4 months`: coarser as it grows.
pub fn span(days: i64) -> String {
    let (n, one, many) = if days < 14 {
        (days, "day", "days")
    } else if days < 70 {
        (days / 7, "week", "weeks")
    } else {
        (days / 30, "month", "months")
    };
    crate::page_header::count(usize::try_from(n).unwrap_or(0), one, many)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{OwnSettings, TaskLine};

    pub(crate) fn statuses() -> TaskStatuses {
        let own =
            OwnSettings::new("[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n", None);
        TaskStatuses::from_settings(&own).unwrap()
    }

    pub(crate) fn tasks(path: &str, lines: &[&str]) -> Vec<VaultTask> {
        lines.iter().enumerate().map(|(line, raw)| VaultTask { path: path.into(), task: TaskLine::parse(raw, line, "").unwrap() }).collect()
    }

    pub(crate) const SEVENTEEN: [&str; 10] = [
        "- [ ] A 📅 2026-11-28",
        "- [ ] B ⏳ 2026-12-01",
        "- [/] C",
        "- [/] D ⏳ 2026-11-25",
        "- [ ] E ⏳ 2026-11-27",
        "- [w] F [waiting:: Arian] ⏳ 2026-11-20",
        "- [ ] G [reason:: visa first] ⏳ 2026-11-26",
        "- [ ] H 📅 2026-12-03",
        "- [w] I ⏳ 2026-12-10",
        "- [ ] J",
    ];

    fn texts(list: &[VaultTask]) -> Vec<&str> {
        list.iter().map(|t| t.task.text.as_str()).collect()
    }

    #[test]
    fn do_today_lists_each_task_once() {
        let today = Day::parse("2026-12-01").unwrap();
        let groups = Groups::new(&tasks("Tasks/Personal.md", &SEVENTEEN), today, 7, &statuses());
        let do_today = groups.do_today(today);
        let listed: Vec<&str> = do_today.iter().map(|(t, _)| t.task.text.as_str()).collect();
        assert_eq!(listed, ["A", "B", "D", "C"]);
        assert_eq!(do_today[0].1.mark().as_deref(), Some("3d late"));
        assert_eq!((do_today[1].1, do_today[2].1), (DoToday::Due, DoToday::InProgress));
        assert_eq!(texts(&groups.slipped), ["E"]);
        let waiting: Vec<(&str, Vec<&str>)> = groups.waiting.iter().map(|(who, list)| (who.as_str(), texts(list))).collect();
        assert_eq!(waiting, [("Arian", vec!["F"]), ("Someone", vec!["G"])]);
        // H and I are ahead, on Upcoming; J has no day.
        assert_eq!(texts(&groups.upcoming), ["H"]);
        assert_eq!((groups.in_progress.len(), groups.slipped.len(), groups.waiting_count()), (2, 1, 2));
    }

    #[test]
    fn a_task_is_in_one_group_at_most() {
        let today = Day::parse("2026-12-01").unwrap();
        let lines = [
            "- [w] waiting and overdue 📅 2026-11-20",
            "- [/] doing and due ⏳ 2026-12-01",
            "- [ ] done [reason:: x] ⏳ 2026-11-01",
            "- [x] closed 📅 2026-11-20 ✅ 2026-11-29",
            "- [-] cancelled 📅 2026-11-20",
        ];
        let groups = Groups::new(&tasks("a.md", &lines), today, 7, &statuses());
        assert_eq!(texts(&groups.overdue), ["waiting and overdue"]);
        assert_eq!(texts(&groups.today), ["doing and due"]);
        assert_eq!(groups.waiting_count(), 1);
        assert_eq!(groups.done_this_week, 1);
    }

    #[test]
    fn a_day_is_said_as_near_as_it_is() {
        let today = Day::parse("2026-10-26").unwrap();
        let day = |d: &str| Day::parse(d).unwrap();
        assert_eq!(relative_label(day("2026-10-28"), today, false), "Wed");
        assert_eq!(relative_label(day("2026-10-27"), today, false), "tomorrow");
        assert_eq!(relative_label(day("2026-11-12"), today, false), "12 Nov");
        assert_eq!(relative_label(day("2027-01-02"), today, false), "2 Jan 2027");
        assert_eq!(relative_label(day("2026-10-21"), today, true), "5 days late");
        assert_eq!(relative_label(day("2026-09-01"), today, false), "7 weeks ago");
    }
}
