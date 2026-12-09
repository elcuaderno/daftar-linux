//! Today (`docs/specs/redesign.md`, section 7): the header with the day's
//! summary and its chips, then the parts `[today] layout` lays out. Short,
//! the default: the timeline with the meetings folded in, Do today (the
//! overdue, the day's own and the ones in progress, each task once), the job
//! search's next event, Slipped and waiting, and the links to the weekly
//! review and the next holiday. Full: each section its own card, as before.
//! The focus narrows the tasks, and the meetings to its area's and No
//! area's; the timeline keeps every meeting and dims the other areas'
//! (`docs/specs/day-planning.md`, 1.3). Under the timeline, the day's
//! budget; in its header, Plan day. A task's box ticks it; its text opens
//! its note at its line; a right click edits it.

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{DateTime, Local, Utc};

use adw::prelude::*;

use daftar_core::day_plan::{self, BudgetRow};
use daftar_core::today_layout::{self, JobPart};
use daftar_core::{
    Areas, CalendarWeek, Day, DoToday, JobKeys, JobNotes, JobSearch, Meeting, TaskStatuses, TodayCounts, TodayGroups, TodayLayout,
    TodaySection, Vault, VaultTask, WorkItems,
};

use daftar_core::{EmptyStates, PageFacts};

use crate::empty_state::empty_state;
use crate::page_header::PageHeader;
use crate::store::VaultStore;
use crate::task_rows::{self, RowActions};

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
    /// the day's scratchpad notes, for the full layout's review.
    pub fn show(self: &Rc<Self>, store: &VaultStore, scratchpad: &str) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let today = Day::today();
        let settings = daftar_core::Settings::read(&store.root);
        let layout = TodayLayout::of(settings.file());
        let tasks = store.focused_tasks();
        let groups = TodayGroups::new(&tasks, today, 7, &TaskStatuses::current());
        let work = Rc::new(store.focused_work());
        // The day before too: a meeting over midnight is listed on its first day.
        let days = store.calendar_days(today.adding_days(-1), 3);
        let day = days.iter().find(|d| d.day == today);
        let now = Utc::now();
        let timeline = self.timeline(&days, day.is_some(), store, today, &tasks);
        // The job search's part: with no focus, or the area that takes it.
        let areas = store.areas();
        let jobs_area = areas.list().iter().find(|a| a.jobs).map(|a| a.id.clone());
        let focus = store.focus();
        let jobs = JobSearch::new(&store.index(), &JobKeys::of(settings.file()), |_| true);
        let job_part = today_layout::shows_jobs(focus.as_ref(), jobs_area.as_deref())
            .then(|| JobPart::of(&jobs, Local::now().naive_local()))
            .flatten();
        let holidays_ahead = crate::settings::events(today, today.adding_days(today_layout::HOLIDAY_DAYS));
        let counts = TodayCounts {
            timeline: timeline.is_some(),
            calendar: store.index().files.iter().any(|f| f.starts_with(&format!("{}/", CalendarWeek::FOLDER))),
            joinable: day.map_or(0, |d| d.meetings.iter().filter(|m| m.join.is_some() && when(m, now) != When::Past).count()),
            overdue: groups.overdue.len(),
            today: groups.today.len(),
            in_progress: groups.in_progress.len(),
            slipped: groups.slipped.len(),
            waiting: groups.waiting_count(),
            upcoming: groups.upcoming.len(),
            holidays: holidays_ahead.len(),
            jobs: job_part.is_some(),
        };
        let sections = today_layout::sections(&counts, layout);

        // The one header: the day, its meetings, the overdue and due tasks and the free time.
        let header = PageHeader::new("Today", None);
        header.set_summary(&daftar_core::PageHeader::summary(&PageFacts::Today {
            day: today,
            persian: crate::settings::persian_date(today),
            meetings: day.map_or(0, |d| d.meetings.len()),
            overdue: groups.overdue.len(),
            due: groups.today.len(),
            free: day.and_then(|d| d.free.clone()),
        }));
        header.set_focus(store.focus_name().as_deref());
        let head = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
        head.append(&header.widget);
        let chips = adw::WrapBox::builder().child_spacing(8).line_spacing(8).build();
        head.append(&chips);
        self.content.append(&head);

        // Each part as it is drawn, for the chips that scroll to one.
        let mut parts: HashMap<TodaySection, gtk::Widget> = HashMap::new();
        let mut timeline = timeline;
        for section in sections {
            let part: Option<gtk::Widget> = match section {
                TodaySection::Timeline => timeline.take().map(|card| {
                    if layout == TodayLayout::Short {
                        self.meetings_into(&card, store, day, &days, today, now, true);
                    }
                    card.upcast()
                }),
                TodaySection::Meetings => {
                    let card = card("Meetings", "x-office-calendar-symbolic", "t-blue", None);
                    self.meetings_into(&card, store, day, &days, today, now, false);
                    Some(card.upcast())
                }
                TodaySection::Calm => Some(self.calm(store, &tasks, today).upcast()),
                TodaySection::DoToday => Some(self.do_today(&groups, &work, today, store.read_only()).upcast()),
                TodaySection::Jobs => job_part.as_ref().map(|part| self.jobs(part).upcast()),
                TodaySection::SlippedWaiting => Some(self.slipped_waiting(&groups, &work).upcast()),
                TodaySection::Links => self.links(store, today, &holidays_ahead).map(Cast::upcast),
                TodaySection::Overdue => {
                    Some(self.list_card("Overdue", "dialog-warning-symbolic", &groups.overdue, "t-red", &work).upcast())
                }
                TodaySection::Today => {
                    Some(self.list_card("Due today", "weather-clear-symbolic", &groups.today, "t-accent", &work).upcast())
                }
                TodaySection::InProgress => {
                    Some(self.list_card("In progress", "content-loading-symbolic", &groups.in_progress, "t-purple", &work).upcast())
                }
                TodaySection::Slipped => {
                    let card = card("Slipped", "edit-undo-symbolic", "t-yellow", Some(groups.slipped.len()));
                    let (actions, work) = (self.actions.clone(), work.clone());
                    append_some(&card, groups.slipped.clone(), SHOWN, move |task| {
                        task_rows::slipped_row(&actions, &work, task, "t-yellow").upcast()
                    });
                    Some(card.upcast())
                }
                TodaySection::Waiting => {
                    let waiting: Vec<VaultTask> = groups.waiting.iter().flat_map(|(_, tasks)| tasks.iter().cloned()).collect();
                    Some(self.list_card("Waiting", "avatar-default-symbolic", &waiting, "t-yellow", &work).upcast())
                }
                TodaySection::Upcoming => {
                    Some(self.list_card("Next 7 days", "x-office-calendar-symbolic", &groups.upcoming, "t-aqua", &work).upcast())
                }
                TodaySection::Review => Some(self.review(store, today, scratchpad).upcast()),
                TodaySection::Holidays => self.holidays(store, today).map(Cast::upcast),
            };
            if let Some(part) = part {
                self.content.append(&part);
                parts.insert(section, part);
            }
        }

        // The chips under the summary: each scrolls to its part, a holiday only says.
        let holidays: Vec<&str> = crate::settings::events_on(today).into_iter().map(|event| event.title).collect();
        for chip in today_layout::chips(groups.in_progress.len(), groups.slipped.len(), groups.waiting_count(), 0, &holidays) {
            let target = chip.target.and_then(|section| {
                parts.get(&section).cloned().or_else(|| match section {
                    TodaySection::DoToday => parts.get(&TodaySection::InProgress).cloned(),
                    _ => parts.get(&TodaySection::Slipped).or_else(|| parts.get(&TodaySection::Waiting)).cloned(),
                })
            });
            match target {
                Some(target) => {
                    let button = gtk::Button::builder().label(&chip.text).css_classes(["daftar-chip", "flat"]).build();
                    let (scroll, content) = (self.widget.clone(), self.content.clone());
                    button.connect_clicked(move |_| {
                        if let Some(bounds) = target.compute_bounds(&content) {
                            scroll.vadjustment().set_value(f64::from(bounds.y()));
                        }
                    });
                    chips.append(&button);
                }
                None => chips.append(&gtk::Label::builder().label(&chip.text).css_classes(["daftar-chip", "t-red"]).build()),
            }
        }
        chips.set_visible(chips.first_child().is_some());
    }

    /// Today's timeline (`docs/specs/today-timeline.md`), when the day has a
    /// week note or a task with a time; the focus's tasks only, every
    /// meeting in its area's colour, the other areas' dimmed, the free time
    /// in the areas' hours, then the day's budget. Plan day in its header
    /// when the day has a working day and a task to plan.
    fn timeline(
        self: &Rc<Self>,
        days: &[daftar_core::CalendarDay],
        noted: bool,
        store: &VaultStore,
        today: Day,
        tasks: &[VaultTask],
    ) -> Option<gtk::Box> {
        let meetings: Vec<Meeting> = days.iter().filter(|d| d.day <= today).flat_map(|d| d.meetings.iter().cloned()).collect();
        let (areas, focus) = (store.areas(), store.focus());
        let jobs = JobNotes::of(&store.index());
        let settings = daftar_core::Settings::read(&store.root);
        let working = areas.working_day(today, daftar_core::timeline::working_day(settings.file()));
        let timeline =
            daftar_core::Timeline::new(today, &meetings, tasks, &Local, Some(Utc::now()), &working).in_areas(&areas, &jobs, focus.as_ref());
        let timed = timeline.items.iter().any(|i| matches!(i.entry, daftar_core::TimelineEntry::Task(..)));
        if !noted && !timed {
            return None;
        }
        let card = card("Timeline", "preferences-system-time-symbolic", "t-blue", None);
        let plannable = !working.is_empty() && !day_plan::candidates(&store.work(), today, &areas, &jobs, focus.as_ref()).is_empty();
        if plannable
            && !store.read_only()
            && let Some(head) = card.first_child().and_downcast::<gtk::Box>()
        {
            head.append(
                &gtk::Button::builder()
                    .label("Plan day")
                    .tooltip_text(crate::command_table::tooltip("file.plan-day"))
                    .action_name("win.plan-day")
                    .css_classes(["flat", "pill"])
                    .build(),
            );
        }
        let actions = crate::timeline_view::Actions { open: self.actions.open.clone(), toggle: self.actions.toggle.clone() };
        card.append(&crate::timeline_view::view(&timeline, &actions, &areas));
        let budget = day_plan::budget(&timeline, &areas, focus.as_ref());
        if !budget.is_empty() {
            card.append(&budget_rows(&budget, &areas));
        }
        Some(card)
    }

    /// The day's meetings into [card]: with [joinable_only] (folded into the
    /// timeline), the ones that can still be joined; else every one. Then
    /// when tomorrow starts. With no week note for today, the empty state.
    #[expect(clippy::too_many_arguments, reason = "the parts of the day a list of meetings is drawn from")]
    fn meetings_into(
        self: &Rc<Self>,
        card: &gtk::Box,
        store: &VaultStore,
        day: Option<&daftar_core::CalendarDay>,
        days: &[daftar_core::CalendarDay],
        today: Day,
        now: DateTime<Utc>,
        joinable_only: bool,
    ) {
        // A week note the phone last wrote before today says so. Its last
        // commit is read off the main thread, as `git log` can take a while.
        if day.is_some() && !joinable_only {
            let written = muted("");
            written.set_visible(false);
            card.append(&written);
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
        match day {
            Some(day) if day.meetings.is_empty() && !joinable_only => card.append(&muted("No meetings today.")),
            Some(day) => {
                let jobs = JobSearch::new(&store.index(), &JobKeys::of(daftar_core::Settings::read(&store.root).file()), |_| true);
                let (areas, focus) = (store.areas(), store.focus());
                let shown: Vec<&Meeting> = day
                    .meetings
                    .iter()
                    .filter(|m| !joinable_only || (m.join.as_deref().is_some_and(joinable) && when(m, now) != When::Past))
                    .filter(|m| {
                        focus
                            .as_ref()
                            .is_none_or(|scope| daftar_core::timeline::shown_under(scope, areas.meeting_area(m).map(|a| a.id.as_str())))
                    })
                    .collect();
                if joinable_only && !shown.is_empty() {
                    card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
                }
                for meeting in shown {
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
                    card.append(&meeting_row(meeting, now, prep.as_ref(), areas.meeting_area(meeting)));
                }
            }
            None if joinable_only => {}
            None => card.append(&empty_state(&EmptyStates::calendar_not_synced(CalendarWeek::FOLDER), true, None)),
        }
        let tomorrow = days.iter().find(|d| d.day == today.adding_days(1));
        if let Some(first) = tomorrow.and_then(|d| d.meetings.iter().find(|m| !m.all_day()))
            && let Some(start) = first.start
        {
            card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            card.append(&muted(&format!("Tomorrow starts at {}: {}", clock(start), first.title)));
        }
    }

    /// Nothing overdue, due or in progress: Do today's empty state, compact,
    /// which says the next dated task and offers Upcoming.
    fn calm(&self, store: &VaultStore, tasks: &[VaultTask], today: Day) -> adw::StatusPage {
        match store.focus_name() {
            Some(area) if tasks.is_empty() && !store.listed_tasks().is_empty() => {
                empty_state(&EmptyStates::narrowed("today", &area), true, None)
            }
            _ => empty_state(&EmptyStates::do_today(tasks, today), true, None),
        }
    }

    /// Do today: one list, the overdue (each with how late it is), the
    /// day's own, then the ones in progress; New Task in its header.
    fn do_today(&self, groups: &TodayGroups, work: &Rc<WorkItems>, today: Day, read_only: bool) -> gtk::Box {
        let listed = groups.do_today(today);
        let card = card("Do today", "weather-clear-symbolic", "t-accent", Some(listed.len()));
        if !read_only && let Some(head) = card.first_child().and_downcast::<gtk::Box>() {
            head.append(
                &gtk::Button::builder()
                    .icon_name("list-add-symbolic")
                    .tooltip_text(crate::command_table::tooltip("file.new-task"))
                    .action_name("win.new-task")
                    .css_classes(["flat", "circular"])
                    .build(),
            );
        }
        let (actions, work) = (self.actions.clone(), work.clone());
        append_some(&card, listed, SHOWN, move |(task, part)| marked_row(&actions, &work, task, *part).upcast());
        card
    }
}

