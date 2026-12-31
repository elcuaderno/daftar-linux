//! `daftar-cli plan` and the MCP's `plan_day`: the plan of a day
//! (`docs/specs/day-planning.md`, section 3), the day's tasks placed in its
//! free time around the week notes' meetings and the tasks with a time,
//! printed, and with `--write` written at the start of each task's text as
//! Today's Apply writes it; `--clear` takes a task's time away.

use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, TimeZone, Utc};
use serde_json::{Value, json};

use daftar_core::day_plan::{self, Written};
use daftar_core::{
    Areas, Day, DayPlan, ExcludedFiles, Failure, JobNotes, PlanSettings, ShoppingList, TaskAt, TaskLine, Timeline, Vault, VaultEdits,
};

/// What a plan was asked for.
pub struct Request {
    pub day: Day,
    /// An area's id or name, or `none`: only its tasks are planned.
    pub area: Option<String>,
    /// Minutes every task takes, in place of `plan.length`.
    pub length: Option<u32>,
    pub write: bool,
}

/// The plan, the areas' names, and what a write did.
pub struct Outcome {
    pub plan: DayPlan,
    names: HashMap<String, String>,
    pub written: Option<Written>,
}

/// The plan of [request] for the vault at [root], seen in [zone] at [now],
/// written when it asks.
pub fn run<Tz: TimeZone>(root: &Path, hidden: &ExcludedFiles, request: &Request, zone: &Tz, now: DateTime<Utc>) -> Result<Outcome, String> {
    let index = Vault::index(root, None);
    let settings = crate::config(root);
    let areas = Areas::in_vault(root);
    let scope = request.area.as_deref().map(|typed| areas.scope(typed)).transpose()?;
    let jobs = JobNotes::of(&index);
    let work = crate::work::items(root, &index, hidden);
    let mut plan_settings = PlanSettings::of(&settings);
    if let Some(length) = request.length {
        if !(5..=480).contains(&length) {
            return Err(format!("--length is 5 to 480 minutes, not {length}"));
        }
        plan_settings.length = length;
    }
    let working = areas.working_day(request.day, daftar_core::timeline::working_day(&settings));
    let meetings = crate::agenda::meetings(root, request.day);
    // The shopping list's items are no work to plan, and take no time of the day.
    let shopping = ShoppingList::note(&settings);
    let listed = ShoppingList::left_out(work.tasks().to_vec(), shopping.as_deref());
    let timeline = Timeline::new(request.day, &meetings, &listed, zone, Some(now), &working);
    let tasks = day_plan::candidates(&work, request.day, &areas, &jobs, scope.as_ref());
    let tasks = ShoppingList::left_out(tasks, shopping.as_deref());
    let plan = day_plan::plan(&timeline, &tasks, &plan_settings, &areas, &jobs, &HashMap::new());
    let written = request.write.then(|| {
        day_plan::write(root, &plan.placed, &daftar_core::TaskStatuses::load(root), Day::from(now.with_timezone(zone).date_naive()))
    });
    let names = areas.list().iter().map(|a| (a.id.clone(), a.name.clone())).collect();
    Ok(Outcome { plan, names, written })
}

impl Outcome {
    fn name(&self, area: Option<&String>) -> String {
        area.and_then(|id| self.names.get(id)).cloned().unwrap_or_else(|| "No area".into())
    }

