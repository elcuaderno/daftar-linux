//! Today, as on the Mac: the date, a line of chips that sum the day up, the
//! meetings from the phone's week note in `Calendar/` with the free time
//! between them, and cards of the open tasks that are overdue, due today, in
//! progress and due in the next seven days. A task's box ticks it; its text
//! opens its note at its line; a right click edits it.

use std::rc::Rc;

use chrono::{DateTime, Local, Utc};

use adw::prelude::*;

use daftar_core::{CalendarWeek, Day, JobKeys, JobSearch, Meeting, Vault, VaultTask};

use daftar_core::{EmptyStates, PageFacts};

use crate::empty_state::empty_state;
use crate::page_header::PageHeader;
use crate::store::VaultStore;
use crate::task_rows::{self, RowActions};

/// Open tasks by the day they belong to: due, else scheduled.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TaskGroups {
    pub overdue: Vec<VaultTask>,
    pub today: Vec<VaultTask>,
    pub upcoming: Vec<VaultTask>,
    pub in_progress: Vec<VaultTask>,
}

impl TaskGroups {
    pub fn new(tasks: Vec<VaultTask>, today: Day, days: i64) -> TaskGroups {
        let mut groups = TaskGroups::default();
        let horizon = today.adding_days(days);
        for task in tasks.into_iter().filter(|t| t.task.is_open()) {
            let Some(day) = task.task.day().and_then(Day::parse) else {
                if daftar_core::TaskState::new(task.task.status) == daftar_core::TaskType::InProgress {
                    groups.in_progress.push(task);
                }
                continue;
            };
            if day < today {
                groups.overdue.push(task);
            } else if day == today {
                groups.today.push(task);
            } else if day <= horizon {
                groups.upcoming.push(task);
            }
        }
        for list in [&mut groups.overdue, &mut groups.today, &mut groups.upcoming, &mut groups.in_progress] {
            list.sort_by(|a, b| {
                (a.task.day().unwrap_or(""), &a.path, a.task.line).cmp(&(b.task.day().unwrap_or(""), &b.path, b.task.line))
            });
        }
        groups
    }
}

pub struct Today {
    pub widget: gtk::ScrolledWindow,
    content: gtk::Box,
    actions: RowActions,
}

