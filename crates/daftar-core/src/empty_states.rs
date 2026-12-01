//! The words of an empty place (`docs/specs/redesign.md`, section 11): one
//! function per place, from the facts it needs, to an icon, a title, one
//! line and at most one action. Each app draws them with its one empty-state
//! component; the words are the spec's, so the three apps say the same.
//! Code in a line (`job_stage`, `[w]`) is between backticks, which the
//! desktops draw as code and Android drops.

use crate::day::Day;
use crate::task_line::TaskLine;
use crate::vault::VaultTask;
use crate::work_items::WorkItems;

/// What an empty state's one button does. Each app maps it to its own command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmptyAction {
    Capture,
    NewTask,
    /// New Note in [folder] (`""` the root), named [name] when it is not
    /// empty, starting with [text].
    NewNote {
        folder: String,
        name: String,
        text: String,
    },
    /// New Note with an epic's front matter, in [folder].
    NewEpicNote {
        folder: String,
        text: String,
    },
    ShowUpcoming,
    ShowAllNotes,
    ShowChecklists,
    ShowClosed,
    ClearFilter,
    ClearFocus,
    SyncNow,
    ChooseCalendars,
    OpenVault,
    AddVault,
    SearchByMeaning,
    OpenWeeklyReview,
    OpenDaftarToml,
    Close,
}

impl EmptyAction {
    /// The button's label.
    pub fn label(&self) -> String {
        match self {
            EmptyAction::Capture => "Capture".into(),
            EmptyAction::NewTask => "New Task".into(),
            EmptyAction::NewNote { name, .. } if !name.is_empty() => format!("New Note “{name}”"),
            EmptyAction::NewNote { .. } => "New Note".into(),
            EmptyAction::NewEpicNote { .. } => "New Epic Note".into(),
            EmptyAction::ShowUpcoming => "Show Upcoming".into(),
            EmptyAction::ShowAllNotes => "Show All Notes".into(),
            EmptyAction::ShowChecklists => "Show Checklists".into(),
            EmptyAction::ShowClosed => "Show Closed".into(),
            EmptyAction::ClearFilter => "Clear Filter".into(),
            EmptyAction::ClearFocus => "Clear Focus".into(),
            EmptyAction::SyncNow => "Sync Now".into(),
            EmptyAction::ChooseCalendars => "Choose Calendars".into(),
            EmptyAction::OpenVault => "Open Vault…".into(),
            EmptyAction::AddVault => "Add a Vault".into(),
            EmptyAction::SearchByMeaning => "Search by Meaning".into(),
            EmptyAction::OpenWeeklyReview => "Open Weekly Review".into(),
            EmptyAction::OpenDaftarToml => "Open .daftar.toml".into(),
            EmptyAction::Close => "Close".into(),
        }
    }

    /// Whether it writes the vault, so a read-only vault leaves it out.
    pub fn writes(&self) -> bool {
        matches!(self, EmptyAction::Capture | EmptyAction::NewTask | EmptyAction::NewNote { .. } | EmptyAction::NewEpicNote { .. })
    }
}

/// An empty place: its icon's key (section 11.3), a title, one line and at most one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyState {
    pub icon: &'static str,
    pub title: String,
    pub line: String,
    pub action: Option<EmptyAction>,
}

impl EmptyState {
    fn new(icon: &'static str, title: impl Into<String>, line: impl Into<String>, action: Option<EmptyAction>) -> EmptyState {
        EmptyState { icon, title: title.into(), line: line.into(), action }
    }

    /// The state in a vault that can be written or not: in a read-only one,
    /// an action that writes is not shown (Sync Now stays: a read-only clone pulls).
    #[must_use]
    pub fn writable(mut self, writable: bool) -> EmptyState {
        if !writable && self.action.as_ref().is_some_and(EmptyAction::writes) {
            self.action = None;
        }
        self
    }
}

/// A day as a line says it: `today`, `tomorrow`, `yesterday`, else `Thu 3 Dec`.
pub fn relative_day(day: Day, today: Day) -> String {
    match today.days_to(day) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        _ => day.date().format("%a %-d %b").to_string(),
    }
}

