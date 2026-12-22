//! Plan Day (`docs/specs/day-planning.md`, section 3.5): a dialog that
//! lists today's plan, the tasks placed in the free time in time order,
//! each with its start and end, its area's badge, its text, a length that
//! `−` and `+` change by `plan.step` (each change places the plan again)
//! and a check box to leave it out; then Does not fit, each with Postpone
//! to the next working day, and Postpone All. Apply writes every checked
//! task at once; nothing is written before.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use chrono::{Local, Utc};

use adw::prelude::*;

use daftar_core::day_plan::{self, DayPlan, PlanSettings, Written};
use daftar_core::{Areas, Day, JobNotes, Meeting, Timeline, Vault};

use crate::store::VaultStore;

/// Draws the dialog's rows again.
type Redraw = Rc<dyn Fn()>;

/// What the dialog keeps between two placings.
struct State {
    store: Rc<VaultStore>,
    settings: PlanSettings,
    /// The lengths changed with − and +, by `path:line`.
    lengths: HashMap<String, u32>,
    /// The tasks left out, by `path:line`.
    skipped: HashSet<String>,
    plan: DayPlan,
}

impl State {
    /// Today's plan of the focus's tasks, with the lengths changed so far.
    fn place(&mut self) {
        self.plan = plan(&self.store, &self.settings, &self.lengths);
    }
}

/// Today's plan in [store]: every meeting and task with a time takes its
/// time, whatever the focus; only the focus's tasks are planned.
fn plan(store: &VaultStore, settings: &PlanSettings, lengths: &HashMap<String, u32>) -> DayPlan {
    let today = Day::today();
    let (areas, focus) = (store.areas(), store.focus());
    let jobs = JobNotes::of(&store.index());
    let file = daftar_core::Settings::read(&store.root);
    let working = areas.working_day(today, daftar_core::timeline::working_day(file.file()));
    let meetings: Vec<Meeting> =
        store.calendar_days(today.adding_days(-1), 2).iter().filter(|d| d.day <= today).flat_map(|d| d.meetings.clone()).collect();
    let work = store.work();
    let timeline = Timeline::new(today, &meetings, work.tasks(), &Local, Some(Utc::now()), &working);
    let tasks = day_plan::candidates(&work, today, &areas, &jobs, focus.as_ref());
    day_plan::plan(&timeline, &tasks, settings, &areas, &jobs, lengths)
}

