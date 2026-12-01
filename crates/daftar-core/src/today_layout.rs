//! What the Today page draws, and in which order (`docs/specs/redesign.md`,
//! section 7), the port of `TodayLayout.swift`: the four parts of the short
//! Today, or every section of the full one (`[today] layout`), the chips
//! under the summary and the links row at the bottom. Pure, so the order is
//! one rule with tests, not a view's `if`s.

use std::collections::BTreeSet;

use chrono::NaiveDateTime;

use crate::config::ConfigFile;
use crate::day::Day;
use crate::job_search::{Application, JobSearch};

/// `[today] layout`: `"full"` keeps every section; anything else is short.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    #[default]
    Short,
    Full,
}

impl Layout {
    /// `today.layout` of [file], the settings in use.
    pub fn of(file: &ConfigFile) -> Layout {
        match file.string("today.layout").as_deref() {
            Some("full") => Layout::Full,
            _ => Layout::Short,
        }
    }
}

/// A part of the page, in no order of its own: `sections` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Timeline,
    /// The one card in place of Do today (or, full, of Overdue, Due today
    /// and In progress) when it is empty.
    Calm,
    DoToday,
    Jobs,
    SlippedWaiting,
    Links,
    // The full layout's own cards.
    Overdue,
    Today,
    InProgress,
    Meetings,
    Slipped,
    Waiting,
    Upcoming,
    Review,
    Holidays,
}

impl Section {
    /// The id its folds are kept by (`TodayFolds`).
    pub fn id(self) -> &'static str {
        match self {
            Section::Timeline => "timeline",
            Section::Calm => "calm",
            Section::DoToday => "doToday",
            Section::Jobs => "jobs",
            Section::SlippedWaiting => "slippedWaiting",
            Section::Links => "links",
            Section::Overdue => "overdue",
            Section::Today => "today",
            Section::InProgress => "inProgress",
            Section::Meetings => "meetings",
            Section::Slipped => "slipped",
            Section::Waiting => "waiting",
            Section::Upcoming => "upcoming",
            Section::Review => "review",
            Section::Holidays => "holidays",
        }
    }
}

/// The numbers the page is laid out from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// The day has a timeline: a week note for it, or a task with a time.
    pub timeline: bool,
    /// The vault has a folder of week notes.
    pub calendar: bool,
    /// The meetings with a link to join that have not ended.
    pub joinable: usize,
    pub overdue: usize,
    pub today: usize,
    pub in_progress: usize,
    pub slipped: usize,
    pub waiting: usize,
    pub upcoming: usize,
    /// The holidays and feasts ahead.
    pub holidays: usize,
    /// The vault has applications, and the focus shows the job search.
    pub jobs: bool,
}

impl Counts {
    pub fn is_calm(&self) -> bool {
        self.overdue == 0 && self.today == 0 && self.in_progress == 0
    }
}

/// The parts of the page, top to bottom.
pub fn sections(counts: &Counts, layout: Layout) -> Vec<Section> {
    let mut out = Vec::new();
    match layout {
        Layout::Short => {
            if counts.timeline {
                out.push(Section::Timeline);
            } else if counts.calendar {
                out.push(Section::Meetings);
            }
            out.push(if counts.is_calm() { Section::Calm } else { Section::DoToday });
            if counts.jobs {
                out.push(Section::Jobs);
            }
            if counts.slipped + counts.waiting > 0 {
                out.push(Section::SlippedWaiting);
            }
            out.push(Section::Links);
        }
        Layout::Full => {
            if counts.timeline {
                out.push(Section::Timeline);
            }
            if counts.is_calm() {
                out.push(Section::Calm);
            } else {
                for (n, section) in
                    [(counts.overdue, Section::Overdue), (counts.today, Section::Today), (counts.in_progress, Section::InProgress)]
                {
                    if n > 0 {
                        out.push(section);
                    }
                }
            }
            if counts.calendar && (!counts.timeline || counts.joinable > 0) {
                out.push(Section::Meetings);
            }
            for (n, section) in
                [(counts.slipped, Section::Slipped), (counts.waiting, Section::Waiting), (counts.upcoming, Section::Upcoming)]
            {
                if n > 0 {
                    out.push(section);
                }
            }
            if counts.jobs {
                out.push(Section::Jobs);
            }
            out.push(Section::Review);
            if counts.holidays > 0 {
                out.push(Section::Holidays);
            }
        }
    }
    out
}