    /// The plan as lines: `14:00-15:00`, the area, `path:line` and the
    /// text, by tabs; then the tasks that do not fit, with their lengths.
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .plan
            .placed
            .iter()
            .map(|p| {
                format!("{}\t{}\t{}:{}\t{}", p.range(), self.name(p.area.as_ref()), p.task.path, p.task.task.line + 1, p.task.task.text)
            })
            .collect();
        if !self.plan.unfit.is_empty() {
            lines.push(format!("## Does not fit: {}", self.plan.unfit.len()));
            lines.extend(self.plan.unfit.iter().map(|u| {
                format!(
                    "{}\t{}\t{}:{}\t{}",
                    Timeline::duration(u.minutes),
                    self.name(u.area.as_ref()),
                    u.task.path,
                    u.task.task.line + 1,
                    u.task.task.text
                )
            }));
        }
        lines
    }

    /// The tasks a write refused, a line each for stderr.
    pub fn refused(&self) -> Vec<String> {
        self.written.as_ref().map_or_else(Vec::new, |written| {
            written
                .refused
                .iter()
                .map(|(p, why)| format!("{}:{}\t{}\trefused: {why}", p.task.path, p.task.task.line + 1, p.task.task.text))
                .collect()
        })
    }

    /// The plan as one JSON object: `day`, `placed`, `unfit`, and with a
    /// write `written` (how many) and `refused`.
    pub fn json(&self) -> Value {
        let placed: Vec<Value> = self
            .plan
            .placed
            .iter()
            .map(|p| {
                json!({
                    "start": day_plan::clock(p.start), "end": day_plan::clock(p.end), "minutes": p.end - p.start,
                    "area": p.area, "area_name": self.name(p.area.as_ref()),
                    "path": p.task.path, "line": p.task.task.line + 1, "text": p.task.task.text,
                })
            })
            .collect();
        let unfit: Vec<Value> = self
            .plan
            .unfit
            .iter()
            .map(|u| {
                json!({
                    "minutes": u.minutes, "area": u.area, "area_name": self.name(u.area.as_ref()),
                    "path": u.task.path, "line": u.task.task.line + 1, "text": u.task.task.text,
                })
            })
            .collect();
        let mut object = json!({ "day": self.plan.day.to_string(), "placed": placed, "unfit": unfit });
        if let Some(written) = &self.written {
            object["written"] = written.receipts.len().into();
            object["refused"] = written
                .refused
                .iter()
                .map(|(p, why)| json!({ "path": p.task.path, "line": p.task.task.line + 1, "text": p.task.task.text, "why": why.to_string() }))
                .collect();
        }
        object
    }
}

