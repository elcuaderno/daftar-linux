//! `daftar-cli late`, `track`, `ahead` and `shopping`, and the MCP's
//! `late_tasks`, `trackers`, `log_tracker` and `dates_ahead`: the late tasks
//! to decide (`docs/specs/guided-review.md`), the trackers
//! (`docs/specs/trackers.md`), the days marked in the notes
//! (`docs/specs/dates-ahead.md`) and the shopping list
//! (`docs/specs/shopping-list.md`).

use std::path::Path;

use serde_json::{Value, json};

use daftar_core::{
    Added, ConfigFile, DateAhead, DateField, DatesAhead, Day, ExcludedFiles, GuidedReview, ShoppingList, TaskStatuses, Tracker,
    TrackerFailure, Vault, VaultEdits, VaultIndex,
};

/// The days of entries `track --json` gives when none are asked for: five weeks.
pub const TRACK_DAYS: i64 = 35;
/// How many days ahead `vault_brief` names a marked day.
const SOON: i64 = 30;

/// The late tasks to decide, the oldest first; [json] one array.
pub fn late(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles, settings: &ConfigFile, today: Day, json: bool) -> Vec<String> {
    let shopping = ShoppingList::note(settings);
    let late = GuidedReview::late(&hidden.tasks(index), today, &TaskStatuses::load(root), shopping.as_deref());
    if json {
        let rows = late.iter().map(|late| {
            json!({
                "path": late.task.path, "line": late.task.task.line + 1, "text": late.task.task.text,
                "day": late.day.to_string(), "days_late": late.days_late, "repeats": late.task.task.recurring.is_some(),
            })
        });
        return vec![Value::Array(rows.collect()).to_string()];
    }
    late.iter()
        .map(|late| format!("{}:{}\t{}d\t{}", late.task.path, late.task.task.line + 1, late.days_late, late.task.task.text))
        .collect()
}

fn note_text(root: &Path, tracker: &Tracker) -> Option<String> {
    VaultEdits::text_within(root, &tracker.note)
}

/// The trackers: those asked for on [today] as `id`, a tab, the name, a tab
/// and the value or `-`; [json] one array of them all, with the entries of
/// the last [days] days.
pub fn trackers(root: &Path, settings: &ConfigFile, today: Day, days: i64, json: bool) -> Vec<String> {
    let all = Tracker::all(settings);
    if json {
        let rows = all.iter().map(|tracker| {
            let text = note_text(root, tracker).unwrap_or_default();
            let entries = tracker.entries(&text, today, days);
            let entries: Vec<Value> = entries.into_iter().map(|(day, value)| json!({ "day": day.to_string(), "value": value })).collect();
            json!({
                "id": tracker.id, "name": tracker.name, "kind": tracker.kind.name(), "unit": tracker.unit,
                "asked": tracker.asks_on(today), "value": tracker.value(&text, today), "entries": entries,
            })
        });
        return vec![Value::Array(rows.collect()).to_string()];
    }
    all.iter()
        .filter(|tracker| tracker.asks_on(today))
        .map(|tracker| {
            let value = tracker.value(&note_text(root, tracker).unwrap_or_default(), today);
            let value = value.map_or_else(|| "-".to_string(), |value| shown(tracker, &value));
            format!("{}\t{}\t{value}", tracker.id, tracker.name)
        })
        .collect()
}

/// [value] with the tracker's unit; `done` for a check.
fn shown(tracker: &Tracker, value: &str) -> String {
    match &tracker.unit {
        _ if value.is_empty() => "done".to_string(),
        Some(unit) => format!("{value} {unit}"),
        None => value.to_string(),
    }
}

/// Logs [value] for the tracker [id] on [day]; the note and what it says now.
pub fn log(root: &Path, settings: &ConfigFile, id: &str, value: &str, day: Day) -> Result<String, String> {
    let all = Tracker::all(settings);
    let tracker = all.iter().find(|tracker| tracker.id == id).ok_or_else(|| {
        let ids: Vec<&str> = all.iter().map(|tracker| tracker.id.as_str()).collect();
        if ids.is_empty() { "the settings have no [trackers.<id>]".to_string() } else { format!("no tracker {id}: {}", ids.join(", ")) }
    })?;
    let text = note_text(root, tracker).ok_or_else(|| TrackerFailure::NoNote(tracker.note.clone()).to_string())?;
    // Refused here with its own words; the write below reads the note again.
    tracker.logged(&text, day, value).map_err(|failure| failure.to_string())?;
    VaultEdits::apply(&tracker.note, root, |now| tracker.logged(now, day, value).map_err(|_| daftar_core::Failure::TextMoved))
        .map_err(|e| format!("{}: {e}", tracker.note))?;
    let now = tracker.value(&note_text(root, tracker).unwrap_or_default(), day).unwrap_or_default();
    Ok(format!("{}\t{day}\t{}", tracker.note, shown(tracker, &now)))
}