/// The query as the title quotes it: trimmed.
fn quoted(query: &str) -> String {
    format!("“{}”", query.trim())
}

/// What the board knows when it shows no card.
#[derive(Debug, Clone, Default)]
pub struct BoardFacts<'a> {
    /// The filter as typed.
    pub query: &'a str,
    /// The note chosen in the note menu, by its title.
    pub note: Option<&'a str>,
    /// Checklists are hidden, and some would show.
    pub checklists_would_show: bool,
    /// Checklists are hidden, and they would match the filter.
    pub checklists_would_match: bool,
    /// The vault has a task, open or closed.
    pub any_task: bool,
    /// The vault has an open task.
    pub any_open: bool,
}

pub struct EmptyStates;

impl EmptyStates {
    /// The Inbox: [path] the inbox note, [exists] whether it is there.
    pub fn inbox(path: &str, exists: bool) -> EmptyState {
        if exists {
            EmptyState::new("inbox", "Inbox zero", "Everything you captured has found its note.", Some(EmptyAction::Capture))
        } else {
            EmptyState::new(
                "inbox",
                "No inbox yet",
                format!("Capture writes to `{path}`, and each item waits here until it moves."),
                Some(EmptyAction::Capture),
            )
        }
    }

    /// Today's Do today with nothing in it: the next dated open task of [tasks] after [today], if any.
    pub fn do_today(tasks: &[VaultTask], today: Day) -> EmptyState {
        let first = today.to_string();
        let next = tasks
            .iter()
            .filter(|t| !TaskLine::is_closed(t.task.status))
            .filter_map(|t| t.task.day().filter(|d| *d > first.as_str()).map(|d| (d.to_string(), t)))
            .min_by(|a, b| a.0.cmp(&b.0).then_with(|| (&a.1.path, a.1.task.line).cmp(&(&b.1.path, b.1.task.line))));
        let line = match next.and_then(|(day, task)| Some((Day::parse(&day)?, task))) {
            Some((day, task)) => format!("Next: {} {}.", crate::task_line::plain_text(&task.task.text), relative_day(day, today)),
            None => "No open task has a date.".into(),
        };
        EmptyState::new("today", "Nothing due today", line, Some(EmptyAction::ShowUpcoming))
    }

    /// Today's meetings with no week note for today in [folder].
    pub fn calendar_not_synced(folder: &str) -> EmptyState {
        EmptyState::new(
            "calendar",
            "Calendar not synced today",
            format!("There is no week note for today in `{folder}/`. Daftar on the phone writes it when it syncs."),
            Some(EmptyAction::SyncNow),
        )
    }

    /// Android, with no calendar chosen and no week note for today.
    pub fn no_calendar_chosen(folder: &str, week: &str) -> EmptyState {
        EmptyState::new(
            "calendar",
            "No calendar chosen",
            format!("Choose the phone's calendars and Daftar writes `{folder}/{week}.md` for the other devices."),
            Some(EmptyAction::ChooseCalendars),
        )
    }

    /// The meetings' header when the week note was last changed on [last],
    /// before [today]: `Written yesterday`; none when it was written today.
    pub fn written(last: Day, today: Day) -> Option<String> {
        (last < today).then(|| format!("Written {}", relative_day(last, today)))
    }

    pub fn upcoming() -> EmptyState {
        EmptyState::new("upcoming", "Nothing coming up", "No open task is due or scheduled in the next 7 days.", Some(EmptyAction::NewTask))
    }

    /// An empty Ready: [waiting] tasks wait on someone, and the next open
    /// task that is not on hold starts or is scheduled on [next].
    pub fn ready(waiting: usize, next: Option<Day>, today: Day) -> EmptyState {
        let mut line = "No task can be started today.".to_string();
        if waiting > 0 {
            line.push_str(&format!(" {waiting} {} on someone.", if waiting == 1 { "waits" } else { "wait" }));
        }
        if let Some(next) = next {
            line.push_str(&format!(" The next starts {}.", relative_day(next, today)));
        }
        EmptyState::new("ready", "All clear", line, Some(EmptyAction::ShowUpcoming))
    }