/// Takes away the time at the start of the task at [target], `path:line`
/// (the line from 1, as `plan` and `tasks` print it): `path:line`, a tab
/// and the task's text after.
pub fn clear(root: &Path, target: &str) -> Result<String, String> {
    let (path, line) = target.rsplit_once(':').ok_or_else(|| format!("{target}: write the task as path:line"))?;
    let line = line.parse::<usize>().ok().filter(|n| *n > 0).ok_or_else(|| format!("{target}: the line is a number from 1"))? - 1;
    let file = VaultEdits::within(root, path).ok_or_else(|| format!("{path} is outside the vault"))?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{path}: {e}"))?;
    let raw = text.split('\n').nth(line).map_or("", |l| l.trim_end_matches('\r'));
    let task = TaskLine::parse(raw, line, "").ok_or_else(|| format!("{target} is no task"))?;
    let at = TaskAt { path: path.to_string(), line, text: task.text };
    VaultEdits::apply(path, root, |text| day_plan::cleared(text, &at)).map_err(|failure| match failure {
        Failure::TaskMoved => format!("{target}: its text starts with no time"),
        other => format!("{target}: {other}"),
    })?;
    let after = day_plan::untimed_line(raw).and_then(|l| TaskLine::parse(&l, line, "")).map_or_else(String::new, |t| t.text);
    Ok(format!("{path}:{}\t{after}", line + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        root
    }

    const SETTINGS: &str = "[areas.avee]\nname = \"Avee Health\"\ntasks = [\"Tasks/Avee.md\"]\nhours = [\"17:00-20:00\"]\n\n[areas.hatchup]\nname = \"HatchUp\"\ntasks = [\"Tasks/HatchUp.md\"]\ntitles = [\"standup\"]\nhours = [\"09:00-17:00\"]\n";

    fn fixture() -> tempfile::TempDir {
        vault(&[
            (".daftar.toml", SETTINGS),
            (
                "Calendar/2026-W50.md",
                "# Week 50\n\nTimes are UTC.\n\n## Wednesday 9 December\n\n- 09:00–09:50 Standup (<me@example.com>)\n",
            ),
            ("Tasks/Avee.md", "- [ ] Review the pull request 📅 2026-12-09\n"),
            ("Tasks/HatchUp.md", "- [ ] Write the brief ⏫ 📅 2026-12-09\n- [ ] Read the deck 📅 2026-12-09\n"),
        ])
    }

    fn request(area: Option<&str>, length: Option<u32>, write: bool) -> Request {
        Request { day: Day::parse("2026-12-09").unwrap(), area: area.map(String::from), length, write }
    }

    fn at_eight() -> DateTime<Utc> {
        Day::parse("2026-12-08").unwrap().date().and_hms_opt(8, 0, 0).unwrap().and_utc()
    }

    #[test]
    fn plan_prints_each_task_in_its_areas_hours() {
        let root = fixture();
        let outcome = run(root.path(), &ExcludedFiles::default(), &request(None, None, false), &Utc, at_eight()).unwrap();
        assert_eq!(
            outcome.lines(),
            [
                "10:00-10:30\tHatchUp\tTasks/HatchUp.md:1\tWrite the brief",
                "10:30-11:00\tHatchUp\tTasks/HatchUp.md:2\tRead the deck",
                "17:00-17:30\tAvee Health\tTasks/Avee.md:1\tReview the pull request",
            ]
        );
        // Without --write nothing is written.
        assert_eq!(std::fs::read_to_string(root.path().join("Tasks/Avee.md")).unwrap(), "- [ ] Review the pull request 📅 2026-12-09\n");
        let json = outcome.json();
        assert_eq!(json["placed"][0]["area"], "hatchup");
        assert_eq!(json["placed"][2]["start"], "17:00");
        assert_eq!(json.get("written"), None);
    }

    #[test]
    fn plan_takes_an_area_and_a_length() {
        let root = fixture();
        let avee = run(root.path(), &ExcludedFiles::default(), &request(Some("Avee Health"), Some(240), false), &Utc, at_eight()).unwrap();
        assert!(avee.plan.placed.is_empty());
        assert_eq!(avee.lines(), ["## Does not fit: 1", "4h\tAvee Health\tTasks/Avee.md:1\tReview the pull request"]);
        assert_eq!(avee.json()["unfit"][0]["minutes"], 240);
        assert!(run(root.path(), &ExcludedFiles::default(), &request(Some("nope"), None, false), &Utc, at_eight()).is_err());
        assert!(run(root.path(), &ExcludedFiles::default(), &request(None, Some(2), false), &Utc, at_eight()).is_err());
    }

    #[test]
    fn plan_write_puts_the_times_on_the_lines_and_clear_takes_one_away() {
        let root = fixture();
        let outcome = run(root.path(), &ExcludedFiles::default(), &request(None, None, true), &Utc, at_eight()).unwrap();
        assert!(outcome.refused().is_empty());
        assert_eq!(outcome.json()["written"], 3);
        let hatchup = std::fs::read_to_string(root.path().join("Tasks/HatchUp.md")).unwrap();
        assert_eq!(hatchup, "- [ ] 10:00-10:30 Write the brief ⏫ 📅 2026-12-09\n- [ ] 10:30-11:00 Read the deck 📅 2026-12-09\n");
        // A second plan keeps the times it wrote.
        let again = run(root.path(), &ExcludedFiles::default(), &request(None, None, false), &Utc, at_eight()).unwrap();
        assert!(again.plan.placed.is_empty() && again.plan.unfit.is_empty());
        assert_eq!(clear(root.path(), "Tasks/HatchUp.md:2").unwrap(), "Tasks/HatchUp.md:2\tRead the deck");
        let cleared = std::fs::read_to_string(root.path().join("Tasks/HatchUp.md")).unwrap();
        assert_eq!(cleared, "- [ ] 10:00-10:30 Write the brief ⏫ 📅 2026-12-09\n- [ ] Read the deck 📅 2026-12-09\n");
        assert_eq!(clear(root.path(), "Tasks/HatchUp.md:2"), Err("Tasks/HatchUp.md:2: its text starts with no time".into()));
        assert!(clear(root.path(), "Tasks/HatchUp.md").is_err());
    }
}