/// Every day marked in the notes of [index] that are not left out.
pub fn dates(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles) -> Vec<DateField> {
    let paths = index.notes.keys().filter(|path| !hidden.contains(path));
    paths.flat_map(|path| VaultEdits::text_within(root, path).map_or_default(|text| DatesAhead::in_note(path, &text))).collect()
}

/// The marked days: the expired, then those up to [days] days ahead, or as
/// many months as the settings say; [json] one array.
pub fn ahead(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles, today: Day, until: Day, json: bool) -> Vec<String> {
    let list = DatesAhead::new(dates(root, index, hidden), today, until);
    let all = list.expired.iter().chain(&list.ahead);
    if json {
        let rows = all.map(|date| {
            json!({
                "path": date.field.path, "line": date.field.line + 1, "day": date.day.to_string(), "days": date.days,
                "kind": date.field.kind.name(), "label": date.field.label, "years": date.years,
            })
        });
        return vec![Value::Array(rows.collect()).to_string()];
    }
    all.map(date_line).collect()
}

fn date_line(date: &DateAhead) -> String {
    format!("{}:{}\t{}\t{}\t{}", date.field.path, date.field.line + 1, date.day, date.days, date.title())
}

/// What `vault_brief` says of the marked days: the expired and the ones
/// within a month; nothing when there are none.
pub fn brief(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles, today: Day) -> Vec<String> {
    let list = DatesAhead::new(dates(root, index, hidden), today, today.adding_days(SOON));
    if list.expired.is_empty() && list.ahead.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![format!("\n## Dates: {} expired, {} in the next {SOON} days", list.expired.len(), list.ahead.len())];
    lines.extend(list.expired.iter().chain(&list.ahead).map(date_line));
    lines
}

fn shopping_note(settings: &ConfigFile) -> Result<String, String> {
    ShoppingList::note(settings).ok_or_else(|| "`note` of [shopping] is not set: name the list's note in .daftar.toml".to_string())
}

/// What is to buy, a line each; [json] one array.
pub fn shopping(root: &Path, settings: &ConfigFile, json: bool) -> Result<Vec<String>, String> {
    let text = VaultEdits::text_within(root, &shopping_note(settings)?).unwrap_or_default();
    let items = ShoppingList::to_buy(&text, &TaskStatuses::load(root));
    if json {
        let rows = items.iter().map(|item| json!({ "line": item.line + 1, "text": item.text, "section": item.section }));
        return Ok(vec![Value::Array(rows.collect()).to_string()]);
    }
    Ok(items.into_iter().map(|item| item.text).collect())
}

