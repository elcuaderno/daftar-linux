//! The places: the pages a window shows instead of a note, in the order
//! every app lists them, with the `[sidebar]` table of `.daftar.toml` that
//! hides rows, the `daftar://open?path=` names that open them, and the
//! count each row shows (`docs/specs/redesign.md`, sections 2.6 and 3).
//! A place is a view of what the vault holds; nothing here writes it.

use chrono::Datelike;

use std::collections::HashMap;

use crate::areas::{Areas, JobNotes, Scope};
use crate::commands::CommandTable;
use crate::config::ConfigFile;
use crate::day::Day;
use crate::due_tasks::DueTasks;
use crate::inbox::Inbox;
use crate::job_search::{JobKeys, JobSearch};
use crate::settings::Platform;
use crate::task_status::TaskStatuses;
use crate::vault::{VaultIndex, VaultTask};
use crate::work_items::WorkItems;

/// The four groups of places, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Now,
    Work,
    Areas,
    Notes,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Now, Section::Work, Section::Areas, Section::Notes];

    pub fn title(self) -> &'static str {
        match self {
            Section::Now => "Now",
            Section::Work => "Work",
            Section::Areas => "Areas",
            Section::Notes => "Notes",
        }
    }
}

/// A row of the sidebar (or of Android's drawer).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Place {
    Inbox,
    Today,
    Upcoming,
    Tasks,
    JobSearch,
    Review,
    /// An area by its id; `None` is No area.
    Area(Option<String>),
    Bookmarks,
    Updates,
    Files,
    Tags,
}

impl Place {
    /// The places that are no area, in their order.
    pub const FIXED: [Place; 10] = [
        Place::Inbox,
        Place::Today,
        Place::Upcoming,
        Place::Tasks,
        Place::JobSearch,
        Place::Review,
        Place::Bookmarks,
        Place::Updates,
        Place::Files,
        Place::Tags,
    ];

    /// Its name in links, settings and tests: `job-search`, `area:hatchup`, `area:none`.
    pub fn id(&self) -> String {
        match self {
            Place::Area(Some(id)) => format!("area:{id}"),
            Place::Area(None) => "area:none".into(),
            fixed => fixed.fixed_id().into(),
        }
    }

    fn fixed_id(&self) -> &'static str {
        match self {
            Place::Inbox => "inbox",
            Place::Today => "today",
            Place::Upcoming => "upcoming",
            Place::Tasks => "tasks",
            Place::JobSearch => "job-search",
            Place::Review => "review",
            Place::Area(_) => "area",
            Place::Bookmarks => "bookmarks",
            Place::Updates => "updates",
            Place::Files => "files",
            Place::Tags => "tags",
        }
    }

    /// The place [id] names, case-insensitively; `None` for no place.
    pub fn parse(id: &str) -> Option<Place> {
        let id = id.trim().to_lowercase();
        if let Some(area) = id.strip_prefix("area:") {
            return match area {
                "" => None,
                "none" => Some(Place::Area(None)),
                area => Some(Place::Area(Some(area.to_string()))),
            };
        }
        Place::FIXED.into_iter().find(|p| p.fixed_id() == id)
    }

    /// The row's title; an area's is its name, which the areas give.
    pub fn title(&self) -> &'static str {
        match self {
            Place::Inbox => "Inbox",
            Place::Today => "Today",
            Place::Upcoming => "Upcoming",
            Place::Tasks => "Tasks",
            Place::JobSearch => "Job Search",
            Place::Review => "Review",
            Place::Area(Some(_)) => "",
            Place::Area(None) => "No area",
            Place::Bookmarks => "Bookmarks",
            Place::Updates => "Updates",
            Place::Files => "Files",
            Place::Tags => "Tags",
        }
    }

    pub fn section(&self) -> Section {
        match self {
            Place::Inbox | Place::Today | Place::Upcoming => Section::Now,
            Place::Tasks | Place::JobSearch | Place::Review => Section::Work,
            Place::Area(_) => Section::Areas,
            Place::Bookmarks | Place::Updates | Place::Files | Place::Tags => Section::Notes,
        }
    }

    /// The key of its icon in the icon table (section 11.3); an area draws its badge.
    pub fn icon(&self) -> Option<&'static str> {
        match self {
            Place::Inbox => Some("inbox"),
            Place::Today => Some("today"),
            Place::Upcoming => Some("upcoming"),
            Place::Tasks => Some("ready"),
            Place::JobSearch => Some("jobs"),
            Place::Review => Some("cards"),
            Place::Updates => Some("updates"),
            Place::Area(_) | Place::Bookmarks | Place::Files | Place::Tags => None,
        }
    }

    /// The command of the table that goes to it, when it has one.
    pub fn command(&self) -> Option<&'static str> {
        match self {
            Place::Inbox => Some("go.inbox"),
            Place::Today => Some("go.today"),
            Place::Upcoming => Some("go.upcoming"),
            Place::Tasks => Some("go.tasks"),
            Place::JobSearch => Some("go.job-search"),
            Place::Review => Some("go.review"),
            Place::Updates => Some("go.updates"),
            Place::Area(_) | Place::Bookmarks | Place::Files | Place::Tags => None,
        }
    }

    /// Whether [platform] has built the place's page: its command is not
    /// for later there. A place with no command is always there.
    pub fn is_built(&self, platform: Platform, table: &CommandTable) -> bool {
        self.command().and_then(|id| table.get(id)).is_none_or(|c| !c.is_later(platform))
    }
}