/// A chip under the summary: what it says, and the part a click goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    pub text: String,
    /// `None` for a holiday, and for the cards due, which open Review Cards.
    pub target: Option<Section>,
}

/// The chips, each left out at 0: in progress, slipped, waiting, the cards
/// due, then today's own holidays and feasts by their titles.
pub fn chips(in_progress: usize, slipped: usize, waiting: usize, cards: usize, holidays: &[&str]) -> Vec<Chip> {
    let mut out = Vec::new();
    let mut add = |n: usize, text: String, target: Option<Section>| {
        if n > 0 {
            out.push(Chip { text, target });
        }
    };
    add(in_progress, format!("{in_progress} in progress"), Some(Section::DoToday));
    add(slipped, format!("{slipped} slipped"), Some(Section::SlippedWaiting));
    add(waiting, format!("{waiting} waiting"), Some(Section::SlippedWaiting));
    add(cards, format!("{} due", crate::page_header::count(cards, "card", "cards")), None);
    out.extend(holidays.iter().map(|title| Chip { text: (*title).to_string(), target: None }));
    out
}

/// The folder the weekly reviews are written in.
pub const REVIEWS: &str = "Reviews";

/// The days of a review named `<from> to <to>.md`.
pub fn review_span(path: &str) -> Option<(Day, Day)> {
    let name = path.rsplit('/').next()?.strip_suffix(".md")?;
    let (from, to) = name.split_once(" to ")?;
    Some((Day::parse(from)?, Day::parse(to)?))
}

/// The newest review in `Reviews/`, by the last day it covers.
pub fn newest_review<'a>(files: impl IntoIterator<Item = &'a String>) -> Option<(String, Day, Day)> {
    let prefix = format!("{}/", REVIEWS.to_lowercase());
    let mut best: Option<(String, Day, Day)> = None;
    for file in files {
        let lower = file.to_lowercase();
        let Some(rest) = lower.strip_prefix(&prefix) else { continue };
        if rest.contains('/') {
            continue;
        }
        let Some((from, to)) = review_span(file) else { continue };
        if best.as_ref().is_none_or(|(path, _, last)| to > *last || (to == *last && file < path)) {
            best = Some((file.clone(), from, to));
        }
    }
    best
}

/// The weekly review's link: `Weekly review · 21 to 27 Nov`.
pub fn review_link(from: Day, to: Day) -> String {
    let (a, b) = (from.date(), to.date());
    let span = if a.format("%m%Y").to_string() == b.format("%m%Y").to_string() {
        format!("{} to {}", a.format("%-d"), b.format("%-d %b"))
    } else {
        format!("{} to {}", a.format("%-d %b"), b.format("%-d %b"))
    };
    format!("Weekly review · {span}")
}

/// The days after today the holidays link looks.
pub const HOLIDAY_DAYS: i64 = 45;

/// The holidays link: the first of [ahead] (the holidays and feasts after
/// today, in date order, by their titles) as `Next holiday: Constitution
/// Day, Sun 6 Dec`, with `+N` for the others; `None` when there are none.
pub fn holiday_link(ahead: &[(Day, &str)]) -> Option<String> {
    let (day, title) = ahead.first()?;
    let more = if ahead.len() > 1 { format!(" +{}", ahead.len() - 1) } else { String::new() };
    Some(format!("Next holiday: {title}, {}{more}", day.date().format("%a %-d %b")))
}

/// Today's part of the job search (section 7.1, part 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobPart<'a> {
    /// The next booked event, and how many more are booked.
    Next { application: &'a Application, more: usize },
    /// The vault has applications, and none is booked.
    NothingBooked,
}

