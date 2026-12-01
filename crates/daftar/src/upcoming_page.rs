//! Upcoming (Ctrl+3, `docs/specs/redesign.md`, section 5): the open tasks of
//! the next seven days, one card a day, the day's holidays in its title and
//! the job search's events booked that day among its rows; then the
//! holidays of the next 45 days. The overdue and slipped tasks are Today's,
//! so a task is never on both pages.

use std::rc::Rc;

use adw::prelude::*;
use chrono::NaiveTime;

use daftar_core::{Day, EmptyStates, JobKeys, JobSearch, PageFacts, Upcoming, VaultTask};

use crate::empty_state::empty_state;
use crate::feed::{self, Feeder};
use crate::page_header::PageHeader;
use crate::store::VaultStore;
use crate::task_rows::{self, RowActions};
use crate::today::{HOLIDAY_DAYS, card, muted};

pub struct UpcomingPage {
    pub widget: gtk::ScrolledWindow,
    content: gtk::Box,
    actions: RowActions,
    /// The task rows past the first screens, added while the loop is idle.
    feeder: Feeder,
}

impl UpcomingPage {
    pub fn new(actions: RowActions) -> Rc<UpcomingPage> {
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
        Rc::new(UpcomingPage { widget, content, actions, feeder: Feeder::default() })
    }

    /// Draws the page again from the index.
    pub fn show(&self, store: &VaultStore) {
        self.feeder.stop();
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let today = Day::today();
        let upcoming = Upcoming::new(&store.focused_tasks(), today);
        let header = PageHeader::new("Upcoming", None);
        header.set_focus(store.focus_name().as_deref());
        header.set_summary(&daftar_core::PageHeader::summary(&PageFacts::Upcoming { tasks: upcoming.count() }));
        self.content.append(&header.widget);
        let work = Rc::new(store.work());
        // Each day's card now; its task rows, the first screens now and the rest at idle.
        let mut rows: Vec<(gtk::Box, VaultTask)> = Vec::new();
        // The job search's events booked from tomorrow to the seventh day.
        let jobs = JobSearch::new(&store.index(), &JobKeys::of(daftar_core::Settings::read(&store.root).file()), |_| true);
        let start = today.adding_days(1).date().and_time(NaiveTime::MIN);
        let end = Upcoming::last_day(today).adding_days(1).date().and_time(NaiveTime::MIN);
        let events = jobs.upcoming(start, Some(end));
        if upcoming.is_empty() && events.is_empty() {
            let state = match store.focus_name() {
                Some(area) if !Upcoming::new(&store.listed_tasks(), today).is_empty() => EmptyStates::narrowed("upcoming", &area),
                _ => EmptyStates::upcoming().writable(!store.read_only()),
            };
            self.content.append(&empty_state(&state, false, None));
        }
        let mut days: Vec<Day> = upcoming.days.iter().map(|d| d.day).collect();
        days.extend(events.iter().filter_map(|a| a.next.map(|next| Day::from(next.date()))));
        days.sort();
        days.dedup();
        for day in days {
            let mut title = Upcoming::title(day, today);
            let holidays: Vec<&str> = crate::settings::events_on(day).into_iter().map(|event| event.title).collect();
            if !holidays.is_empty() {
                title = format!("{title} · {}", holidays.join(", "));
            }
            let tasks = upcoming.days.iter().find(|d| d.day == day).map_or_default(|d| d.tasks.as_slice());
            let card = card(&title, "x-office-calendar-symbolic", "t-aqua", Some(tasks.len()).filter(|n| *n > 0));
            for application in events.iter().filter(|a| a.next.is_some_and(|next| Day::from(next.date()) == day)) {
                card.append(&self.event_row(application));
            }
            rows.extend(tasks.iter().map(|task| (card.clone(), task.clone())));
            self.content.append(&card);
        }
        if let Some(holidays) = self.holidays(today) {
            self.content.append(&holidays);
        }
        let actions = self.actions.clone();
        self.feeder.feed(rows, feed::FIRST, feed::BATCH, move |(card, task)| {
            card.append(&task_rows::row(&actions, &work, task, "t-aqua", true));
        });
    }

    /// A booked event of the job search: the time, the company and the next step; a click opens its preparation.
    fn event_row(&self, application: &daftar_core::Application) -> gtk::Button {
        let row = gtk::Box::builder().spacing(8).build();
        row.append(&gtk::Image::from_icon_name("briefcase-symbolic"));
        if let Some(next) = application.next.filter(|_| application.next_has_time) {
            row.append(&gtk::Label::builder().label(next.format("%H:%M").to_string()).css_classes(["numeric", "daftar-muted"]).build());
        }
        let step =
            application.next_step.as_deref().map_or_else(|| application.company.clone(), |step| format!("{}: {step}", application.company));
        row.append(&gtk::Label::builder().label(&step).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
        let path = application.prep_or_note().to_string();
        let button = gtk::Button::builder().child(&row).css_classes(["flat"]).tooltip_text(&path).build();
        let open = self.actions.open.clone();
        button.connect_clicked(move |_| open(&path, 0));
        button
    }

    /// The holidays and feasts of the next 45 days, under their own heading.
    fn holidays(&self, today: Day) -> Option<gtk::Box> {
        let coming = crate::settings::events(today.adding_days(1), today.adding_days(HOLIDAY_DAYS));
        if coming.is_empty() {
            return None;
        }
        let card = card("Holidays ahead", "starred-symbolic", "t-red", None);
        for happening in coming {
            let when = happening.day.date().format("%a %-d %b").to_string();
            card.append(&muted(&format!("{when} · {}", happening.event.title)));
        }
        Some(card)
    }
}
