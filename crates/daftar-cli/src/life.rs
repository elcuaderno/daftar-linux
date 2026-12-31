//! `daftar-cli late`, `track`, `ahead` and `shopping`, and the MCP's
//! `late_tasks`, `trackers`, `log_tracker` and `dates_ahead`: the late tasks
//! to decide (`docs/specs/guided-review.md`), the trackers
//! (`docs/specs/trackers.md`), the days marked in the notes
//! (`docs/specs/dates-ahead.md`) and the shopping list
//! (`docs/specs/shopping-list.md`).

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

use daftar_core::{
    Added, ConfigFile, DateAhead, DateField, DatesAhead, Day, ExcludedFiles, GuidedReview, MovedItem, SharedItems, ShoppingList,
    TaskStatuses, Tracker, TrackerFailure, Vault, VaultEdits, VaultIndex, VaultTask,
};

/// The days of entries `track --json` gives when none are asked for: five weeks.
pub const TRACK_DAYS: i64 = 35;
/// How many days ahead `vault_brief` names a marked day.
const SOON: i64 = 30;

/// The tasks the lists and their counts are made of: the ones of the notes
/// shown, without the shopping list's (`docs/specs/shopping-list.md`, section 1).
pub fn listed(settings: &ConfigFile, index: &VaultIndex, hidden: &ExcludedFiles) -> Vec<VaultTask> {
    ShoppingList::left_out(hidden.tasks(index), ShoppingList::note(settings).as_deref())
}

/// [listed], for a list of the notes under [path]: the shopping list's items
/// too when [path] is its note, since that asks for them by name.
pub fn listed_under(settings: &ConfigFile, index: &VaultIndex, hidden: &ExcludedFiles, path: Option<&str>) -> Vec<VaultTask> {
    if names_the_shopping_list(settings, path) { hidden.tasks(index) } else { listed(settings, index, hidden) }
}

/// Whether [path] is the shopping list's note, with its `.md` or without.
pub fn names_the_shopping_list(settings: &ConfigFile, path: Option<&str>) -> bool {
    let note = ShoppingList::note(settings);
    path.zip(note.as_deref()).is_some_and(|(path, note)| path == note || note.strip_suffix(".md") == Some(path))
}

/// The late tasks to decide, the oldest first; [json] one array.
pub fn late(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles, settings: &ConfigFile, today: Day, json: bool) -> Vec<String> {
    let late = GuidedReview::late(&listed(settings, index, hidden), today, &TaskStatuses::load(root), None);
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

/// What `shopping add` and `shopping move` write to.
pub struct Shelf<'a> {
    /// The heading the items go under, made when it is not there; none
    /// chosen, the first that has tasks.
    pub section: Option<&'a str>,
    /// Items to buy under another heading are moved to [section].
    pub bring: bool,
}

/// Adds [items] to the shopping list in one write, its note made when it
/// is not there; a line for each: the list, the item and what was not added.
pub fn add_shopping(root: &Path, settings: &ConfigFile, items: &[String], shelf: &Shelf, today: Day) -> Result<Vec<String>, String> {
    let note = shopping_note(settings)?;
    let statuses = TaskStatuses::load(root);
    let mut lines = Vec::new();
    write_shopping(root, &note, |text| {
        let look = ShoppingList::look(text, items, shelf.section, &statuses);
        let written = match ShoppingList::added_all(text, items, shelf.section, shelf.bring, today, &statuses) {
            Added::Written(written) => written,
            Added::There => text.to_string(),
            Added::InCode => return Err(not_closed(&note)),
            Added::Empty => return Err("nothing to add".to_string()),
        };
        // Read again: an item in a quote stays where it is.
        let brought: HashSet<String> =
            ShoppingList::look(&written, items, shelf.section, &statuses).here.into_iter().map(|(item, _)| item).collect();
        let list = Vault::title(&note);
        let under = |section: &str| if section.is_empty() { String::new() } else { format!(", under {section}") };
        lines = look.new.iter().map(|item| format!("{list}\t{item}")).collect();
        lines.extend(look.elsewhere.iter().map(|(item, from)| {
            if brought.contains(item) { moved_line(&list, item, from) } else { format!("{list}\t{item}\tthere already{}", under(from)) }
        }));
        lines.extend(look.here.iter().map(|(item, section)| format!("{list}\t{item}\tthere already{}", under(section))));
        Ok(written)
    })?;
    Ok(lines)
}

/// Moves the item to buy that reads as [item] to [section] of the shopping
/// list, with its lines; what it did.
pub fn move_shopping(root: &Path, settings: &ConfigFile, item: &str, section: &str) -> Result<String, String> {
    let note = shopping_note(settings)?;
    let statuses = TaskStatuses::load(root);
    let list = Vault::title(&note);
    let mut line = String::new();
    if section.trim_matches(|c: char| c == '#' || c.is_whitespace()).is_empty() {
        return Err("name the section to move it to".to_string());
    }
    write_shopping(root, &note, |text| {
        let look = ShoppingList::look(text, &[item.to_string()], Some(section), &statuses);
        if let Some((item, section)) = look.here.first() {
            line = format!("{list}\t{item}\tthere already, under {section}");
            return Ok(text.to_string());
        }
        let gone = || format!("{item} is not to buy in {note}");
        let (_, from) = look.elsewhere.first().ok_or_else(gone)?;
        let tasks = ShoppingList::find(text, item, &statuses);
        let task = tasks.first().ok_or_else(gone)?;
        line = moved_line(&list, &task.text, from);
        match ShoppingList::moved(text, task.line, &task.text, section, &statuses) {
            MovedItem::Written(written) => Ok(written),
            MovedItem::There => Ok(text.to_string()),
            MovedItem::Gone => Err(gone()),
            MovedItem::InCode => Err(not_closed(&note)),
        }
    })?;
    Ok(line)
}