/// The task views the Tasks place shows one at a time, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskView {
    Ready,
    Waiting,
    Board,
    Epics,
}

impl TaskView {
    pub const ALL: [TaskView; 4] = [TaskView::Ready, TaskView::Waiting, TaskView::Board, TaskView::Epics];

    pub fn id(self) -> &'static str {
        match self {
            TaskView::Ready => "ready",
            TaskView::Waiting => "waiting",
            TaskView::Board => "board",
            TaskView::Epics => "epics",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            TaskView::Ready => "Ready",
            TaskView::Waiting => "Waiting",
            TaskView::Board => "Board",
            TaskView::Epics => "Epics",
        }
    }
}

/// What `daftar://open?path=<id>` opens (section 3.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Inbox,
    Today,
    Upcoming,
    /// The Tasks place, at the view last shown in the window.
    Tasks,
    View(TaskView),
    JobSearch,
    Review,
    WeeklyReview,
    ReviewCards,
    Updates,
}

impl Destination {
    pub const ALL: [Destination; 13] = [
        Destination::Inbox,
        Destination::Today,
        Destination::Upcoming,
        Destination::Tasks,
        Destination::View(TaskView::Ready),
        Destination::View(TaskView::Waiting),
        Destination::View(TaskView::Board),
        Destination::View(TaskView::Epics),
        Destination::JobSearch,
        Destination::Review,
        Destination::WeeklyReview,
        Destination::ReviewCards,
        Destination::Updates,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Destination::Inbox => "inbox",
            Destination::Today => "today",
            Destination::Upcoming => "upcoming",
            Destination::Tasks => "tasks",
            Destination::View(view) => view.id(),
            Destination::JobSearch => "job-search",
            Destination::Review => "review",
            Destination::WeeklyReview => "weekly-review",
            Destination::ReviewCards => "review-cards",
            Destination::Updates => "updates",
        }
    }

    /// The place a link's `path` names, the old names too (`jobs` is
    /// Job Search, `drill` Review Cards); else the words that say there
    /// is none: `No place is called “nope”.`
    pub fn parse(id: &str) -> Result<Destination, String> {
        let id = id.trim();
        let named = match id {
            "jobs" => Some(Destination::JobSearch),
            "drill" => Some(Destination::ReviewCards),
            id => Destination::ALL.into_iter().find(|d| d.id() == id),
        };
        named.ok_or_else(|| format!("No place is called “{id}”."))
    }

    pub fn title(self) -> &'static str {
        match self {
            Destination::Inbox => "Inbox",
            Destination::Today => "Today",
            Destination::Upcoming => "Upcoming",
            Destination::Tasks => "Tasks",
            Destination::View(view) => view.title(),
            Destination::JobSearch => "Job Search",
            Destination::Review => "Review",
            Destination::WeeklyReview => "Weekly Review",
            Destination::ReviewCards => "Review Cards",
            Destination::Updates => "Updates",
        }
    }

    /// The command of the table that opens it.
    pub fn command(self) -> &'static str {
        match self {
            Destination::Inbox => "go.inbox",
            Destination::Today => "go.today",
            Destination::Upcoming => "go.upcoming",
            Destination::Tasks => "go.tasks",
            Destination::View(TaskView::Ready) => "go.ready",
            Destination::View(TaskView::Waiting) => "go.waiting",
            Destination::View(TaskView::Board) => "go.board",
            Destination::View(TaskView::Epics) => "go.epics",
            Destination::JobSearch => "go.job-search",
            Destination::Review => "go.review",
            Destination::WeeklyReview => "go.weekly-review",
            Destination::ReviewCards => "go.review-cards",
            Destination::Updates => "go.updates",
        }
    }

    /// Whether [platform] has built its page: its command is not for later there.
    pub fn is_built(self, platform: Platform, table: &CommandTable) -> bool {
        table.get(self.command()).is_some_and(|c| c.is_on(platform) && !c.is_later(platform))
    }

    /// The notice of a place the app has not built, which opens Today:
    /// `Job Search is not in Daftar for Linux yet`.
    pub fn not_built(self, app: &str) -> String {
        format!("{} is not in Daftar for {app} yet", self.title())
    }
}