    /// Ready's facts read from [work]: how many wait, and the next start.
    pub fn ready_of(work: &WorkItems, today: Day) -> EmptyState {
        let waiting = work.waiting().iter().map(|group| group.tasks.len()).sum();
        Self::ready(waiting, work.next_start(today), today)
    }

    /// An empty Waiting: [on_hold] is the vault's first `ON_HOLD` status symbol.
    pub fn waiting(on_hold: Option<char>) -> EmptyState {
        let line = match on_hold {
            Some(symbol) => format!("Mark a task `[{symbol}]`, or add `[waiting:: Name]` to it, to keep track of what others owe you."),
            None => "Add `[waiting:: Name]` to a task to keep track of what others owe you.".into(),
        };
        EmptyState::new("waiting", "Nothing waiting", line, Some(EmptyAction::NewTask))
    }

    /// The board with no card, and why.
    pub fn board(facts: &BoardFacts) -> EmptyState {
        let query = facts.query.trim();
        if !query.is_empty() {
            let title = format!("No task matches {}", quoted(query));
            if facts.note.is_none() && facts.checklists_would_match {
                return EmptyState::new(
                    "board",
                    title,
                    "Checklist items do: the boxes with no date in notes outside the task folders.",
                    Some(EmptyAction::ShowChecklists),
                );
            }
            if let Some(note) = facts.note {
                return EmptyState::new(
                    "board",
                    title,
                    format!("In {note}. Clear the filter, or look in all notes."),
                    Some(EmptyAction::ShowAllNotes),
                );
            }
            return EmptyState::new("board", title, "Clear the filter to see every task.", Some(EmptyAction::ClearFilter));
        }
        if let Some(note) = facts.note {
            return EmptyState::new(
                "board",
                format!("No open tasks in {note}"),
                "The board is showing this note only.",
                Some(EmptyAction::ShowAllNotes),
            );
        }
        if facts.checklists_would_show {
            return EmptyState::new(
                "board",
                "No dated tasks",
                "The boxes with no date in notes outside the task folders are checklists, and are not shown.",
                Some(EmptyAction::ShowChecklists),
            );
        }
        if facts.any_task && !facts.any_open {
            return EmptyState::new("board", "Nothing open", "Every task is done or cancelled.", Some(EmptyAction::NewTask));
        }
        EmptyState::new(
            "board",
            "No tasks",
            "A task is a line like `- [ ] Call Sara 📅 2026-11-02` in any note.",
            Some(EmptyAction::NewTask),
        )
    }

    /// The Epics board with no epic note, in [folder], whose new epic takes [first_status].
    pub fn no_epics(folder: &str, first_status: &str) -> EmptyState {
        EmptyState::new(
            "epics",
            "No epics",
            "An epic is a note whose front matter has `type: epic`; its tasks name it, sit under a heading that links to it, or are in it.",
            Some(EmptyAction::NewEpicNote { folder: folder.into(), text: format!("---\ntype: epic\nstatus: {first_status}\n---\n") }),
        )
    }

    /// Every epic is closed, and the [closed] of them are folded in Closed.
    pub fn epics_closed(closed: usize) -> EmptyState {
        EmptyState::new(
            "epics",
            "Every epic is closed",
            format!("{closed} closed {} folded in Closed.", if closed == 1 { "epic is" } else { "epics are" }),
            Some(EmptyAction::ShowClosed),
        )
    }

    /// The job search with no application, a new one made in [folder] on [today].
    pub fn job_search(folder: &str, today: Day) -> EmptyState {
        EmptyState::new(
            "jobs",
            "No applications",
            "An application is a note with a `job_stage` property, such as `job_stage: applied`.",
            Some(EmptyAction::NewNote {
                folder: folder.into(),
                name: String::new(),
                text: format!("---\njob_stage: applied\njob_applied: {today}\n---\n"),
            }),
        )
    }

    /// The weekly review's action where the app has its page; else none.
    fn review_action(weekly_review: bool) -> Option<EmptyAction> {
        weekly_review.then_some(EmptyAction::OpenWeeklyReview)
    }