impl Today {
    /// [open] opens a note at a line; [toggle] ticks the task on one; [edit]
    /// opens the Edit Task dialog on one.
    pub fn new(
        open: impl Fn(&str, usize) + 'static,
        toggle: impl Fn(&str, usize, char) + 'static,
        edit: impl Fn(&str, usize) + 'static,
    ) -> Rc<Today> {
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(24)
            .margin_top(32)
            .margin_bottom(32)
            .margin_start(24)
            .margin_end(24)
            .build();
        let clamp = adw::Clamp::builder().maximum_size(760).child(&content).build();
        let widget =
            gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).css_classes(["daftar-page"]).build();
        let actions = RowActions { open: Rc::new(open), toggle: Rc::new(toggle), edit: Rc::new(edit) };
        Rc::new(Today { widget, content, actions })
    }

    /// Draws the page again from the index; [scratchpad] is the folder of
    /// the day's scratchpad notes, for the review.
    pub fn show(self: &Rc<Self>, store: &VaultStore, scratchpad: &str) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let today = Day::today();
        let groups = TaskGroups::new(store.listed_tasks(), today, 7);
        let work = Rc::new(store.work());
        // The day before too: a meeting over midnight is listed on its first day.
        let days = store.calendar_days(today.adding_days(-1), 3);
        let day = days.iter().find(|d| d.day == today);
        let tomorrow = days.iter().find(|d| d.day == today.adding_days(1));

        // The one header: the day, its meetings, the overdue and due tasks and the free time.
        let meetings = day.map_or(0, |d| d.meetings.len());
        let header = PageHeader::new("Today", None);
        header.set_summary(&daftar_core::PageHeader::summary(&PageFacts::Today {
            day: today,
            persian: crate::settings::persian_date(today),
            meetings,
            overdue: groups.overdue.len(),
            due: groups.today.len(),
            free: day.and_then(|d| d.free.clone()),
        }));
        let head = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
        head.append(&header.widget);
        let chips = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(6).column_spacing(8).build();
        let chip = |text: String, icon: &str, tint: &str| {
            let row = gtk::Box::builder().spacing(6).css_classes(["daftar-chip", tint]).build();
            row.append(&gtk::Image::from_icon_name(icon));
            row.append(&gtk::Label::new(Some(&text)));
            chips.insert(&row, -1);
        };
        for event in crate::settings::events_on(today) {
            let tint = if event.holiday { "t-red" } else { "t-aqua" };
            chip(event.title.to_string(), "starred-symbolic", tint);
        }
        if !groups.in_progress.is_empty() {
            chip(format!("{} in progress", groups.in_progress.len()), "content-loading-symbolic", "t-purple");
        }
        if !groups.upcoming.is_empty() {
            chip(format!("{} this week", groups.upcoming.len()), "x-office-calendar-symbolic", "t-aqua");
        }
        // The Ready and Waiting lists, beside Today, a click away.
        let ready: usize = work.ready(today).iter().map(|group| group.tasks.len()).sum();
        let waiting: usize = work.waiting().iter().map(|group| group.tasks.len()).sum();
        for (text, icon, tint, action) in [
            (format!("{ready} ready"), "media-playback-start-symbolic", "t-green", "win.ready"),
            (format!("{waiting} waiting"), "avatar-default-symbolic", "t-yellow", "win.waiting"),
        ] {
            let row = gtk::Box::builder().spacing(6).build();
            row.append(&gtk::Image::from_icon_name(icon));
            row.append(&gtk::Label::new(Some(&text)));
            let button = gtk::Button::builder().child(&row).css_classes(["daftar-chip", tint]).action_name(action).build();
            chips.insert(&button, -1);
        }
        head.append(&chips);
        self.content.append(&head);
        if let Some(card) = self.timeline(&days, day.is_some(), store, today) {
            self.content.append(&card);
        }

        let meetings_card = card("Meetings", "x-office-calendar-symbolic", "t-blue", None);
        // A week note the phone last wrote before today says so. Its last
        // commit is read off the main thread, as `git log` can take a while.
        if day.is_some() {
            let written = muted("");
            written.set_visible(false);
            meetings_card.append(&written);
            let (root, path, label) = (store.root.clone(), CalendarWeek::path(today), written.downgrade());
            gtk::glib::spawn_future_local(async move {
                let last = gtk::gio::spawn_blocking(move || daftar_core::notification_rules::last_change(&root, &path)).await;
                if let (Ok(Some(last)), Some(label)) = (last, label.upgrade())
                    && let Some(text) = EmptyStates::written(last, today)
                {
                    label.set_label(&text);
                    label.set_visible(true);
                }
            });
        }
        let now = Utc::now();
        match day {
            Some(day) if day.meetings.is_empty() => meetings_card.append(&muted("No meetings today.")),
            Some(day) => {
                let jobs = JobSearch::new(&store.index(), &JobKeys::of(daftar_core::Settings::read(&store.root).file()), |_| true);
                for meeting in &day.meetings {
                    let prep = prep_for(&jobs, meeting).map(|(company, path)| {
                        let button = gtk::Button::builder()
                            .label("Prep")
                            .valign(gtk::Align::Center)
                            .css_classes(["pill", "daftar-prep"])
                            .tooltip_text(format!("{company}: {path}"))
                            .build();
                        let this = self.clone();
                        button.connect_clicked(move |_| (this.actions.open)(&path, 0));
                        button
                    });
                    meetings_card.append(&meeting_row(meeting, now, prep.as_ref()));
                }
            }
            None => meetings_card.append(&empty_state(&EmptyStates::calendar_not_synced(CalendarWeek::FOLDER), true, None)),
        }
        if let Some(first) = tomorrow.and_then(|d| d.meetings.iter().find(|m| !m.all_day()))
            && let Some(start) = first.start
        {
            meetings_card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            meetings_card.append(&muted(&format!("Tomorrow starts at {}: {}", clock(start), first.title)));
        }
        self.content.append(&meetings_card);
        if let Some(card) = self.holidays(store, today) {
            self.content.append(&card);
        }

        // Nothing overdue, due or in progress: the compact empty state in their place.
        if groups.overdue.is_empty() && groups.today.is_empty() && groups.in_progress.is_empty() {
            self.content.append(&empty_state(&EmptyStates::do_today(&store.listed_tasks(), today), true, None));
        }
        let cards = [
            ("Overdue", "dialog-warning-symbolic", &groups.overdue, "t-red"),
            ("Due today", "weather-clear-symbolic", &groups.today, "t-accent"),
            ("In progress", "content-loading-symbolic", &groups.in_progress, "t-purple"),
            ("Next 7 days", "x-office-calendar-symbolic", &groups.upcoming, "t-aqua"),
        ];
        for (title, icon, tasks, tint) in cards {
            if tasks.is_empty() {
                continue;
            }
            let card = card(title, icon, tint, Some(tasks.len()));
            for task in tasks.iter().take(SHOWN) {
                card.append(&task_rows::row(&self.actions, &work, task, tint, true));
            }
            // A long list shows its first tasks; the rest on asking.
            if tasks.len() > SHOWN {
                let rest: Vec<VaultTask> = tasks[SHOWN..].to_vec();
                let more = gtk::Button::builder()
                    .label(format!("Show all {}", tasks.len()))
                    .css_classes(["flat", "caption"])
                    .halign(gtk::Align::Start)
                    .build();
                let (actions, work, card_box, tint) = (self.actions.clone(), work.clone(), card.downgrade(), tint.to_string());
                more.connect_clicked(move |button| {
                    let Some(card_box) = card_box.upgrade() else { return };
                    card_box.remove(button);
                    for task in &rest {
                        card_box.append(&task_rows::row(&actions, &work, task, &tint, true));
                    }
                });
                card.append(&more);
            }
            self.content.append(&card);
        }
        self.content.append(&self.review(store, today, scratchpad));
    }

    /// Today's timeline (`docs/specs/today-timeline.md`), when the day has a
    /// week note or a task with a time.
    fn timeline(self: &Rc<Self>, days: &[daftar_core::CalendarDay], noted: bool, store: &VaultStore, today: Day) -> Option<gtk::Box> {
        let meetings: Vec<Meeting> = days.iter().filter(|d| d.day <= today).flat_map(|d| d.meetings.iter().cloned()).collect();
        let timeline = daftar_core::Timeline::new(
            today,
            &meetings,
            &store.listed_tasks(),
            &Local,
            Some(Utc::now()),
            daftar_core::timeline::working_day(daftar_core::Settings::read(&store.root).file()),
        );
        let timed = timeline.items.iter().any(|i| matches!(i.entry, daftar_core::TimelineEntry::Task(..)));
        if !noted && !timed {
            return None;
        }
        let card = card("Timeline", "preferences-system-time-symbolic", "t-blue", None);
        let actions = crate::timeline_view::Actions { open: self.actions.open.clone(), toggle: self.actions.toggle.clone() };
        card.append(&crate::timeline_view::view(&timeline, &actions));
        Some(card)
    }

    /// The holidays and feasts of the next 45 days, each opening its note
    /// when the vault has one by its title; none when there are none.
    fn holidays(self: &Rc<Self>, store: &VaultStore, today: Day) -> Option<gtk::Box> {
        let coming = crate::settings::events(today, today.adding_days(HOLIDAY_DAYS));
        if coming.is_empty() {
            return None;
        }
        let card = card("Holidays and feasts", "starred-symbolic", "t-red", None);
        for happening in coming {
            let event = happening.event;
            let row = gtk::Box::builder().spacing(8).build();
            let tint = if event.holiday { "t-red" } else { "t-aqua" };
            row.append(
                &gtk::Label::builder().label(crate::task_edit::relative(happening.day, today)).css_classes(["daftar-day", tint]).build(),
            );
            row.append(&gtk::Label::builder().label(event.title).xalign(0.0).build());
            if event.local != event.title {
                row.append(&gtk::Label::builder().label(event.local).xalign(0.0).css_classes(["daftar-muted"]).build());
            }
            let spacer = gtk::Box::builder().hexpand(true).build();
            row.append(&spacer);
            row.append(
                &gtk::Label::builder()
                    .label(happening.day.date().format("%a %-d %b").to_string())
                    .css_classes(["daftar-muted", "caption"])
                    .build(),
            );
            let note = store.index().resolve(event.title, "").filter(|p| Vault::is_note(p));
            match note {
                Some(path) => {
                    let button = gtk::Button::builder().child(&row).css_classes(["flat"]).tooltip_text(&path).build();
                    let this = self.clone();
                    button.connect_clicked(move |_| (this.actions.open)(&path, 0));
                    card.append(&button);
                }
                None => card.append(&row),
            }
        }
        Some(card)
    }

    /// The day's review, under the tasks: today's scratchpad, and the notes
    /// changed on disk (a pull, another app) since they were read.
    fn review(self: &Rc<Self>, store: &VaultStore, today: Day, scratchpad: &str) -> gtk::Box {
        let review = card("Review", "view-list-symbolic", "t-yellow", None);
        let folder = scratchpad.trim().trim_matches('/');
        let path = if folder.is_empty() { format!("{today}.md") } else { format!("{folder}/{today}.md") };
        let first_line = store.index().files.contains(&path).then(|| {
            std::fs::read_to_string(store.root.join(&path))
                .ok()
                .and_then(|text| text.lines().map(str::trim).find(|line| !line.is_empty() && *line != "---").map(String::from))
                .unwrap_or_else(|| "Empty so far".into())
        });
        let pad = gtk::Box::builder().spacing(8).build();
        pad.append(&gtk::Image::from_icon_name("document-edit-symbolic"));
        let words = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
        words.append(&gtk::Label::builder().label("Today's scratchpad").xalign(0.0).css_classes(["heading"]).build());
        words.append(&muted(first_line.as_deref().unwrap_or("Not started: Open Scratchpad makes it")));
        pad.append(&words);
        review.append(&gtk::Button::builder().child(&pad).css_classes(["flat"]).action_name("win.scratchpad").build());
        let updated = store.updated_since_read();
        if updated.is_empty() {
            review.append(&muted("No note changed since you read it."));
        } else {
            let head = gtk::Box::builder().spacing(8).build();
            head.append(
                &gtk::Label::builder()
                    .label(format!("Changed since you read them · {}", updated.len()))
                    .xalign(0.0)
                    .hexpand(true)
                    .css_classes(["heading"])
                    .build(),
            );
            head.append(
                &gtk::Button::builder()
                    .label("Mark All as Read")
                    .css_classes(["flat", "caption"])
                    .action_name("win.mark-read")
                    .action_target(&"".to_variant())
                    .build(),
            );
            review.append(&head);
            for (path, _) in updated.iter().take(8) {
                let row = gtk::Box::builder().spacing(8).build();
                row.append(&gtk::Image::from_icon_name("text-x-generic-symbolic"));
                row.append(&gtk::Label::builder().label(Vault::title(path)).xalign(0.0).hexpand(true).build());
                row.append(
                    &gtk::Label::builder()
                        .label(daftar_core::text::slugs::normalize(path.rsplit_once('/').map_or("", |(f, _)| f)))
                        .css_classes(["daftar-muted", "caption"])
                        .build(),
                );
                let button = gtk::Button::builder().child(&row).css_classes(["flat"]).build();
                let (this, path) = (self.clone(), path.clone());
                button.connect_clicked(move |_| (this.actions.open)(&path, 0));
                review.append(&button);
            }
        }
        review
    }
}

