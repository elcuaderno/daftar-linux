//! The one line under a work page's title (`docs/specs/redesign.md`,
//! section 12.3): parts joined by ` · `, each a count and its noun, the noun
//! singular for 1. A part whose count is 0 is left out, but the first, which
//! is always there.

use std::collections::BTreeSet;

use crate::day::Day;
use crate::work_items::WorkItems;

/// What a page counts, for its summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageFacts {
    Inbox {
        items: usize,
        /// The day of the oldest item's dated heading.
        oldest: Option<Day>,
    },
    Today {
        day: Day,
        /// The Jalali date, when `appearance.persian_calendar` is on.
        persian: Option<String>,
        meetings: usize,
        overdue: usize,
        due: usize,
        /// The day's free time left from now, as the timeline writes it (`3h 30m`).
        free: Option<String>,
    },
    Upcoming {
        tasks: usize,
    },
    Ready {
        tasks: usize,
        notes: usize,
    },
    Waiting {
        tasks: usize,
        people: usize,
    },
    Board {
        open: usize,
        closed: usize,
        /// Closed is on: every closed task, not only the last two weeks'.
        all_closed: bool,
        /// The one note chosen, by its title.
        note: Option<String>,
    },
    Epics {
        open: usize,
        closed: usize,
    },
    JobSearch {
        going: usize,
        closed: usize,
        booked: usize,
    },
    WeeklyReview {
        from: Day,
        to: Day,
        done: usize,
        cancelled: usize,
        overdue: usize,
    },
    ReviewCards {
        due: usize,
        total: usize,
        /// During a session: the card on screen and how many.
        session: Option<(usize, usize)>,
    },
    Review {
        cards: usize,
        done: usize,
    },
    Updates {
        notes: usize,
    },
}

/// [n] and its noun: [one] for 1, else [many].
pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub struct PageHeader;

impl PageHeader {
    /// Ready's facts from [work]: its tasks, and the notes they are in.
    pub fn ready(work: &WorkItems, today: Day) -> PageFacts {
        let groups = work.ready(today);
        let notes: BTreeSet<&str> = groups.iter().map(|group| group.path.as_str()).collect();
        PageFacts::Ready { tasks: groups.iter().map(|group| group.tasks.len()).sum(), notes: notes.len() }
    }

    /// Waiting's facts from [work]: its tasks, and the people other than `Someone`.
    pub fn waiting(work: &WorkItems) -> PageFacts {
        let groups = work.waiting();
        PageFacts::Waiting {
            tasks: groups.iter().map(|group| group.tasks.len()).sum(),
            people: groups.iter().filter(|group| group.who != "Someone").count(),
        }
    }