/// The `[sidebar]` table: the rows hidden, and whether Tags starts folded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sidebar {
    /// Place ids (`upcoming`) and areas (`area:bitbarg`), as written, in small letters.
    pub hidden: Vec<String>,
    pub tags_folded: bool,
}

impl Default for Sidebar {
    fn default() -> Sidebar {
        Sidebar { hidden: Vec::new(), tags_folded: true }
    }
}

impl Sidebar {
    /// `sidebar.hidden` and `sidebar.tags_folded` of [file], the settings in
    /// use; a value of the wrong type is the default.
    pub fn of(file: &ConfigFile) -> Sidebar {
        let hidden = file.strings("sidebar.hidden").unwrap_or_default();
        Sidebar {
            hidden: hidden.into_iter().map(|id| id.trim().to_lowercase()).filter(|id| Place::parse(id).is_some()).collect(),
            tags_folded: file.bool("sidebar.tags_folded").unwrap_or(true),
        }
    }

    pub fn hides(&self, place: &Place) -> bool {
        self.hidden.contains(&place.id())
    }

    /// The sections with their rows, in order: the places [built] keeps
    /// and this table does not hide, the [areas] by their order and No
    /// area after them. A section with no row left is not there, and with
    /// no area there is no Areas section at all.
    pub fn sections(&self, areas: &[String], built: impl Fn(&Place) -> bool) -> Vec<(Section, Vec<Place>)> {
        let mut places: Vec<Place> = Vec::new();
        for place in Place::FIXED {
            if place == Place::Bookmarks && !areas.is_empty() {
                places.extend(areas.iter().map(|id| Place::Area(Some(id.clone()))));
                places.push(Place::Area(None));
            }
            places.push(place);
        }
        Section::ALL
            .into_iter()
            .map(|section| {
                let rows: Vec<Place> = places.iter().filter(|p| p.section() == section && built(p) && !self.hides(p)).cloned().collect();
                (section, rows)
            })
            .filter(|(_, rows)| !rows.is_empty())
            .collect()
    }
}

/// What the rows count (section 3.2). A count of 0 draws nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaceCounts {
    /// The items of the inbox note.
    pub inbox: usize,
    /// The overdue and the due today, as `DueTasks` reads them.
    pub today: usize,
    /// The Ready list, by task.
    pub tasks: usize,
    /// The Waiting view's tasks, on its child row.
    pub waiting: usize,
    /// The applications whose stage is going: neither waiting nor closed.
    pub job_search: usize,
    /// The Review Cards due now.
    pub review: usize,
    /// This week's review is not in the vault yet: the Review row's dot.
    pub review_dot: bool,
    /// The notes changed since they were last read.
    pub updates: usize,
    /// Each area's open tasks, in the areas' order, whatever the focus.
    pub areas: Vec<usize>,
    /// The open tasks of the notes no area claims.
    pub no_area: usize,
}