/// Tasks a card shows before "Show all".
const SHOWN: usize = 50;

/// How far ahead the holidays card looks.
pub const HOLIDAY_DAYS: i64 = 45;

pub fn muted(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).wrap(true).css_classes(["daftar-muted"]).build()
}

/// `09:30` on this computer's clock.
fn clock(at: DateTime<Utc>) -> String {
    at.with_timezone(&Local).format("%H:%M").to_string()
}

/// Where a meeting is from [now]: over, going on, or still to come.
#[derive(Debug, PartialEq, Eq)]
pub enum When {
    Past,
    Now,
    Next,
}

pub fn when(meeting: &Meeting, now: DateTime<Utc>) -> When {
    match (meeting.start, meeting.end) {
        (_, Some(end)) if end < now => When::Past,
        (Some(start), _) if start <= now => When::Now,
        _ => When::Next,
    }
}

/// `09:30–10:00`, or `All day`.
pub fn time_range(meeting: &Meeting) -> String {
    match (meeting.start, meeting.end) {
        (Some(start), Some(end)) => format!("{}–{}", clock(start), clock(end)),
        _ => "All day".into(),
    }
}

/// The company a meeting is with (`JobSearch::for_meeting`, in this
/// computer's time) and the note to prepare with: its `Interview
/// Preparation.md`, else its own note.
pub fn prep_for(jobs: &JobSearch, meeting: &Meeting) -> Option<(String, String)> {
    jobs.for_calendar_meeting(meeting, &Local).map(|a| (a.company.clone(), a.prep_or_note().to_string()))
}