/// Adds [item] to the shopping list, whose note is made when it is not
/// there; what it did.
pub fn add_shopping(root: &Path, settings: &ConfigFile, item: &str, today: Day) -> Result<String, String> {
    let note = shopping_note(settings)?;
    let statuses = TaskStatuses::load(root);
    let text = VaultEdits::text_within(root, &note);
    let said = match ShoppingList::added(text.as_deref().unwrap_or_default(), item, today, &statuses) {
        Added::Written(said) => said,
        Added::There => return Ok(format!("{note}\tthere already")),
        Added::InCode => return Err(format!("A code block in {note} is not closed")),
        Added::Empty => return Err("nothing to add".to_string()),
    };
    if text.is_none() {
        VaultEdits::create(&note, root, &said).map_err(|e| format!("{note}: {e}"))?;
    } else {
        let add = |now: &str| match ShoppingList::added(now, item, today, &statuses) {
            Added::Written(said) => Ok(said),
            _ => Err(daftar_core::Failure::TextMoved),
        };
        VaultEdits::apply(&note, root, add).map_err(|e| format!("{note}: {e}"))?;
    }
    Ok(format!("{}\t{}", Vault::title(&note), item.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SETTINGS: &str = "[shopping]\nnote = \"Shop.md\"\n[trackers.weight]\nname = \"Weight\"\nnote = \"Weight.md\"\nkind = \"number\"\nunit = \"kg\"\nline = \"- {date:YYYY-MM-DD}: {value} kg\"\n";

    fn today() -> Day {
        Day::parse("2026-12-27").unwrap()
    }

    fn vault(notes: &[(&str, &str)]) -> (tempfile::TempDir, VaultIndex, ConfigFile) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in notes {
            fs::write(root.path().join(path), text).unwrap();
        }
        let index = Vault::index(root.path(), None);
        (root, index, ConfigFile::new(SETTINGS))
    }

    #[test]
    fn late_tasks_are_listed_without_the_shopping() {
        let (root, index, settings) =
            vault(&[("Work.md", "- [ ] Call ⏳ 2026-12-20 🔁 every week\n"), ("Shop.md", "- [ ] Bread ⏳ 2026-12-20\n")]);
        let said = |json| late(root.path(), &index, &ExcludedFiles::default(), &settings, today(), json);
        assert_eq!(said(false), ["Work.md:1\t7d\tCall"]);
        let rows: Value = serde_json::from_str(&said(true)[0]).unwrap();
        assert_eq!(rows[0]["days_late"], 7);
        assert_eq!(rows[0]["repeats"], true);
    }

    #[test]
    fn a_tracker_is_logged_and_listed() {
        let (root, _, settings) = vault(&[("Weight.md", "- 2026-12-20: 81 kg\n")]);
        assert_eq!(trackers(root.path(), &settings, today(), 35, false), ["weight\tWeight\t-"]);
        assert_eq!(log(root.path(), &settings, "weight", "80,2", today()).unwrap(), "Weight.md\t2026-12-27\t80.2 kg");
        assert_eq!(fs::read_to_string(root.path().join("Weight.md")).unwrap(), "- 2026-12-20: 81 kg\n- 2026-12-27: 80.2 kg\n");
        assert_eq!(trackers(root.path(), &settings, today(), 35, false), ["weight\tWeight\t80.2 kg"]);
        let rows: Value = serde_json::from_str(&trackers(root.path(), &settings, today(), 35, true)[0]).unwrap();
        assert_eq!(rows[0]["entries"].as_array().unwrap().len(), 2);
        assert!(log(root.path(), &settings, "sleep", "8", today()).unwrap_err().contains("weight"));
        assert!(log(root.path(), &settings, "weight", "heavy", today()).is_err());
        fs::remove_file(root.path().join("Weight.md")).unwrap();
        assert_eq!(log(root.path(), &settings, "weight", "80", today()).unwrap_err(), "No note Weight.md");
    }

    #[test]
    fn marked_days_are_listed() {
        let (root, index, _) =
            vault(&[("Papers.md", "Card [expires:: 2027-01-10 Card]\nOld [expires:: 2026-12-01 Old]\nFar [expires:: 2027-06-01 Far]\n")]);
        let none = ExcludedFiles::default();
        let said = ahead(root.path(), &index, &none, today(), today().adding_days(30), false);
        assert_eq!(said, ["Papers.md:2\t2026-12-01\t-26\tOld", "Papers.md:1\t2027-01-10\t14\tCard"]);
        assert!(brief(root.path(), &index, &none, today())[0].contains("1 expired, 1 in the next 30 days"));
        let rows: Value = serde_json::from_str(&ahead(root.path(), &index, &none, today(), today(), true)[0]).unwrap();
        assert_eq!(rows[0]["kind"], "expires");
    }

    #[test]
    fn the_shopping_list_is_made_and_added_to() {
        let (root, _, settings) = vault(&[]);
        assert!(shopping(root.path(), &settings, false).unwrap().is_empty());
        add_shopping(root.path(), &settings, "Eggs", today()).unwrap();
        assert!(add_shopping(root.path(), &settings, "eggs", today()).unwrap().contains("there already"));
        add_shopping(root.path(), &settings, "Bread", today()).unwrap();
        assert_eq!(shopping(root.path(), &settings, false).unwrap(), ["Eggs", "Bread"]);
        assert!(shopping(root.path(), &ConfigFile::new(""), false).is_err());
    }
}