    /// The summary of a page with [facts].
    pub fn summary(facts: &PageFacts) -> String {
        // Each part with its count; the first is kept at 0.
        let parts: Vec<(usize, String)> = match facts {
            PageFacts::Inbox { items, oldest } => vec![
                (1, count(*items, "item", "items")),
                (usize::from(oldest.is_some()), oldest.map_or_else(String::new, |d| format!("oldest {}", d.date().format("%a %-d %b")))),
            ],
            PageFacts::Today { day, persian, meetings, overdue, due, free } => {
                let date = day.date().format("%A %-d %B").to_string();
                let date = match persian {
                    Some(persian) => format!("{date} ({persian})"),
                    None => date,
                };
                vec![
                    (1, date),
                    (*meetings, count(*meetings, "meeting", "meetings")),
                    (*overdue, format!("{overdue} overdue")),
                    (*due, format!("{due} due")),
                    (usize::from(free.is_some()), free.as_ref().map_or_else(String::new, |f| format!("free {f}"))),
                ]
            }
            PageFacts::Upcoming { tasks } => vec![(1, format!("{} in 7 days", count(*tasks, "task", "tasks")))],
            PageFacts::Ready { tasks, notes } => {
                vec![
                    (1, format!("{} to do now", count(*tasks, "task", "tasks"))),
                    (*notes, format!("in {}", count(*notes, "note", "notes"))),
                ]
            }
            PageFacts::Waiting { tasks, people } => {
                vec![
                    (1, format!("{} waiting", count(*tasks, "task", "tasks"))),
                    (*people, format!("on {}", count(*people, "person", "people"))),
                ]
            }
            PageFacts::Board { open, closed, all_closed, note } => vec![
                (1, format!("{open} open")),
                (*closed, if *all_closed { format!("{closed} closed") } else { format!("{closed} closed in 14 days") }),
                (usize::from(note.is_some()), note.as_ref().map_or_else(String::new, |n| format!("in {n}"))),
            ],
            PageFacts::Epics { open, closed } => vec![(1, format!("{open} open")), (*closed, format!("{closed} closed"))],
            PageFacts::JobSearch { going, closed, booked } => {
                vec![(1, format!("{going} going")), (*closed, format!("{closed} closed")), (*booked, format!("{booked} booked in 14 days"))]
            }
            PageFacts::WeeklyReview { from, to, done, cancelled, overdue } => vec![
                (1, format!("{} to {}", from.date().format("%-d %b"), to.date().format("%-d %b"))),
                (*done, format!("{done} done")),
                (*cancelled, format!("{cancelled} cancelled")),
                (*overdue, format!("{overdue} overdue")),
            ],
            PageFacts::ReviewCards { due, total, session } => match session {
                Some((at, of)) => vec![(1, format!("{at} of {of}"))],
                None => vec![(1, format!("{due} due")), (*total, format!("{total} in the vault"))],
            },
            PageFacts::Review { cards, done } => {
                vec![(1, format!("{} due", count(*cards, "card", "cards"))), (*done, format!("{done} done this week"))]
            }
            PageFacts::Updates { notes } => vec![(
                1,
                if *notes == 1 {
                    "1 note changed since you read it".to_string()
                } else {
                    format!("{notes} notes changed since you read them")
                },
            )],
        };
        parts.into_iter().enumerate().filter(|(at, (n, _))| *at == 0 || *n > 0).map(|(_, (_, text))| text).collect::<Vec<_>>().join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OwnSettings, TaskStatuses, Upcoming, Vault, WorkItems, WorkSettings};

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn tasks(lines: &[&str]) -> Vec<crate::VaultTask> {
        lines
            .iter()
            .enumerate()
            .map(|(line, text)| crate::VaultTask {
                path: "Tasks/Personal.md".into(),
                task: crate::TaskLine::parse(text, line, "").unwrap(),
            })
            .collect()
    }