/// Opens Plan Day over [parent]. [applied] gets what Apply wrote; [postponed]
/// is called after a task is postponed, so the page shows it.
pub fn present(parent: &impl IsA<gtk::Widget>, store: Rc<VaultStore>, applied: impl Fn(Written) + 'static, postponed: impl Fn() + 'static) {
    let settings = PlanSettings::of(daftar_core::Settings::read(&store.root).file());
    let first = plan(&store, &settings, &HashMap::new());
    let state = Rc::new(RefCell::new(State { store, settings, lengths: HashMap::new(), skipped: HashSet::new(), plan: first }));

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();
    let head = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(3).build();
    head.append(&gtk::Label::builder().label("Plan Day").xalign(0.0).css_classes(["title-2"]).build());
    head.append(
        &gtk::Label::builder().label(Day::today().date().format("%A %-d %B").to_string()).xalign(0.0).css_classes(["dimmed"]).build(),
    );
    content.append(&head);
    let rows = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    content.append(&rows);
    let scroller =
        gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).child(&content).build();

    let apply = gtk::Button::builder().label("Apply").css_classes(["pill", "suggested-action"]).build();
    let cancel = gtk::Button::builder().label("Cancel").css_classes(["pill"]).build();
    let buttons = gtk::Box::builder().spacing(8).halign(gtk::Align::End).margin_start(24).margin_end(24).margin_bottom(24).build();
    buttons.append(&cancel);
    buttons.append(&apply);
    let outer = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    outer.append(&scroller);
    outer.append(&buttons);
    let dialog = adw::Dialog::builder().title("Plan Day").content_width(640).child(&outer).build();

    let postponed: Rc<dyn Fn()> = Rc::new(postponed);
    let fill: Rc<RefCell<Option<Redraw>>> = Rc::default();
    let draw: Redraw = {
        let (state, rows, apply, fill_again) = (state.clone(), rows, apply.clone(), fill.clone());
        Rc::new(move || {
            let again = fill_again.borrow().clone();
            let Some(again) = again else { return };
            draw_rows(&rows, &state, &again, &postponed);
            let state = state.borrow();
            apply.set_sensitive(state.plan.placed.iter().any(|p| !state.skipped.contains(&p.task.id())));
        })
    };
    *fill.borrow_mut() = Some(draw.clone());
    draw();
    // The rows draw themselves again through [fill]; closed, it lets them go.
    dialog.connect_closed(move |_| {
        fill.borrow_mut().take();
    });

    {
        let dialog = dialog.clone();
        cancel.connect_clicked(move |_| {
            dialog.close();
        });
    }
    {
        let dialog = dialog.clone();
        apply.connect_clicked(move |_| {
            let (store, chosen) = {
                let state = state.borrow();
                let chosen: Vec<_> = state.plan.placed.iter().filter(|p| !state.skipped.contains(&p.task.id())).cloned().collect();
                (state.store.clone(), chosen)
            };
            dialog.close();
            applied(store.apply_plan(&chosen));
        });
    }
    dialog.set_default_widget(Some(&apply));
    dialog.present(Some(parent));
}

/// The plan's rows into [rows], again: the placed tasks, then Does not fit.
fn draw_rows(rows: &gtk::Box, state: &Rc<RefCell<State>>, again: &Rc<dyn Fn()>, postponed: &Rc<dyn Fn()>) {
    while let Some(child) = rows.first_child() {
        rows.remove(&child);
    }
    let (areas, plan, step) = {
        let state = state.borrow();
        (state.store.areas(), state.plan.clone(), state.settings.step)
    };
    if plan.placed.is_empty() && plan.unfit.is_empty() {
        rows.append(&crate::today::muted("Nothing to plan: no task of the day is left without a time."));
        return;
    }
    if !plan.placed.is_empty() {
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        for placed in &plan.placed {
            let id = placed.task.id();
            let row = gtk::Box::builder().spacing(10).margin_top(6).margin_bottom(6).margin_start(10).margin_end(10).build();
            let check = gtk::CheckButton::builder().active(!state.borrow().skipped.contains(&id)).tooltip_text("Plan this task").build();
            check.update_property(&[gtk::accessible::Property::Label(&crate::task_rows::box_label("Plan", &placed.task.task.text))]);
            {
                let (state, id, again) = (state.clone(), id.clone(), again.clone());
                // Leaving a task out does not place the others again.
                check.connect_toggled(move |check| {
                    let mut state = state.borrow_mut();
                    if check.is_active() {
                        state.skipped.remove(&id);
                    } else {
                        state.skipped.insert(id.clone());
                    }
                    drop(state);
                    again();
                });
            }
            row.append(&check);
            row.append(&gtk::Label::builder().label(placed.range()).width_chars(11).xalign(0.0).css_classes(["numeric"]).build());
            row.append(&words(&areas, placed.area.as_deref(), &placed.task.task.text, &placed.task.path));
            row.append(&length(state, &id, placed.end - placed.start, step, again));
            list.append(&row);
        }
        rows.append(&list);
    }
    if !plan.unfit.is_empty() {
        let head = gtk::Box::builder().spacing(8).build();
        head.append(
            &gtk::Label::builder()
                .label(format!("Does not fit · {}", plan.unfit.len()))
                .xalign(0.0)
                .hexpand(true)
                .css_classes(["heading"])
                .build(),
        );
        let to = {
            let state = state.borrow();
            let file = daftar_core::Settings::read(&state.store.root);
            day_plan::next_working_day(&areas, plan.day, daftar_core::timeline::working_day(file.file()))
        };
        let when = crate::task_edit::relative(to, Day::today());
        let all = gtk::Button::builder().label("Postpone All").css_classes(["flat", "pill"]).tooltip_text(format!("To {when}")).build();
        {
            let (state, again, postponed, unfit) = (state.clone(), again.clone(), postponed.clone(), plan.unfit.clone());
            all.connect_clicked(move |_| {
                let store = state.borrow().store.clone();
                for task in &unfit {
                    let _ = store.move_task(&task.task, &day_plan::postponed_to(&task.task, to));
                }
                state.borrow_mut().place();
                postponed();
                again();
            });
        }
        head.append(&all);
        rows.append(&head);
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        for unfit in &plan.unfit {
            let row = gtk::Box::builder().spacing(10).margin_top(6).margin_bottom(6).margin_start(10).margin_end(10).build();
            row.append(&words(&areas, unfit.area.as_deref(), &unfit.task.task.text, &unfit.task.path));
            row.append(&length(state, &unfit.task.id(), unfit.minutes, step, again));
            let button = gtk::Button::builder().label(format!("Postpone to {when}")).css_classes(["flat", "pill"]).build();
            {
                let (state, again, postponed, task) = (state.clone(), again.clone(), postponed.clone(), unfit.task.clone());
                button.connect_clicked(move |_| {
                    let store = state.borrow().store.clone();
                    let _ = store.move_task(&task, &day_plan::postponed_to(&task, to));
                    state.borrow_mut().place();
                    postponed();
                    again();
                });
            }
            row.append(&button);
            list.append(&row);
        }
        rows.append(&list);
    }
}

