//! The shopping list: one note as a list for the shop
//! (`docs/specs/shopping-list.md`). What is to buy, what was bought before,
//! and an item added with no day.

use std::collections::HashMap;

use crate::task_status::{TaskStatuses, TaskType};
use crate::{ConfigFile, Day, NoteParser, ParsedTask, TaskFields, TaskLine};

/// How many of the things bought before are offered.
const BEFORE: usize = 20;

pub struct ShoppingList;

impl ShoppingList {
    /// The list's note, `shopping.note`; None when there is no list.
    pub fn note(file: &ConfigFile) -> Option<String> {
        file.string("shopping.note").map(|note| note.trim().to_string()).filter(|note| crate::notification_rules::is_note_path(note))
    }

    /// The open tasks of [text], the note's, in its order.
    pub fn to_buy(text: &str, statuses: &TaskStatuses) -> Vec<ParsedTask> {
        NoteParser::parse(text).tasks.into_iter().filter(|task| !statuses.kind(task.status).is_closed()).collect()
    }

    /// What was bought and is not to buy now: the most often bought first,
    /// then the last bought, each as it was written the last time.
    pub fn bought_before(text: &str, statuses: &TaskStatuses) -> Vec<String> {
        let tasks = NoteParser::parse(text).tasks;
        let wanted: Vec<String> = Self::to_buy(text, statuses).iter().map(|task| folded(&task.text)).collect();
        let mut bought: HashMap<String, (usize, String, String)> = HashMap::new();
        for task in tasks.into_iter().filter(|task| statuses.kind(task.status) == TaskType::Done) {
            let key = folded(&task.text);
            if key.is_empty() || wanted.contains(&key) {
                continue;
            }
            let done = task.done.unwrap_or_default();
            let entry = bought.entry(key).or_default();
            entry.0 += 1;
            if entry.0 == 1 || done >= entry.1 {
                (entry.1, entry.2) = (done, task.text);
            }
        }
        let mut bought: Vec<_> = bought.into_values().collect();
        bought.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));
        bought.into_iter().take(BEFORE).map(|(_, _, text)| text).collect()
    }

    /// [text] with [item] to buy, after the last task of the first heading
    /// that has tasks; `None` when it is to buy already, or is blank.
    pub fn added(text: &str, item: &str, today: Day, statuses: &TaskStatuses) -> Option<String> {
        let item = item.split_whitespace().collect::<Vec<_>>().join(" ");
        let key = folded(&item);
        if key.is_empty() || Self::to_buy(text, statuses).iter().any(|task| folded(&task.text) == key) {
            return None;
        }
        let line = TaskLine::written(&TaskFields { text: item, created: Some(today.to_string()), ..TaskFields::default() })?;
        let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let tasks = NoteParser::parse(text).tasks;
        let last = tasks.first().and_then(|first| tasks.iter().rev().find(|task| task.section == first.section)).map(|task| task.line);
        let Some(last) = last else {
            let kept = text.trim_end();
            return Some(if kept.is_empty() { format!("{line}{end}") } else { format!("{kept}{end}{end}{line}{end}") });
        };
        let mut out = String::new();
        for (at, raw) in text.split_inclusive('\n').enumerate() {
            out.push_str(raw);
            if at == last {
                if !raw.ends_with('\n') {
                    out.push_str(end);
                }
                out.push_str(&line);
                out.push_str(end);
            }
        }
        Some(out)
    }
}

/// An item's text as two are compared: without case, and with the Arabic
/// `ي` and `ك` as the Persian letters.
fn folded(text: &str) -> String {
    text.trim().to_lowercase().replace('ي', "ی").replace('ك', "ک")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "## Food\n\n- [ ] Bread ➕ 2026-12-20\n- [x] Milk ✅ 2026-12-01\n- [x] milk ✅ 2026-12-10\n- [x] Rice ✅ 2026-12-12\n\n## House\n\n- [ ] Lamp\n";

    fn statuses() -> TaskStatuses {
        TaskStatuses::from_json("{}")
    }

    fn add(note: &str, item: &str) -> Option<String> {
        ShoppingList::added(note, item, Day::parse("2026-12-27").unwrap(), &statuses())
    }

    #[test]
    fn what_is_to_buy() {
        let said: Vec<(String, String)> =
            ShoppingList::to_buy(NOTE, &statuses()).into_iter().map(|task| (task.section, task.text)).collect();
        assert_eq!(said, [("Food".into(), "Bread".into()), ("House".into(), "Lamp".into())]);
    }

    #[test]
    fn bought_before() {
        assert_eq!(ShoppingList::bought_before(NOTE, &statuses()), ["milk", "Rice"]);
        assert_eq!(ShoppingList::bought_before(&format!("{NOTE}- [ ] Milk\n"), &statuses()), ["Rice"]);
    }

    #[test]
    fn an_item_has_no_day() {
        let said = add(NOTE, "Eggs").unwrap();
        assert_eq!(said, NOTE.replace("2026-12-12\n", "2026-12-12\n- [ ] Eggs ➕ 2026-12-27\n"));
    }

    #[test]
    fn an_item_is_added_once() {
        assert_eq!(add(NOTE, " bread "), None);
        assert_eq!(add("- [ ] کره\n", "كره"), None);
        assert_eq!(add(NOTE, "  "), None);
    }

    #[test]
    fn a_new_note() {
        assert_eq!(add("", "Eggs").as_deref(), Some("- [ ] Eggs ➕ 2026-12-27\n"));
        assert_eq!(add("# Shop\n", "Eggs").as_deref(), Some("# Shop\n\n- [ ] Eggs ➕ 2026-12-27\n"));
    }
}