/// A meeting: a bar in its state, the time, the title with `now` or `maybe`,
/// an overlap warning, the company's Prep when it is about one, and Join
/// while it is not over.
fn meeting_row(meeting: &Meeting, now: DateTime<Utc>, prep: Option<&gtk::Button>) -> gtk::Box {
    let state = when(meeting, now);
    let tint = match state {
        When::Now => "t-accent",
        When::Past => "t-muted",
        When::Next => "t-blue",
    };
    let row = gtk::Box::builder().spacing(10).css_classes(["daftar-meeting", tint]).build();
    if state == When::Past {
        row.add_css_class("is-past");
    }
    row.append(&gtk::Box::builder().width_request(4).css_classes(["meeting-bar"]).build());
    row.append(
        &gtk::Label::builder()
            .label(time_range(meeting))
            .width_chars(13)
            .xalign(0.0)
            .valign(gtk::Align::Start)
            .css_classes(["tint", "numeric"])
            .build(),
    );
    let lines = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
    let title = gtk::Box::builder().spacing(6).build();
    let name = gtk::Label::builder().label(&meeting.title).xalign(0.0).wrap(true).build();
    if meeting.busy_only || state == When::Past {
        name.add_css_class("daftar-muted");
    }
    if state == When::Now {
        name.add_css_class("heading");
    }
    title.append(&name);
    if state == When::Now {
        title.append(&gtk::Label::builder().label("now").css_classes(["daftar-badge"]).build());
    }
    if meeting.tentative {
        title.append(&gtk::Label::builder().label("maybe").css_classes(["daftar-day", "t-purple"]).build());
    }
    lines.append(&title);
    if let Some(overlaps) = &meeting.overlaps {
        lines.append(
            &gtk::Label::builder().label(format!("⚠ Overlaps {overlaps}")).xalign(0.0).css_classes(["caption", "meeting-warning"]).build(),
        );
    }
    row.append(&lines);
    if let Some(prep) = prep {
        row.append(prep);
    }
    if let Some(join) = meeting.join.clone().filter(|url| joinable(url))
        && state != When::Past
    {
        let button = gtk::Button::builder()
            .label("Join")
            .valign(gtk::Align::Center)
            .css_classes(["pill", if state == When::Now { "daftar-join-now" } else { "daftar-join" }])
            .tooltip_text(&join)
            .build();
        button.connect_clicked(move |button| {
            let window = button.root().and_downcast::<gtk::Window>();
            gtk::UriLauncher::new(&join).launch(window.as_ref(), gtk::gio::Cancellable::NONE, |_| {});
        });
        row.append(&button);
    }
    row
}