/// A task's area badge, its text and its note.
fn words(areas: &Areas, area: Option<&str>, text: &str, path: &str) -> gtk::Box {
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
    let line = gtk::Box::builder().spacing(6).build();
    if let Some(area) = area.and_then(|id| areas.get(id)) {
        line.append(
            &gtk::Label::builder()
                .label(&area.name)
                .valign(gtk::Align::Center)
                .css_classes(["daftar-area-badge", &format!("area-{}", area.color)])
                .build(),
        );
    }
    line.append(
        &gtk::Label::builder()
            .label(crate::today::plain(text))
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .tooltip_text(crate::today::plain(text))
            .build(),
    );
    column.append(&line);
    column.append(&gtk::Label::builder().label(Vault::title(path)).xalign(0.0).css_classes(["caption", "dimmed"]).build());
    column
}

/// The task's length with `−` and `+`, which change it by [step] minutes,
/// from [step] to 8 hours, and place the plan again.
fn length(state: &Rc<RefCell<State>>, id: &str, minutes: u32, step: u32, again: &Rc<dyn Fn()>) -> gtk::Box {
    let controls = gtk::Box::builder().spacing(2).valign(gtk::Align::Center).css_classes(["linked"]).build();
    let less = gtk::Button::builder().label("−").tooltip_text("Shorter").sensitive(minutes > step).build();
    let more = gtk::Button::builder().label("+").tooltip_text("Longer").sensitive(minutes + step <= 480).build();
    controls.append(&less);
    controls.append(&gtk::Label::builder().label(Timeline::duration(minutes)).width_chars(7).css_classes(["numeric"]).build());
    controls.append(&more);
    for (button, change) in [(less, -1i64), (more, 1)] {
        let (state, id, again) = (state.clone(), id.to_string(), again.clone());
        button.connect_clicked(move |_| {
            let next = (i64::from(minutes) + change * i64::from(step)).clamp(i64::from(step), 480);
            let mut state = state.borrow_mut();
            state.lengths.insert(id.clone(), u32::try_from(next).unwrap_or(minutes));
            state.place();
            drop(state);
            again();
        });
    }
    controls
}