/// The items of a text shared from another app, a line each.
pub fn shared_items(text: &str) -> Vec<String> {
    SharedItems::of(text)
}

fn moved_line(list: &str, item: &str, from: &str) -> String {
    if from.is_empty() { format!("{list}\t{item}\tmoved") } else { format!("{list}\t{item}\tmoved from {from}") }
}

fn not_closed(note: &str) -> String {
    format!("A code block in {note} is not closed")
}

/// The list's [note] as [edit] makes it from what it holds as it is
/// written; made when it is not there. A refusal of [edit] writes nothing.
fn write_shopping(root: &Path, note: &str, edit: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    if VaultEdits::text_within(root, note).is_none() {
        let written = edit("")?;
        return VaultEdits::create(note, root, &written).map_err(|e| format!("{note}: {e}"));
    }
    let mut refused = None;
    let applied = VaultEdits::apply(note, root, |now| {
        edit(now).map_err(|why| {
            refused = Some(why);
            daftar_core::Failure::TextMoved
        })
    });
    match refused {
        Some(why) => Err(why),
        None => applied.map_err(|e| format!("{note}: {e}")),
    }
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
        let add = |item: &str| add_shopping(root.path(), &settings, &[item.to_string()], &Shelf { section: None, bring: false }, today());
        assert_eq!(add("Eggs").unwrap(), ["Shop\tEggs"]);
        assert_eq!(add("eggs").unwrap(), ["Shop\teggs\tthere already"]);
        assert_eq!(add(" ").unwrap_err(), "nothing to add");
        add("Bread").unwrap();
        assert_eq!(shopping(root.path(), &settings, false).unwrap(), ["Eggs", "Bread"]);
        assert!(shopping(root.path(), &ConfigFile::new(""), false).is_err());
    }

    #[test]
    fn a_pasted_list_goes_in_its_section() {
        let (root, _, settings) = vault(&[("Shop.md", "## Food\n\n- [ ] Bread\n    - brown\n\n## House\n\n- [ ] Lamp\n")]);
        let chat = "[30/12/2026, 11:58] Sara: Eggs\n- bread\n☑ Tea\nLamp\neggs\n";
        let add = |section, bring| add_shopping(root.path(), &settings, &shared_items(chat), &Shelf { section, bring }, today()).unwrap();
        let text = || fs::read_to_string(root.path().join("Shop.md")).unwrap();
        assert_eq!(
            add(Some("House"), false),
            ["Shop\tEggs", "Shop\tbread\tthere already, under Food", "Shop\tLamp\tthere already, under House"]
        );
        assert_eq!(text(), "## Food\n\n- [ ] Bread\n    - brown\n\n## House\n\n- [ ] Lamp\n- [ ] Eggs ➕ 2026-12-27\n");
        let said = add(Some("House"), true);
        assert_eq!(said[0], "Shop\tbread\tmoved from Food");
        assert_eq!(said.len(), 3);
        assert_eq!(text(), "## Food\n\n## House\n\n- [ ] Lamp\n- [ ] Eggs ➕ 2026-12-27\n- [ ] Bread\n    - brown\n");
    }

    #[test]
    fn an_item_is_moved_by_its_text() {
        let (root, _, settings) = vault(&[("Shop.md", "## Food\n\n- [ ] Soap (hand) ➕ 2026-12-20\n- [x] Tea ✅ 2026-12-01\n")]);
        let shift = |item: &str| move_shopping(root.path(), &settings, item, "House");
        assert_eq!(shift("soap").unwrap(), "Shop\tSoap (hand)\tmoved from Food");
        assert_eq!(shift("soap").unwrap(), "Shop\tsoap\tthere already, under House");
        assert_eq!(shift("Tea").unwrap_err(), "Tea is not to buy in Shop.md");
        let text = fs::read_to_string(root.path().join("Shop.md")).unwrap();
        assert_eq!(text, "## Food\n\n- [x] Tea ✅ 2026-12-01\n\n## House\n\n- [ ] Soap (hand) ➕ 2026-12-20\n");
        // With no note there is nothing to move, and none is made.
        fs::remove_file(root.path().join("Shop.md")).unwrap();
        assert!(shift("soap").is_err() && !root.path().join("Shop.md").exists());
    }

    #[test]
    fn a_refused_item_writes_nothing() {
        let open = "```text\nx\n";
        let (root, _, settings) = vault(&[("Shop.md", open)]);
        let shelf = Shelf { section: None, bring: false };
        let refused = add_shopping(root.path(), &settings, &["Eggs".into()], &shelf, today()).unwrap_err();
        assert_eq!(refused, "A code block in Shop.md is not closed");
        assert_eq!(fs::read_to_string(root.path().join("Shop.md")).unwrap(), open);
    }
}