/// What the counts are read from: the vault's index and its tasks as the
/// lists show them, and what the app keeps of its own.
pub struct CountFacts<'a> {
    pub today: Day,
    pub index: &'a VaultIndex,
    /// The open and closed tasks the lists show.
    pub tasks: &'a [VaultTask],
    pub work: &'a WorkItems,
    pub jobs: &'a JobSearch,
    pub job_keys: &'a JobKeys,
    /// The Review Cards due now, from the drill's state.
    pub cards_due: usize,
    /// The notes changed on disk since they were last read.
    pub updated: usize,
    pub areas: &'a Areas,
    /// The focus, which narrows Today's and Tasks' counts.
    pub focus: Option<&'a Scope>,
    pub statuses: &'a TaskStatuses,
}

impl PlaceCounts {
    /// The counts of [facts], with the inbox note's [inbox] text (`None`
    /// when there is no inbox note, which is 0).
    pub fn new(facts: &CountFacts, inbox: Option<&str>) -> PlaceCounts {
        let jobs = JobNotes::of(facts.index);
        let mut held: HashMap<String, bool> = HashMap::new();
        let mut holds = |path: &str| -> bool {
            match facts.focus {
                None => true,
                Some(scope) => *held.entry(path.to_string()).or_insert_with(|| facts.areas.holds(scope, path, &jobs)),
            }
        };
        let narrowed: Vec<VaultTask> = facts.tasks.iter().filter(|t| holds(&t.path)).cloned().collect();
        let due = DueTasks::new(&narrowed, facts.today);
        let going = facts
            .jobs
            .applications
            .iter()
            .filter(|a| !a.closed && !facts.job_keys.waiting.iter().any(|stage| stage.eq_ignore_ascii_case(&a.stage)))
            .count();
        let work = facts.work.tasks();
        let (areas, no_area) = facts.areas.open_counts(facts.tasks, facts.index, facts.statuses);
        PlaceCounts {
            inbox: inbox.map_or(0, |text| Inbox::items(text).len()),
            today: due.overdue.len() + due.today.len(),
            tasks: facts.work.ready(facts.today).iter().flat_map(|group| group.tasks.iter()).filter(|&&i| holds(&work[i].path)).count(),
            waiting: facts.work.waiting().iter().flat_map(|group| group.tasks.iter()).filter(|&&i| holds(&work[i].path)).count(),
            job_search: going,
            review: facts.cards_due,
            review_dot: weekly_review_in(facts.index, facts.today).is_none(),
            updates: facts.updated,
            areas,
            no_area,
        }
    }
}

/// This week's review: the note of the seven days before the last Saturday
/// (today on a Saturday), `Reviews/<from> to <to>.md`
/// (`docs/specs/weekly-review.md`).
pub fn this_weeks_review(today: Day) -> String {
    let saturday = today.adding_days(-i64::from((today.date().weekday().num_days_from_monday() + 2) % 7));
    format!("Reviews/{} to {}.md", saturday.adding_days(-7), saturday.adding_days(-1))
}