/// A join link the app opens: web links only, as every link that leaves it.
fn joinable(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or("").to_lowercase();
    scheme == "https" || scheme == "http"
}

/// A rounded group in its own color: a tinted icon, the title and a count.
/// The title may be a note's heading or who a task waits for, so it is cut
/// with an ellipsis rather than widen the pane.
pub fn card(title: &str, icon: &str, tint: &str, count: Option<usize>) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).css_classes(["daftar-card", tint]).build();
    let head = gtk::Box::builder().spacing(10).build();
    head.append(&gtk::Image::builder().icon_name(icon).css_classes(["card-icon"]).build());
    head.append(&title_label(title));
    if let Some(count) = count {
        head.append(&gtk::Label::builder().label(count.to_string()).css_classes(["daftar-count", tint, "numeric"]).build());
    }
    card.append(&head);
    card
}

/// A card's title: cut with an ellipsis, whole in its tooltip, so its
/// width never sets the pane's.
fn title_label(title: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(title)
        .tooltip_text(title)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["card-title", "heading"])
        .build()
}

/// The Tasks plugin's priority emoji as a mark and its color.
pub fn priority(emoji: &str) -> Option<(&'static str, &'static str)> {
    Some(match emoji {
        "🔺" | "⏫" => ("⇈", "t-red"),
        "🔼" => ("↑", "t-accent"),
        "🔽" => ("↓", "t-blue"),
        "⏬" => ("⇊", "t-blue"),
        _ => return None,
    })
}