    /// Review Cards with no card in the deck folder [deck].
    pub fn no_cards(deck: &str, weekly_review: bool) -> EmptyState {
        EmptyState::new(
            "cards",
            "No cards",
            format!("A card is a heading in `{deck}`, and its section is the answer."),
            Self::review_action(weekly_review),
        )
    }

    /// Review Cards with none due; the next is due on [next].
    pub fn no_cards_due(next: Day, today: Day, weekly_review: bool) -> EmptyState {
        EmptyState::new(
            "cards",
            "No cards are due",
            format!("The next is due {}.", relative_day(next, today)),
            Self::review_action(weekly_review),
        )
    }

    /// A session of [reviewed] cards just ended; the next is due on [next].
    pub fn cards_done(reviewed: usize, next: Day, today: Day) -> EmptyState {
        EmptyState::new(
            "cards",
            "Done for now",
            format!("{reviewed} {} reviewed. The next is due {}.", if reviewed == 1 { "card" } else { "cards" }, relative_day(next, today)),
            Some(EmptyAction::Close),
        )
    }

    /// A search for [query] that found no note; [meaning] whether search by meaning is there and on.
    pub fn search(query: &str, meaning: bool) -> EmptyState {
        let action = if meaning {
            EmptyAction::SearchByMeaning
        } else {
            EmptyAction::NewNote { folder: String::new(), name: query.trim().into(), text: String::new() }
        };
        EmptyState::new("search", format!("No results for {}", quoted(query)), "No note says these words.", Some(action))
    }

    /// No vault chosen; [desktop] opens one, the phone adds one.
    pub fn first_run(desktop: bool) -> EmptyState {
        EmptyState::new(
            "vault",
            "Choose a vault",
            "A vault is a folder of Markdown notes, usually a Git repository.",
            Some(if desktop { EmptyAction::OpenVault } else { EmptyAction::AddVault }),
        )
    }

    /// A vault, its folder named [name], whose index has no note.
    pub fn no_notes(name: &str) -> EmptyState {
        EmptyState::new(
            "vault",
            "This vault has no notes yet",
            format!("{name} holds no Markdown file."),
            Some(EmptyAction::NewNote { folder: String::new(), name: String::new(), text: String::new() }),
        )
    }

    /// Updates, with no note changed since it was read.
    pub fn updates() -> EmptyState {
        EmptyState::new("updates", "All read", "No note changed since you last read it.", None)
    }

    /// A list the focus on [area] (its name) leaves empty, which without the
    /// focus would not be; [icon] is the place's.
    pub fn narrowed(icon: &'static str, area: &str) -> EmptyState {
        EmptyState::new(icon, format!("Nothing in {area}"), format!("The focus shows {area} only."), Some(EmptyAction::ClearFocus))
    }

    /// Settings' search for [query] that found no setting.
    pub fn settings_search(query: &str) -> EmptyState {
        EmptyState::new(
            "search",
            format!("No setting matches {}", quoted(query)),
            "A key Daftar has no control for may still be set in .daftar.toml.",
            Some(EmptyAction::OpenDaftarToml),
        )
    }

    /// Android's Notes before the vault's first sync ended.
    pub fn not_synced() -> EmptyState {
        EmptyState::new("vault", "Not synced yet", "Pull down to sync, or wait for the first sync to finish.", None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OwnSettings, TaskStatuses, Vault, WorkSettings};

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn tasks(lines: &[&str]) -> Vec<VaultTask> {
        lines
            .iter()
            .enumerate()
            .map(|(line, text)| VaultTask { path: "Tasks/Personal.md".into(), task: TaskLine::parse(text, line, "").unwrap() })
            .collect()
    }

    fn work(note: &str) -> (tempfile::TempDir, WorkItems) {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("T.md"), note).unwrap();
        let index = Vault::index(root.path(), None);
        let own =
            OwnSettings::new("[tasks.statuses.waiting]\nsymbol = \"w\"\nname = \"Waiting\"\nnext = \"x\"\ntype = \"ON_HOLD\"\n", None);
        let statuses = TaskStatuses::from_settings(&own).unwrap();
        let work = WorkItems::new(&index, &statuses, &WorkSettings::default(), |_| true);
        (root, work)
    }