/// The path of this week's review as [index] has it, in any case; `None`
/// when it is not in the vault yet.
pub fn weekly_review_in(index: &VaultIndex, today: Day) -> Option<String> {
    let wanted = this_weeks_review(today).to_lowercase();
    index.files.iter().find(|path| path.to_lowercase() == wanted).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OwnSettings, TaskStatuses, Vault, WorkSettings};

    #[test]
    fn the_places_are_in_their_order() {
        let ids = |sections: Vec<(Section, Vec<Place>)>| -> Vec<String> {
            sections.into_iter().flat_map(|(_, rows)| rows.into_iter().map(|p| p.id())).collect()
        };
        let areas = ["hatchup".to_string(), "personal".to_string()];
        assert_eq!(
            ids(Sidebar::default().sections(&areas, |_| true)),
            [
                "inbox",
                "today",
                "upcoming",
                "tasks",
                "job-search",
                "review",
                "area:hatchup",
                "area:personal",
                "area:none",
                "bookmarks",
                "updates",
                "files",
                "tags"
            ]
        );
        // Linux, until it has built Job Search and Review, and a vault with
        // no areas. (Its Updates page is wave 2's; the row stands before it.)
        let linux = |p: &Place| p.is_built(Platform::Linux, CommandTable::shipped()) || *p == Place::Updates;
        assert_eq!(
            ids(Sidebar::default().sections(&[], linux)),
            ["inbox", "today", "upcoming", "tasks", "bookmarks", "updates", "files", "tags"]
        );
        let sections: Vec<Section> = Sidebar::default().sections(&[], |_| true).into_iter().map(|(s, _)| s).collect();
        assert_eq!(sections, [Section::Now, Section::Work, Section::Notes]);
        assert_eq!(TaskView::ALL.map(TaskView::id), ["ready", "waiting", "board", "epics"]);
    }

    #[test]
    fn a_hidden_row_stays_hidden_and_an_empty_section_goes() {
        let sidebar = |text: &str| Sidebar::of(&ConfigFile::new(text));
        let ids = |sidebar: &Sidebar, section: Section| -> Option<Vec<String>> {
            let areas = ["baly".to_string()];
            let found = sidebar.sections(&areas, |_| true).into_iter().find(|(s, _)| *s == section);
            found.map(|(_, rows)| rows.iter().map(Place::id).collect())
        };
        let hidden = sidebar("[sidebar]\nhidden = [\"upcoming\", \"nope\"]\n");
        assert_eq!(ids(&hidden, Section::Now).unwrap(), ["inbox", "today"]);
        assert_eq!(hidden.hidden, ["upcoming"]);
        let notes = sidebar("[sidebar]\nhidden = [\"bookmarks\", \"updates\", \"files\", \"tags\"]\n");
        assert_eq!(ids(&notes, Section::Notes), None);
        let baly = sidebar("[sidebar]\nhidden = [\"Area:Baly\"]\n");
        assert_eq!(ids(&baly, Section::Areas).unwrap(), ["area:none"]);
        assert!(sidebar("").tags_folded);
        assert!(!sidebar("[sidebar]\ntags_folded = false\n").tags_folded);
        assert!(sidebar("[sidebar]\ntags_folded = \"no\"\nhidden = \"upcoming\"\n").hidden.is_empty());
    }

    #[test]
    fn daftar_links_name_every_place() {
        let table = CommandTable::shipped();
        for id in [
            "inbox",
            "today",
            "upcoming",
            "tasks",
            "ready",
            "waiting",
            "board",
            "epics",
            "job-search",
            "review",
            "weekly-review",
            "review-cards",
            "updates",
        ] {
            assert_eq!(Destination::parse(id).map(Destination::id), Ok(id), "{id}");
        }
        assert_eq!(Destination::parse("jobs"), Ok(Destination::JobSearch));
        assert_eq!(Destination::parse("drill"), Ok(Destination::ReviewCards));
        assert_eq!(Destination::parse("nope"), Err("No place is called “nope”.".to_string()));
        // What Linux has not built opens Today with a notice that names the app.
        let unbuilt: Vec<&str> =
            Destination::ALL.into_iter().filter(|d| !d.is_built(Platform::Linux, table)).map(Destination::id).collect();
        assert_eq!(unbuilt, ["job-search", "review", "weekly-review", "review-cards", "updates"]);
        assert_eq!(Destination::JobSearch.not_built("Linux"), "Job Search is not in Daftar for Linux yet");
        assert!(Destination::Upcoming.is_built(Platform::Macos, table) && Destination::Inbox.is_built(Platform::Linux, table));
        assert_eq!(Place::parse("Area:None"), Some(Place::Area(None)));
        assert_eq!(Place::parse("area:"), None);
    }

    #[test]
    fn this_weeks_review_ends_the_friday_before() {
        let review = |day: &str| this_weeks_review(Day::parse(day).unwrap());
        assert_eq!(review("2026-12-01"), "Reviews/2026-11-21 to 2026-11-27.md");
        assert_eq!(review("2026-11-28"), "Reviews/2026-11-21 to 2026-11-27.md");
        assert_eq!(review("2026-11-27"), "Reviews/2026-11-14 to 2026-11-20.md");
        assert_eq!(review("2026-11-12"), "Reviews/2026-10-31 to 2026-11-06.md");
    }

    fn vault(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        root
    }

    fn counts(root: &tempfile::TempDir, jobs: &str) -> PlaceCounts {
        counts_in(root, jobs, "", None)
    }

    fn counts_in(root: &tempfile::TempDir, jobs: &str, areas: &str, focus: Option<&Scope>) -> PlaceCounts {
        let index = Vault::index(root.path(), None);
        let own =
            OwnSettings::new("[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n", None);
        let statuses = TaskStatuses::from_settings(&own).unwrap();
        let work = WorkItems::new(&index, &statuses, &WorkSettings::default(), |_| true);
        let keys = JobKeys::of(&ConfigFile::new(jobs));
        let search = JobSearch::new(&index, &keys, |_| true);
        let tasks: Vec<VaultTask> = work.tasks().to_vec();
        let inbox = std::fs::read_to_string(root.path().join(Inbox::NOTE)).ok();
        let facts = CountFacts {
            today: Day::parse("2026-12-01").unwrap(),
            index: &index,
            tasks: &tasks,
            work: &work,
            jobs: &search,
            job_keys: &keys,
            cards_due: 0,
            updated: 2,
            areas: &Areas::of(areas),
            focus,
            statuses: &statuses,
        };
        PlaceCounts::new(&facts, inbox.as_deref())
    }

    const INBOX: &str =
        "## 2026-11-30\n\n- Call the bank\n    - about the card\n- Book the dentist\n\nA loose paragraph.\n\n## 2026-12-01\n";
    const TASKS: &str = "- [ ] a 📅 2026-11-30\n- [ ] b ⏳ 2026-11-28\n- [ ] c 📅 2026-12-01\n- [ ] d ⏳ 2026-12-01 📅 2026-12-05\n- [/] e\n- [w] f [waiting:: Arian]\n- [x] g ✅ 2026-11-29\n";

    #[test]
    fn each_place_counts_what_its_row_says() {
        let files = [
            ("Scratchpad.md", INBOX),
            ("Tasks/HatchUp.md", TASKS),
            ("Companies/A/A.md", "---\njob_stage: applied\n---\n"),
            ("Companies/B/B.md", "---\njob_stage: screening\n---\n"),
            ("Companies/C/C.md", "---\njob_stage: rejected\n---\n"),
        ];
        let root = vault(&files);
        let found = counts(&root, "");
        assert_eq!(
            found,
            PlaceCounts {
                inbox: 3,
                today: 2,
                tasks: 5,
                waiting: 1,
                job_search: 1,
                review: 0,
                review_dot: true,
                updates: 2,
                areas: vec![],
                no_area: 6
            }
        );
        let hatchup = counts_in(&root, "", "[areas.hatchup]\ntasks = [\"Tasks/HatchUp.md\"]\n", None);
        assert_eq!((hatchup.areas.as_slice(), hatchup.no_area), ([6].as_slice(), 0));
        assert_eq!(counts(&root, "[jobs]\nwaiting = [\"applied\", \"screening\"]\n").job_search, 0);
        let reviewed = vault(&[("Tasks/HatchUp.md", TASKS), ("Reviews/2026-11-21 to 2026-11-27.md", "# Week\n")]);
        let found = counts(&reviewed, "");
        assert_eq!((found.inbox, found.review_dot), (0, false));
    }

    #[test]
    fn the_focus_narrows_the_work_counts() {
        let root = vault(&[("Scratchpad.md", INBOX), ("Tasks/HatchUp.md", TASKS), ("Tasks/Baly.md", "- [ ] z 📅 2026-12-01\n")]);
        let areas = "[areas.hatchup]\ntasks = [\"Tasks/HatchUp.md\"]\norder = 1\n\n[areas.baly]\ntasks = [\"Tasks/Baly.md\"]\norder = 2\n";
        let all = counts_in(&root, "", areas, None);
        let focused = counts_in(&root, "", areas, Some(&Scope::Area("hatchup".into())));
        assert_eq!((all.today, focused.today), (3, 2));
        assert_eq!((all.tasks, focused.tasks), (6, 5));
        assert_eq!((focused.areas.as_slice(), focused.inbox, all.inbox), ([6, 1].as_slice(), 3, 3));
    }
}