    #[test]
    fn the_summary_counts_what_the_page_shows() {
        // work-items' readyAndWaiting fixture.
        let root = tempfile::tempdir().unwrap();
        let note =
            "- [ ] a\n- [ ] b ⏳ 2026-12-02\n- [ ] c 🛫 2026-11-30\n- [w] d\n- [ ] e [waiting:: Arian]\n- [ ] f ⛔ g1\n- [ ] g 🆔 g1\n";
        std::fs::write(root.path().join("T.md"), note).unwrap();
        let index = Vault::index(root.path(), None);
        let own =
            OwnSettings::new("[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n", None);
        let work = WorkItems::new(&index, &TaskStatuses::from_settings(&own).unwrap(), &WorkSettings::default(), |_| true);
        let today = day("2026-12-01");
        assert_eq!(PageHeader::summary(&PageHeader::ready(&work, today)), "4 tasks to do now · in 1 note");
        assert_eq!(PageHeader::summary(&PageHeader::waiting(&work)), "2 tasks waiting · on 1 person");
        assert_eq!(PageHeader::summary(&PageFacts::Epics { open: 1, closed: 0 }), "1 open");
        assert_eq!(
            PageHeader::summary(&PageFacts::JobSearch { going: 3, closed: 71, booked: 1 }),
            "3 going · 71 closed · 1 booked in 14 days"
        );
        let upcoming = Upcoming::new(
            &tasks(&[
                "- [ ] e ⏳ 2026-12-02",
                "- [w] i [waiting:: Arian] ⏳ 2026-12-03",
                "- [ ] c ⏳ 2026-11-25 📅 2026-12-04",
                "- [ ] f 📅 2026-12-08",
                "- [ ] g 📅 2026-12-09",
            ]),
            today,
        );
        assert_eq!(PageHeader::summary(&PageFacts::Upcoming { tasks: upcoming.count() }), "4 tasks in 7 days");
        assert_eq!(PageHeader::summary(&PageFacts::Updates { notes: 6 }), "6 notes changed since you read them");
        assert_eq!(
            PageHeader::summary(&PageFacts::Board { open: 31, closed: 6, all_closed: false, note: None }),
            "31 open · 6 closed in 14 days"
        );
        assert_eq!(
            PageHeader::summary(&PageFacts::Board { open: 2, closed: 1, all_closed: true, note: Some("Work".into()) }),
            "2 open · 1 closed · in Work"
        );
        assert_eq!(PageHeader::summary(&PageFacts::Inbox { items: 4, oldest: Some(day("2026-11-23")) }), "4 items · oldest Mon 23 Nov");
        assert_eq!(
            PageHeader::summary(&PageFacts::WeeklyReview {
                from: day("2026-11-23"),
                to: day("2026-11-29"),
                done: 18,
                cancelled: 2,
                overdue: 3
            }),
            "23 Nov to 29 Nov · 18 done · 2 cancelled · 3 overdue"
        );
        assert_eq!(PageHeader::summary(&PageFacts::ReviewCards { due: 7, total: 212, session: None }), "7 due · 212 in the vault");
        assert_eq!(PageHeader::summary(&PageFacts::ReviewCards { due: 7, total: 212, session: Some((3, 7)) }), "3 of 7");
        assert_eq!(PageHeader::summary(&PageFacts::Review { cards: 7, done: 18 }), "7 cards due · 18 done this week");
    }

    #[test]
    fn a_zero_part_is_left_out_but_the_first() {
        assert_eq!(PageHeader::summary(&PageFacts::Ready { tasks: 0, notes: 0 }), "0 tasks to do now");
        assert_eq!(PageHeader::summary(&PageFacts::Board { open: 3, closed: 0, all_closed: false, note: None }), "3 open");
        assert_eq!(PageHeader::summary(&PageFacts::Waiting { tasks: 0, people: 0 }), "0 tasks waiting");
    }

    #[test]
    fn one_is_singular() {
        assert_eq!(PageHeader::summary(&PageFacts::Ready { tasks: 1, notes: 1 }), "1 task to do now · in 1 note");
        assert_eq!(PageHeader::summary(&PageFacts::Inbox { items: 1, oldest: None }), "1 item");
        let today = PageFacts::Today { day: day("2026-12-01"), persian: None, meetings: 1, overdue: 0, due: 0, free: None };
        assert_eq!(PageHeader::summary(&today), "Tuesday 1 December · 1 meeting");
        assert_eq!(PageHeader::summary(&PageFacts::Updates { notes: 1 }), "1 note changed since you read it");
    }

    #[test]
    fn todays_summary_names_the_day() {
        let today = |persian: Option<&str>, meetings, free: Option<&str>| PageFacts::Today {
            day: day("2026-12-01"),
            persian: persian.map(String::from),
            meetings,
            overdue: 0,
            due: 2,
            free: free.map(String::from),
        };
        assert_eq!(PageHeader::summary(&today(None, 0, None)), "Tuesday 1 December · 2 due");
        assert_eq!(PageHeader::summary(&today(Some("۱۰ آذر ۱۴۰۵"), 0, None)), "Tuesday 1 December (۱۰ آذر ۱۴۰۵) · 2 due");
        assert_eq!(PageHeader::summary(&today(None, 3, Some("3h 30m"))), "Tuesday 1 December · 3 meetings · 2 due · free 3h 30m");
    }
}