    #[test]
    fn the_wave_two_places_have_their_empty_states() {
        let updates = EmptyStates::updates();
        assert_eq!(
            (updates.title.as_str(), updates.line.as_str(), updates.action),
            ("All read", "No note changed since you last read it.", None)
        );
        let narrowed = EmptyStates::narrowed("ready", "HatchUp");
        assert_eq!((narrowed.title.as_str(), narrowed.line.as_str()), ("Nothing in HatchUp", "The focus shows HatchUp only."));
        assert_eq!(narrowed.action, Some(EmptyAction::ClearFocus));
        let search = EmptyStates::settings_search(" zzz ");
        assert_eq!(search.title, "No setting matches “zzz”");
        assert_eq!(search.line, "A key Daftar has no control for may still be set in .daftar.toml.");
        assert_eq!(search.action, Some(EmptyAction::OpenDaftarToml));
    }

    /// Ready empty under a focus, while another area has a ready task, says
    /// what the focus hides; with nothing ready anywhere it is All clear.
    #[test]
    fn the_focus_says_what_it_hides() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("Tasks")).unwrap();
        std::fs::write(root.path().join("Tasks/Personal.md"), "- [ ] Call the bank\n").unwrap();
        let index = Vault::index(root.path(), None);
        let areas = crate::areas::Areas::of("[areas.hatchup]\nname = \"HatchUp\"\ntasks = [\"Tasks/HatchUp.md\"]\n");
        let jobs = crate::areas::JobNotes::of(&index);
        let focus = crate::areas::Scope::Area("hatchup".into());
        let statuses = TaskStatuses::default();
        let narrowed = WorkItems::new(&index, &statuses, &WorkSettings::default(), |p| areas.holds(&focus, p, &jobs));
        let all = WorkItems::new(&index, &statuses, &WorkSettings::default(), |_| true);
        let today = day("2026-12-01");
        let state = if narrowed.ready(today).is_empty() && !all.ready(today).is_empty() {
            EmptyStates::narrowed("ready", &areas.name_of(&focus))
        } else {
            EmptyStates::ready_of(&narrowed, today)
        };
        assert_eq!((state.title.as_str(), state.action), ("Nothing in HatchUp", Some(EmptyAction::ClearFocus)));
        let empty = tempfile::tempdir().unwrap();
        let none = WorkItems::new(&Vault::index(empty.path(), None), &statuses, &WorkSettings::default(), |_| true);
        assert_eq!(EmptyStates::ready_of(&none, today).title, "All clear");
    }

    #[test]
    fn every_place_has_one_empty_state() {
        let today = day("2026-12-01");
        let cases: Vec<(EmptyState, &str, &str, &str, Option<EmptyAction>)> = vec![
            (
                EmptyStates::inbox("Scratchpad.md", true),
                "inbox",
                "Inbox zero",
                "Everything you captured has found its note.",
                Some(EmptyAction::Capture),
            ),
            (
                EmptyStates::inbox("Scratchpad.md", false),
                "inbox",
                "No inbox yet",
                "Capture writes to `Scratchpad.md`, and each item waits here until it moves.",
                Some(EmptyAction::Capture),
            ),
            (
                EmptyStates::calendar_not_synced("Calendar"),
                "calendar",
                "Calendar not synced today",
                "There is no week note for today in `Calendar/`. Daftar on the phone writes it when it syncs.",
                Some(EmptyAction::SyncNow),
            ),
            (
                EmptyStates::no_calendar_chosen("Calendar", "2026-W49"),
                "calendar",
                "No calendar chosen",
                "Choose the phone's calendars and Daftar writes `Calendar/2026-W49.md` for the other devices.",
                Some(EmptyAction::ChooseCalendars),
            ),
            (
                EmptyStates::upcoming(),
                "upcoming",
                "Nothing coming up",
                "No open task is due or scheduled in the next 7 days.",
                Some(EmptyAction::NewTask),
            ),
            (
                EmptyStates::no_epics("", "active"),
                "epics",
                "No epics",
                "An epic is a note whose front matter has `type: epic`; its tasks name it, sit under a heading that links to it, or are in it.",
                Some(EmptyAction::NewEpicNote { folder: String::new(), text: "---\ntype: epic\nstatus: active\n---\n".into() }),
            ),
            (
                EmptyStates::epics_closed(9),
                "epics",
                "Every epic is closed",
                "9 closed epics are folded in Closed.",
                Some(EmptyAction::ShowClosed),
            ),
            (
                EmptyStates::job_search("Companies", today),
                "jobs",
                "No applications",
                "An application is a note with a `job_stage` property, such as `job_stage: applied`.",
                Some(EmptyAction::NewNote {
                    folder: "Companies".into(),
                    name: String::new(),
                    text: "---\njob_stage: applied\njob_applied: 2026-12-01\n---\n".into(),
                }),
            ),
            (
                EmptyStates::no_cards("Learning/Interview-Preparation", false),
                "cards",
                "No cards",
                "A card is a heading in `Learning/Interview-Preparation`, and its section is the answer.",
                None,
            ),
            (
                EmptyStates::no_cards_due(day("2026-12-04"), today, true),
                "cards",
                "No cards are due",
                "The next is due Fri 4 Dec.",
                Some(EmptyAction::OpenWeeklyReview),
            ),
            (
                EmptyStates::cards_done(7, day("2026-12-02"), today),
                "cards",
                "Done for now",
                "7 cards reviewed. The next is due tomorrow.",
                Some(EmptyAction::Close),
            ),
            (
                EmptyStates::first_run(true),
                "vault",
                "Choose a vault",
                "A vault is a folder of Markdown notes, usually a Git repository.",
                Some(EmptyAction::OpenVault),
            ),
            (
                EmptyStates::first_run(false),
                "vault",
                "Choose a vault",
                "A vault is a folder of Markdown notes, usually a Git repository.",
                Some(EmptyAction::AddVault),
            ),
            (
                EmptyStates::no_notes("org"),
                "vault",
                "This vault has no notes yet",
                "org holds no Markdown file.",
                Some(EmptyAction::NewNote { folder: String::new(), name: String::new(), text: String::new() }),
            ),
            (EmptyStates::not_synced(), "vault", "Not synced yet", "Pull down to sync, or wait for the first sync to finish.", None),
        ];
        for (state, icon, title, line, action) in cases {
            assert_eq!((state.icon, state.title.as_str(), state.line.as_str(), &state.action), (icon, title, line, &action));
        }
        assert_eq!(EmptyStates::written(day("2026-11-30"), today).as_deref(), Some("Written yesterday"));
        assert_eq!(EmptyStates::written(today, today), None);
        assert_eq!(
            EmptyAction::NewNote { folder: String::new(), name: "tram pass".into(), text: String::new() }.label(),
            "New Note “tram pass”"
        );
    }

    #[test]
    fn the_board_says_why_it_is_empty() {
        let board = |facts: BoardFacts| EmptyStates::board(&facts);
        let call = BoardFacts { query: "call", checklists_would_match: true, ..BoardFacts::default() };
        let state = board(call);
        assert_eq!((state.title.as_str(), state.action), ("No task matches “call”", Some(EmptyAction::ShowChecklists)));
        let state = board(BoardFacts { query: "call", note: Some("Work"), ..BoardFacts::default() });
        assert_eq!(
            (state.line.as_str(), state.action),
            ("In Work. Clear the filter, or look in all notes.", Some(EmptyAction::ShowAllNotes))
        );
        assert_eq!(board(BoardFacts { query: "call", ..BoardFacts::default() }).action, Some(EmptyAction::ClearFilter));
        assert_eq!(board(BoardFacts { note: Some("Work"), ..BoardFacts::default() }).title, "No open tasks in Work");
        assert_eq!(board(BoardFacts { checklists_would_show: true, ..BoardFacts::default() }).title, "No dated tasks");
        let state = board(BoardFacts { any_task: true, ..BoardFacts::default() });
        assert_eq!((state.title.as_str(), state.action), ("Nothing open", Some(EmptyAction::NewTask)));
        let state = board(BoardFacts::default());
        assert_eq!((state.title.as_str(), state.action), ("No tasks", Some(EmptyAction::NewTask)));
        assert_eq!(state.line, "A task is a line like `- [ ] Call Sara 📅 2026-11-02` in any note.");
        assert_eq!(board(BoardFacts { query: "  call  ", ..BoardFacts::default() }).title, "No task matches “call”");
    }

    #[test]
    fn waiting_names_the_vaults_on_hold_symbol() {
        assert!(EmptyStates::waiting(Some('w')).line.starts_with("Mark a task `[w]`, or add"));
        assert!(EmptyStates::waiting(None).line.starts_with("Add `[waiting:: Name]` to a task"));
        assert_eq!(EmptyStates::waiting(None).action, Some(EmptyAction::NewTask));
    }

    #[test]
    fn ready_says_when_the_next_task_starts() {
        let today = day("2026-12-01");
        let (_root, work) = work("- [w] a\n- [ ] b ⏳ 2026-12-04\n- [ ] c ⛔ x1\n- [ ] d 🆔 x1 🛫 2026-12-02\n");
        assert!(work.ready(today).is_empty());
        let state = EmptyStates::ready_of(&work, today);
        assert_eq!(state.line, "No task can be started today. 1 waits on someone. The next starts tomorrow.");
        assert_eq!(state.action, Some(EmptyAction::ShowUpcoming));
        assert_eq!(EmptyStates::ready(2, None, today).line, "No task can be started today. 2 wait on someone.");
        assert_eq!(EmptyStates::ready(0, None, today).line, "No task can be started today.");
    }

    #[test]
    fn today_says_the_next_dated_task() {
        let today = day("2026-12-01");
        let state = EmptyStates::do_today(&tasks(&["- [ ] Pay rent 📅 2026-12-03", "- [ ] File taxes ⏳ 2026-12-10"]), today);
        assert_eq!((state.title.as_str(), state.line.as_str()), ("Nothing due today", "Next: Pay rent Thu 3 Dec."));
        assert_eq!(state.action, Some(EmptyAction::ShowUpcoming));
        assert_eq!(EmptyStates::do_today(&tasks(&["- [ ] Undated", "- [x] Done 📅 2026-12-02"]), today).line, "No open task has a date.");
    }

    #[test]
    fn search_offers_meaning_or_a_new_note() {
        let state = EmptyStates::search("  tram pass ", true);
        assert_eq!((state.title.as_str(), state.action), ("No results for “tram pass”", Some(EmptyAction::SearchByMeaning)));
        let state = EmptyStates::search("  tram pass ", false);
        assert_eq!(state.action, Some(EmptyAction::NewNote { folder: String::new(), name: "tram pass".into(), text: String::new() }));
        assert_eq!(state.action.unwrap().label(), "New Note “tram pass”");
    }

    #[test]
    fn calendar_not_synced_offers_sync() {
        let state = EmptyStates::calendar_not_synced("Calendar");
        assert_eq!((state.title.as_str(), state.action), ("Calendar not synced today", Some(EmptyAction::SyncNow)));
        assert_eq!(EmptyStates::written(day("2026-11-30"), day("2026-12-01")).as_deref(), Some("Written yesterday"));
    }

    #[test]
    fn a_read_only_vault_offers_no_write() {
        let today = day("2026-12-01");
        for state in [
            EmptyStates::board(&BoardFacts::default()),
            EmptyStates::no_epics("", "active"),
            EmptyStates::upcoming(),
            EmptyStates::inbox("Scratchpad.md", true),
            EmptyStates::job_search("", today),
            EmptyStates::no_notes("org"),
        ] {
            assert_eq!(state.writable(false).action, None);
        }
        assert_eq!(EmptyStates::calendar_not_synced("Calendar").writable(false).action, Some(EmptyAction::SyncNow));
        assert_eq!(EmptyStates::do_today(&[], today).writable(false).action, Some(EmptyAction::ShowUpcoming));
        assert_eq!(EmptyStates::upcoming().writable(true).action, Some(EmptyAction::NewTask));
    }
}