impl<'a> JobPart<'a> {
    /// The part from [now] on; `None` when the vault has no application.
    pub fn of(jobs: &'a JobSearch, now: NaiveDateTime) -> Option<JobPart<'a>> {
        if jobs.applications.is_empty() {
            return None;
        }
        let ahead = jobs.upcoming(now, None);
        Some(match ahead.split_first() {
            Some((first, rest)) => JobPart::Next { application: first, more: rest.len() },
            None => JobPart::NothingBooked,
        })
    }
}

/// Whether the job search's part is shown under a focus: with none, or
/// with the area that takes the job search ([jobs_area]).
pub fn shows_jobs(focus: Option<&crate::areas::Scope>, jobs_area: Option<&str>) -> bool {
    match focus {
        None => true,
        Some(crate::areas::Scope::Area(id)) => jobs_area == Some(id.as_str()),
        Some(crate::areas::Scope::NoArea) => false,
    }
}

/// The holidays of [ahead] that fall on [day], by their titles, once each.
pub fn holidays_on<'a>(ahead: &[(Day, &'a str)], day: Day) -> Vec<&'a str> {
    let mut seen = BTreeSet::new();
    ahead.iter().filter(|(d, title)| *d == day && seen.insert(*title)).map(|(_, title)| *title).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::{Areas, Scope};
    use crate::task_lists::Groups;
    use crate::{JobKeys, OwnSettings, TaskLine, TaskStatuses, Vault, VaultTask};

    fn counts(groups: &Groups, timeline: bool, jobs: bool) -> Counts {
        Counts {
            timeline,
            calendar: true,
            joinable: 0,
            overdue: groups.overdue.len(),
            today: groups.today.len(),
            in_progress: groups.in_progress.len(),
            slipped: groups.slipped.len(),
            waiting: groups.waiting_count(),
            upcoming: groups.upcoming.len(),
            holidays: 0,
            jobs,
        }
    }

    fn statuses() -> TaskStatuses {
        let own =
            OwnSettings::new("[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n", None);
        TaskStatuses::from_settings(&own).unwrap()
    }

    fn tasks(path: &str, lines: &[&str]) -> Vec<VaultTask> {
        lines.iter().enumerate().map(|(line, raw)| VaultTask { path: path.into(), task: TaskLine::parse(raw, line, "").unwrap() }).collect()
    }

    fn today() -> Day {
        Day::parse("2026-12-01").unwrap()
    }

    #[test]
    fn the_short_today_has_its_parts_in_order() {
        use Section::*;
        let busy = Groups::new(
            &tasks("a.md", &["- [ ] a 📅 2026-11-20", "- [ ] b 📅 2026-11-21", "- [ ] c ⏳ 2026-11-22"]),
            today(),
            7,
            &statuses(),
        );
        assert_eq!(sections(&counts(&busy, true, true), Layout::Short), [Timeline, DoToday, Jobs, SlippedWaiting, Links]);
        let calm = Groups::default();
        assert_eq!(sections(&counts(&calm, true, true), Layout::Short), [Timeline, Calm, Jobs, Links]);
        assert_eq!(sections(&counts(&calm, false, true), Layout::Short), [Meetings, Calm, Jobs, Links]);
        assert_eq!(sections(&counts(&busy, true, false), Layout::Short), [Timeline, DoToday, SlippedWaiting, Links]);
        // The full layout is the Mac's 0.32.2 order for the same counts.
        assert_eq!(sections(&counts(&busy, true, true), Layout::Full), [Timeline, Overdue, Slipped, Jobs, Review]);
        let mut no_calendar = counts(&calm, false, false);
        no_calendar.calendar = false;
        assert_eq!(sections(&no_calendar, Layout::Short), [Calm, Links]);
    }

    #[test]
    fn the_focus_narrows_today() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        write("Tasks/Personal.md", &(crate::task_lists::tests::SEVENTEEN.join("\n") + "\n"));
        write("Tasks/HatchUp.md", "- [ ] K 📅 2026-12-01\n");
        let index = Vault::index(root.path(), None);
        let areas = Areas::of(crate::areas::tests::VAULT_AREAS);
        let all = index.tasks();
        let hatchup = Scope::Area("hatchup".into());
        let groups = Groups::new(&areas.narrowed(&hatchup, &all, &index), today(), 7, &statuses());
        let listed: Vec<String> = groups.do_today(today()).into_iter().map(|(t, _)| t.task.text).collect();
        assert_eq!(listed, ["K"]);
        assert!(groups.slipped.is_empty() && groups.waiting.is_empty());
        let jobs_area = areas.list().iter().find(|a| a.jobs).map(|a| a.id.as_str());
        assert!(!shows_jobs(Some(&hatchup), jobs_area));
        assert!(shows_jobs(Some(&Scope::Area("jobs".into())), jobs_area));
        assert!(shows_jobs(None, jobs_area));
    }

    #[test]
    fn the_job_part_says_when_nothing_is_booked() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap().and_hms_opt(9, 0, 0).unwrap();
        write("Companies/Acme/Acme.md", "---\njob_stage: interviewing\njob_next: 2026-11-10T15:30\n---\n");
        let jobs = |root: &std::path::Path| JobSearch::new(&Vault::index(root, None), &JobKeys::default(), |_| true);
        let past = jobs(root.path());
        assert_eq!(JobPart::of(&past, now), Some(JobPart::NothingBooked));
        write("Companies/Globex/Globex.md", "---\njob_stage: screening\njob_next: 2026-12-09T14:00\n---\n");
        let ahead = jobs(root.path());
        match JobPart::of(&ahead, now) {
            Some(JobPart::Next { application, more }) => assert_eq!((application.company.as_str(), more), ("Globex", 0)),
            other => panic!("{other:?}"),
        }
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(JobPart::of(&jobs(empty.path()), now), None);
    }

    #[test]
    fn the_links_name_the_newest_review() {
        let files: Vec<String> = [
            "Reviews/2026-11-14 to 2026-11-20.md",
            "Reviews/2026-11-21 to 2026-11-27.md",
            "Reviews/Old/2026-11-28 to 2026-12-04.md",
            "Notes.md",
        ]
        .map(String::from)
        .to_vec();
        let (path, from, to) = newest_review(&files).unwrap();
        assert_eq!(path, "Reviews/2026-11-21 to 2026-11-27.md");
        assert_eq!(review_link(from, to), "Weekly review · 21 to 27 Nov");
        assert_eq!(review_link(Day::parse("2026-11-28").unwrap(), Day::parse("2026-12-04").unwrap()), "Weekly review · 28 Nov to 4 Dec");
        assert_eq!(newest_review(&["Notes.md".to_string()]), None);
        let six = Day::parse("2026-12-06").unwrap();
        let eight = Day::parse("2026-12-08").unwrap();
        assert_eq!(
            holiday_link(&[(six, "Constitution Day"), (eight, "Immaculate Conception")]).unwrap(),
            "Next holiday: Constitution Day, Sun 6 Dec +1"
        );
        assert_eq!(holiday_link(&[]), None);
    }

    #[test]
    fn the_layout_is_the_setting() {
        let layout = |text: &str| Layout::of(&ConfigFile::new(text));
        assert_eq!(layout("[today]\nlayout = \"full\"\n"), Layout::Full);
        for short in ["[today]\nlayout = \"Full\"\n", "[today]\nlayout = \"compact\"\n", ""] {
            assert_eq!(layout(short), Layout::Short, "{short}");
        }
    }

    #[test]
    fn the_chips_name_what_waits() {
        let groups = Groups::new(&tasks("Tasks/Personal.md", &crate::task_lists::tests::SEVENTEEN), today(), 7, &statuses());
        let texts: Vec<String> =
            chips(groups.in_progress.len(), groups.slipped.len(), groups.waiting_count(), 0, &[]).into_iter().map(|c| c.text).collect();
        assert_eq!(texts, ["2 in progress", "1 slipped", "2 waiting"]);
        let more: Vec<String> = chips(0, 0, 0, 1, &["Constitution Day"]).into_iter().map(|c| c.text).collect();
        assert_eq!(more, ["1 card due", "Constitution Day"]);
    }
}
