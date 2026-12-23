//! The cases every app runs, `docs/specs/cases/`: a line in, the result
//! out. The format is in the README beside them. Daftar for macOS and
//! Android run the same files, so the three keep one rule.

use std::collections::BTreeSet;
use std::path::Path;

use daftar_core::task_line::Unit;
use daftar_core::{Day, ParsedTask, Postpone, Recurrence, TaskBoard, TaskLine, TaskStatuses};
use serde_json::{Map, Value, json};

/// The version of the format this runner reads.
const VERSION: u64 = 1;

/// What a run of one case says: the result as JSON, or what is wrong with the case.
type Outcome = Result<Value, String>;

/// The parts of a case, each read by name, so a part no runner knows fails
/// rather than being passed over.
struct Parts<'a> {
    object: &'a Map<String, Value>,
    known: BTreeSet<&'a str>,
}

impl<'a> Parts<'a> {
    fn new(object: &'a Map<String, Value>) -> Parts<'a> {
        Parts { object, known: BTreeSet::new() }
    }

    fn get(&mut self, key: &'a str) -> Option<&'a Value> {
        self.known.insert(key);
        self.object.get(key)
    }

    fn optional(&mut self, key: &'a str) -> Result<Option<&'a str>, String> {
        self.get(key).map(|value| value.as_str().ok_or_else(|| format!("{key} is a string"))).transpose()
    }

    fn text(&mut self, key: &'a str) -> Result<&'a str, String> {
        self.optional(key)?.ok_or_else(|| format!("{key} is missing"))
    }

    fn day(&mut self, key: &'a str) -> Result<Day, String> {
        Day::parse(self.text(key)?).ok_or_else(|| format!("{key} is a day"))
    }

    fn finish(self) -> Result<(), String> {
        let unknown: Vec<&str> = self.object.keys().map(String::as_str).filter(|key| !self.known.contains(key)).collect();
        if unknown.is_empty() { Ok(()) } else { Err(format!("this runner does not know {}", unknown.join(", "))) }
    }
}

/// The result of a case of [kind].
fn run(kind: &str, case: &mut Parts) -> Outcome {
    match kind {
        "task-read" => Ok(TaskLine::parse(case.text("line")?, 0, "").map_or(Value::Null, |task| read(&task))),
        "task-tick" => Ok(json!(TaskLine::toggled(case.text("line")?, case.text("today")?))),
        "task-status" => {
            let (line, today) = (case.text("line")?, case.text("today")?);
            let mut symbol = case.text("status")?.chars();
            let (Some(status), None) = (symbol.next(), symbol.next()) else { return Err("status is one character".into()) };
            Ok(json!(TaskLine::with_status_waiting(line, status, case.optional("reason")?, case.optional("waiting")?, today)))
        }
        "task-postpone" => {
            let by = Postpone::from_name(case.text("by")?).ok_or("by is no amount")?;
            let moved = TaskBoard::moved(case.text("line")?, &daftar_core::BoardDrop::Postpone(by), case.day("today")?);
            Ok(json!(moved.map(|lines| lines.join("\n"))))
        }
        "repeat-rule" => Ok(Recurrence::parse(case.text("rule")?).map_or(Value::Null, |rule| {
            let unit = match rule.unit {
                Unit::Day => "day",
                Unit::Week => "week",
                Unit::Month => "month",
                Unit::Year => "year",
                Unit::JalaliMonth => "jalali_month",
                Unit::JalaliYear => "jalali_year",
            };
            json!({ "amount": rule.amount, "unit": unit, "when_done": rule.when_done })
        })),
        "repeat-days" => {
            let rule = Recurrence::parse(case.text("rule")?).ok_or("the rule is refused")?;
            let (mut from, mut today) = (case.day("from")?, case.day("today")?);
            let count = case.get("expect").and_then(Value::as_array).map_or(1, Vec::len);
            let mut days = Vec::new();
            for _ in 0..count {
                let Some(next) = rule.next(if rule.when_done { today } else { from }, today) else { return Ok(Value::Null) };
                days.push(next.to_string());
                (from, today) = (next, next);
            }
            Ok(json!(days))
        }
        _ => Err(format!("this runner does not know the kind {kind}")),
    }
}

/// [task] as a case says it: a part it lacks is left out.
fn read(task: &ParsedTask) -> Value {
    let mut out = json!({ "status": task.status.to_string(), "text": task.text });
    let parts = [
        ("created", &task.created),
        ("start", &task.start),
        ("scheduled", &task.scheduled),
        ("due", &task.due),
        ("done", &task.done),
        ("cancelled", &task.cancelled),
        ("priority", &task.priority),
        ("recurring", &task.recurring),
        ("id", &task.id),
        ("reason", &task.reason),
        ("waiting", &task.waiting),
        ("epic", &task.epic),
    ];
    for (key, value) in parts {
        if let Some(value) = value {
            out[key] = json!(value);
        }
    }
    if !task.depends_on.is_empty() {
        out["depends_on"] = json!(task.depends_on);
    }
    out
}

/// The vault's own statuses of a file, as the Tasks plugin's settings write them.
fn statuses(file: &mut Parts) -> Result<TaskStatuses, String> {
    let mut custom = Vec::new();
    for status in file.get("statuses").map_or(Ok(&Vec::new()), |list| list.as_array().ok_or("statuses is a list"))? {
        let mut status = Parts::new(status.as_object().ok_or("a status is an object")?);
        let (symbol, name) = (status.text("symbol")?, status.text("name")?);
        custom.push(json!({ "symbol": symbol, "name": name, "nextStatusSymbol": status.text("next")?, "type": status.text("type")? }));
        status.finish()?;
    }
    let read = TaskStatuses::from_json(&json!({ "statusSettings": { "customStatuses": custom } }).to_string());
    // The four of every vault, then each of the file's: one left out would be read as to do.
    if read.all.len() == 4 + custom.len() { Ok(read) } else { Err("a status of the file is not read".into()) }
}

/// What is wrong with the cases of [text]; each case's name goes in [names].
fn failures(text: &str, names: &mut BTreeSet<String>) -> Result<Vec<String>, String> {
    let file: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut file = Parts::new(file.as_object().ok_or("the file is an object")?);
    let version = file.get("version").and_then(Value::as_u64);
    if version != Some(VERSION) {
        return Err(format!("this runner reads version {VERSION}, not {version:?}"));
    }
    let kind = file.text("kind")?;
    file.text("about")?;
    TaskStatuses::set_current(statuses(&mut file)?);
    let cases = file.get("cases").and_then(Value::as_array).filter(|cases| !cases.is_empty()).ok_or("the file has no cases")?;
    file.finish()?;
    let mut failed = Vec::new();
    for (at, case) in cases.iter().enumerate() {
        let mut parts = Parts::new(case.as_object().ok_or_else(|| format!("case {at} is an object"))?);
        let name = parts.text("name").map_err(|e| format!("case {at}: {e}"))?;
        if !names.insert(name.to_string()) {
            failed.push(format!("{name}: two cases have this name"));
        }
        let checked = parts.text("spec").and_then(|_| {
            let expected = parts.get("expect").ok_or("expect is missing")?;
            let got = run(kind, &mut parts)?;
            parts.finish()?;
            if got == *expected { Ok(()) } else { Err(format!("\n  expected {expected}\n  got      {got}")) }
        });
        if let Err(why) = checked {
            failed.push(format!("{name}: {why}"));
        }
    }
    Ok(failed)
}

/// One test, in a process of its own: the statuses in use are the process's.
#[test]
fn every_shared_case_holds() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/specs/cases");
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    files.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
    files.sort();
    assert!(!files.is_empty(), "no cases in {}", folder.display());
    let (mut names, mut failed) = (BTreeSet::new(), Vec::new());
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        match failures(&std::fs::read_to_string(&path).unwrap(), &mut names) {
            Ok(cases) => failed.extend(cases.into_iter().map(|case| format!("{file}: {case}"))),
            Err(why) => failed.push(format!("{file}: {why}")),
        }
    }

    // A file or a case the runner cannot read fails, never passes as nothing to check.
    let case = |version: u32, kind: &str, more: &str| {
        let text = format!(
            r#"{{"version":{version},"kind":"{kind}","about":"","cases":[{{"name":"a","spec":"","rule":"every day","expect":{{"amount":1,"unit":"day","when_done":false}}{more}}}]}}"#
        );
        failures(&text, &mut BTreeSet::new())
    };
    assert_eq!(case(1, "repeat-rule", ""), Ok(vec![]));
    assert!(case(2, "repeat-rule", "").is_err());
    assert!(case(1, "repeat-rules", "").unwrap()[0].contains("does not know the kind"));
    assert!(case(1, "repeat-rule", r#","zone":"UTC""#).unwrap()[0].contains("does not know zone"));

    assert!(failed.is_empty(), "{} of {} cases failed\n{}", failed.len(), names.len(), failed.join("\n"));
}