/// `[[Target|label]]` as its label, `[[Target]]` as its name, for one line.
pub fn plain(text: &str) -> String {
    daftar_core::task_line::plain_text(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use daftar_core::TaskLine;

    fn task(path: &str, raw: &str, line: usize) -> VaultTask {
        VaultTask { path: path.into(), task: TaskLine::parse(raw, line, "").unwrap() }
    }

    /// A card's title from the vault (Ready's heading, Waiting's who) never
    /// sets the pane's width. Needs a display: `xvfb-run -a cargo test -p
    /// daftar -- --ignored a_long_card_title`.
    #[test]
    #[ignore = "needs a display"]
    fn a_long_card_title_never_widens_the_pane() {
        gtk::init().unwrap();
        let long = "Procurement team at the client, after the legal review of the MSA amendment ".repeat(3);
        let (wide, ..) = card(&long, "emoji-people-symbolic", "t-blue", Some(3)).measure(gtk::Orientation::Horizontal, -1);
        let (short, ..) = card("Today", "emoji-people-symbolic", "t-blue", Some(3)).measure(gtk::Orientation::Horizontal, -1);
        assert!(wide <= short + 40, "{wide} against {short}");
    }

    #[test]
    fn tasks_by_the_day_they_belong_to() {
        let today = Day::parse("2026-10-21").unwrap();
        let tasks = vec![
            task("A.md", "- [ ] Late 📅 2026-10-20", 0),
            task("A.md", "- [ ] Now ⏳ 2026-10-21", 1),
            task("B.md", "- [ ] Soon 📅 2026-10-25", 0),
            task("B.md", "- [ ] Far 📅 2026-11-30", 1),
            task("B.md", "- [/] Doing", 2),
            task("B.md", "- [x] Done 📅 2026-10-21", 3),
            task("B.md", "- [ ] Someday", 4),
        ];
        let groups = TaskGroups::new(tasks, today, 7);
        let texts = |list: &[VaultTask]| list.iter().map(|t| t.task.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&groups.overdue), ["Late"]);
        assert_eq!(texts(&groups.today), ["Now"]);
        assert_eq!(texts(&groups.upcoming), ["Soon"]);
        assert_eq!(texts(&groups.in_progress), ["Doing"]);
    }

    #[test]
    fn a_meeting_is_past_now_or_next() {
        use chrono::TimeZone;
        let at = |h: u32| Utc.with_ymd_and_hms(2026, 10, 26, h, 0, 0).unwrap();
        let meeting = Meeting {
            day: Day::parse("2026-10-26").unwrap(),
            start: Some(at(10)),
            end: Some(at(11)),
            title: "Planning".into(),
            calendars: vec![],
            join: Some("https://meet.example.com/a".into()),
            tentative: false,
            busy_only: false,
            overlaps: None,
        };
        assert_eq!(when(&meeting, at(9)), When::Next);
        assert_eq!(when(&meeting, at(10)), When::Now);
        assert_eq!(when(&meeting, at(12)), When::Past);
        let all_day = Meeting { start: None, end: None, ..meeting };
        assert_eq!(when(&all_day, at(12)), When::Next);
        assert_eq!(time_range(&all_day), "All day");
        assert!(joinable("https://meet.example.com/a") && !joinable("file:///etc/passwd") && !joinable("zoommtg://x"));
    }

    #[test]
    fn links_read_as_their_labels() {
        assert_eq!(plain("Call [[Sam Lee|Sam]] about [[Plan]]"), "Call Sam about Plan");
        assert_eq!(plain("no [[end"), "no [[end");
    }
}