/// A row of Do today, its mark in front: a red `3d late`, the purple half circle.
fn marked_row(actions: &RowActions, work: &WorkItems, task: &VaultTask, part: DoToday) -> gtk::Box {
    let (tint, mark) = match part {
        DoToday::Overdue(_) => ("t-red", part.mark().map(|late| ("t-red", late))),
        DoToday::Due => ("t-accent", None),
        DoToday::InProgress => ("t-purple", Some(("t-purple", "◐".to_string()))),
    };
    let row = task_rows::row(actions, work, task, tint, true);
    if let Some((tint, words)) = mark {
        let label = gtk::Label::builder().label(&words).valign(gtk::Align::Start).css_classes(["daftar-day", tint]).build();
        let anchor = row.first_child();
        row.insert_child_after(&label, anchor.as_ref());
    }
    row
}

impl Today {
    /// The job search's next booked event, and how many more are booked;
    /// or that nothing is booked.
    fn jobs(&self, part: &JobPart<'_>) -> gtk::Box {
        let card = card("Next in the job search", "briefcase-symbolic", "t-green", None);
        match part {
            JobPart::Next { application, more } => {
                let row = gtk::Box::builder().spacing(8).build();
                if let Some(next) = application.next {
                    let at = if application.next_has_time { next.format("%a %-d %b, %H:%M") } else { next.format("%a %-d %b") };
                    row.append(&gtk::Label::builder().label(at.to_string()).css_classes(["numeric", "daftar-muted"]).build());
                }
                let step = application
                    .next_step
                    .as_deref()
                    .map_or_else(|| application.company.clone(), |step| format!("{}: {step}", application.company));
                row.append(&gtk::Label::builder().label(&step).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
                let path = application.prep_or_note().to_string();
                let button = gtk::Button::builder().child(&row).css_classes(["flat"]).tooltip_text(&path).build();
                let open = self.actions.open.clone();
                button.connect_clicked(move |_| open(&path, 0));
                card.append(&button);
                card.append(&muted(&format!("{more} more booked · Job Search")));
            }
            JobPart::NothingBooked => card.append(&muted("Nothing booked")),
        }
        card
    }

    /// Slipped and waiting: the plans whose day passed, then what waits on
    /// someone by who; each group its first rows, the rest on asking.
    fn slipped_waiting(&self, groups: &TodayGroups, work: &Rc<WorkItems>) -> gtk::Box {
        let card = card("Slipped and waiting", "edit-undo-symbolic", "t-yellow", Some(groups.slipped.len() + groups.waiting_count()));
        if !groups.slipped.is_empty() {
            let slipped = gtk::Expander::builder().label(format!("Slipped · {}", groups.slipped.len())).expanded(true).build();
            let rows = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
            let (actions, work) = (self.actions.clone(), work.clone());
            append_some(&rows, groups.slipped.clone(), GROUP_SHOWN, move |task| {
                task_rows::slipped_row(&actions, &work, task, "t-yellow").upcast()
            });
            slipped.set_child(Some(&rows));
            card.append(&slipped);
        }
        if groups.waiting_count() > 0 {
            let waiting = gtk::Expander::builder().label(format!("Waiting · {}", groups.waiting_count())).expanded(true).build();
            let rows = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
            // Who each group waits for, then its tasks.
            let list: Vec<Result<VaultTask, String>> = groups
                .waiting
                .iter()
                .flat_map(|(who, tasks)| std::iter::once(Err(who.clone())).chain(tasks.iter().cloned().map(Ok)))
                .collect();
            let (actions, work) = (self.actions.clone(), work.clone());
            append_some(&rows, list, GROUP_SHOWN + groups.waiting.len(), move |line| match line {
                Ok(task) => task_rows::row(&actions, &work, task, "t-yellow", true).upcast(),
                Err(who) => gtk::Label::builder().label(who).xalign(0.0).css_classes(["caption-heading", "dimmed"]).build().upcast(),
            });
            waiting.set_child(Some(&rows));
            card.append(&waiting);
        }
        card
    }

    /// The links at the bottom: the newest weekly review, and the next
    /// holiday ahead, which opens Upcoming. None when there is neither.
    fn links(&self, store: &VaultStore, today: Day, ahead: &[daftar_core::calendar_events::Happening]) -> Option<gtk::Box> {
        let row = gtk::Box::builder().spacing(8).build();
        if let Some((path, from, to)) = today_layout::newest_review(store.index().files.iter()) {
            let button = gtk::Button::builder()
                .label(today_layout::review_link(from, to))
                .css_classes(["daftar-chip", "flat"])
                .tooltip_text(&path)
                .build();
            let open = self.actions.open.clone();
            button.connect_clicked(move |_| open(&path, 0));
            row.append(&button);
        }
        let after: Vec<(Day, &str)> = ahead.iter().filter(|h| h.day > today).map(|h| (h.day, h.event.title)).collect();
        if let Some(text) = today_layout::holiday_link(&after) {
            row.append(&gtk::Button::builder().label(text).css_classes(["daftar-chip", "flat"]).action_name("win.upcoming").build());
        }
        row.first_child().is_some().then_some(row)
    }

    /// A card of the full layout: one list of tasks.
    fn list_card(&self, title: &str, icon: &str, tasks: &[VaultTask], tint: &str, work: &Rc<WorkItems>) -> gtk::Box {
        let card = card(title, icon, tint, Some(tasks.len()));
        let (actions, work, tinted) = (self.actions.clone(), work.clone(), tint.to_string());
        append_some(&card, tasks.to_vec(), SHOWN, move |task| task_rows::row(&actions, &work, task, &tinted, true).upcast());
        card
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

/// The rows a group of Slipped and waiting shows before "Show all".
const GROUP_SHOWN: usize = 5;

/// How far ahead the holidays card looks.
pub const HOLIDAY_DAYS: i64 = today_layout::HOLIDAY_DAYS;

/// The first [shown] of [rows] into [into], and a "Show all N" that adds the rest.
/// Appends the first [shown] of [items], each as [build] makes it, and a
/// Show all button that makes the rest only when it is pressed: a list of
/// thousands costs the page what it shows, not what it holds.
fn append_some<T: 'static>(into: &gtk::Box, items: Vec<T>, shown: usize, build: impl Fn(&T) -> gtk::Widget + 'static) {
    let total = items.len();
    for item in items.iter().take(shown) {
        into.append(&build(item));
    }
    if total <= shown {
        return;
    }
    let more = gtk::Button::builder().label(format!("Show all {total}")).css_classes(["flat", "caption"]).halign(gtk::Align::Start).build();
    let into_weak = into.downgrade();
    more.connect_clicked(move |button| {
        let Some(into) = into_weak.upgrade() else { return };
        into.remove(button);
        for item in items.iter().skip(shown) {
            into.append(&build(item));
        }
    });
    into.append(&more);
}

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

/// The day's budget (`docs/specs/day-planning.md`, 2.3): a row per area,
/// its dot, its name and what is booked of its hours, in red when over.
fn budget_rows(rows: &[BudgetRow], areas: &Areas) -> gtk::Box {
    let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).build();
    list.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    for row in rows {
        let line = gtk::Box::builder().spacing(8).css_classes(["daftar-budget"]).build();
        if row.over() {
            line.add_css_class("over");
        }
        let color = row.area.as_deref().and_then(|id| areas.get(id)).map_or("grey", |a| a.color.as_str());
        line.append(
            &gtk::Box::builder()
                .width_request(10)
                .height_request(10)
                .valign(gtk::Align::Center)
                .css_classes(["daftar-area-dot", &format!("t-{color}")])
                .build(),
        );
        line.append(&gtk::Label::builder().label(&row.name).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
        line.append(&gtk::Label::builder().label(row.shown()).css_classes(["numeric", "daftar-muted", "budget-booked"]).build());
        list.append(&line);
    }
    list
}

/// A meeting: a bar in its state, the time, its area's badge and the title
/// with `now` or `maybe`, an overlap warning, the company's Prep when it is
/// about one, and Join while it is not over.
fn meeting_row(meeting: &Meeting, now: DateTime<Utc>, prep: Option<&gtk::Button>, area: Option<&daftar_core::Area>) -> gtk::Box {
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
    if let Some(area) = area {
        title.append(
            &gtk::Label::builder()
                .label(&area.name)
                .valign(gtk::Align::Start)
                .css_classes(["daftar-area-badge", &format!("area-{}", area.color)])
                .build(),
        );
    }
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
            organizer: None,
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
