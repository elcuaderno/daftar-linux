//! The shopping list: one note as a list for the shop
//! (`docs/specs/shopping-list.md`). What is to buy, what was bought before,
//! the sections it is kept in, and items added with no day or moved from one
//! section to another. A text shared from a chat is read by `SharedItems`.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::task_status::{TaskStatuses, TaskType};
use crate::vault::VaultTask;
use crate::{ConfigFile, Day, FrontMatter, Heading, NoteParser, ParsedTask, TaskFields, TaskLine, note_lines};

/// How many of the things bought before are offered.
const BEFORE: usize = 20;

/// The one part in round brackets at the end of a text, which two texts are compared without.
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" *\([^()]*\)$").unwrap());
/// A link, and the emphasis around words: each with the text it is read as.
static MARKUP: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        (r"!?\[\[[^\]|]*\|([^\]]*)\]\]", "$1"),
        (r"!?\[\[([^\]#]+)(?:#[^\]]*)?\]\]", "$1"),
        (r"!?\[([^\]]*)\]\([^)]*\)", "$1"),
        (r"\*\*([^*]+)\*\*", "$1"),
        (r"\*([^*]+)\*", "$1"),
        (r"\b__([^_]+)__\b", "$1"),
        (r"\b_([^_]+)_\b", "$1"),
        (r"~~([^~]+)~~", "$1"),
        (r"==([^=]+)==", "$1"),
        (r"`([^`]+)`", "$1"),
    ]
    .into_iter()
    .map(|(pattern, text)| (Regex::new(pattern).unwrap(), text))
    .collect()
});

/// What adding items did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// The note's new text.
    Written(String),
    /// Every one is to buy already.
    There,
    /// It would be code: a code block above it is not closed.
    InCode,
    /// Nothing was typed.
    Empty,
}

/// What moving an item to another section did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovedItem {
    /// The note's new text.
    Written(String),
    /// It is in that section already.
    There,
    /// It is not in the note any more, or not open.
    Gone,
    /// It would be code: a code block above it is not closed.
    InCode,
}

/// What adding some items to a section finds: those to add, and those that
/// are to buy already.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShoppingLook {
    pub new: Vec<String>,
    /// To buy in the section already, or anywhere when none is chosen, each
    /// with its heading.
    pub here: Vec<(String, String)>,
    /// To buy under another heading, each with that one, which is empty
    /// above every heading.
    pub elsewhere: Vec<(String, String)>,
}

/// A section a person chose: how its heading is [written] when it is made,
/// and the [name] it is found by.
struct Shop {
    written: String,
    name: String,
}

/// A line would go in a code block that is not closed.
struct Closed;

pub struct ShoppingList;

impl ShoppingList {
    /// The list's note, `shopping.note`; None when there is no list.
    pub fn note(file: &ConfigFile) -> Option<String> {
        file.string("shopping.note").map(|note| note.trim().to_string()).filter(|note| crate::notification_rules::is_note_path(note))
    }

    /// [tasks] as the task lists and their counts take them: without the
    /// ones of the list's [note].
    pub fn left_out(mut tasks: Vec<VaultTask>, note: Option<&str>) -> Vec<VaultTask> {
        tasks.retain(|task| Some(task.path.as_str()) != note);
        tasks
    }

    /// The open tasks of [text], the note's, in its order.
    pub fn to_buy(text: &str, statuses: &TaskStatuses) -> Vec<ParsedTask> {
        NoteParser::parse(text).tasks.into_iter().filter(|task| !statuses.kind(task.status).is_closed()).collect()
    }

    /// What was bought and is not to buy now: the most often bought first,
    /// then the last bought, each as it was written the last time.
    pub fn bought_before(text: &str, statuses: &TaskStatuses) -> Vec<String> {
        let tasks = NoteParser::parse(text).tasks;
        let wanted: HashSet<String> = Self::to_buy(text, statuses).iter().map(|task| key(&task.text)).collect();
        let mut bought: HashMap<String, (usize, String, String)> = HashMap::new();
        for task in tasks.into_iter().filter(|task| statuses.kind(task.status) == TaskType::Done) {
            let key = key(&task.text);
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

    /// The open tasks of [text] that are [item], as two texts are compared.
    pub fn find(text: &str, item: &str, statuses: &TaskStatuses) -> Vec<ParsedTask> {
        let wanted = key_of(item);
        Self::to_buy(text, statuses).into_iter().filter(|task| !wanted.is_empty() && key(&task.text) == wanted).collect()
    }

    /// The sections of [text] an item may go in: its headings as they read,
    /// each text once, in the note's order, without a first-level heading
    /// that has no task of its own, which is the note's title.
    pub fn sections(text: &str) -> Vec<String> {
        let note = NoteParser::parse(text);
        let held: HashSet<usize> = note.tasks.iter().filter_map(|task| over(&note.headings, task.line)).map(|h| h.line).collect();
        let mut names: Vec<String> = Vec::new();
        for heading in note.headings.iter().filter(|h| h.level > 1 || held.contains(&h.line)) {
            let name = name_of(heading);
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The section chosen at first: that of the item to buy created last,
    /// the last of them in the note when days are equal, one with no created
    /// day before any other. None with nothing to buy, and when that item is
    /// above every heading.
    pub fn offered(text: &str, statuses: &TaskStatuses) -> Option<String> {
        let last = Self::to_buy(text, statuses).into_iter().max_by(|a, b| a.created.cmp(&b.created))?;
        over(&NoteParser::parse(text).headings, last.line).map(name_of).filter(|name| !name.is_empty())
    }

    /// What `added_all` would find of [items] in [text], with [section]
    /// chosen or none.
    pub fn look(text: &str, items: &[String], section: Option<&str>, statuses: &TaskStatuses) -> ShoppingLook {
        let headings = NoteParser::parse(text).headings;
        let shop = shop_of(&headings, section);
        let open = Self::to_buy(text, statuses);
        let mut look = ShoppingLook::default();
        for (key_said, item) in said(items) {
            let mut names = open.iter().filter(|task| key(&task.text) == key_said).map(|task| section_of(&headings, task));
            let Some(first) = names.next() else {
                look.new.push(item);
                continue;
            };
            match &shop {
                None => look.here.push((item, first)),
                Some(shop) if first == shop.name || names.any(|name| name == shop.name) => look.here.push((item, shop.name.clone())),
                Some(_) => look.elsewhere.push((item, first)),
            }
        }
        look
    }

    /// `added_all` for one item, with no section chosen.
    pub fn added(text: &str, item: &str, today: Day, statuses: &TaskStatuses) -> Added {
        Self::added_all(text, &[item.to_string()], None, false, today, statuses)
    }

    /// [text] with [items] to buy, each with its created day [today] and no
    /// other day, in the order given: after the last task, with its lines,
    /// of [section], made when no heading has it; with none chosen, of the
    /// first heading that has tasks. An item that is to buy already is
    /// passed over, or with [bring] moved to the section from another one.
    pub fn added_all(text: &str, items: &[String], section: Option<&str>, bring: bool, today: Day, statuses: &TaskStatuses) -> Added {
        let items = said(items);
        if items.is_empty() {
            return Added::Empty;
        }
        let shop = shop_of(&NoteParser::parse(text).headings, section);
        let wanted: HashSet<String> = Self::to_buy(text, statuses).iter().map(|task| key(&task.text)).collect();
        let mut new: Vec<String> = Vec::new();
        let mut written = text.to_string();
        for (key, item) in items {
            if !wanted.contains(&key) {
                let fields = TaskFields { text: item, created: Some(today.to_string()), ..TaskFields::default() };
                new.extend(TaskLine::written(&fields));
            } else if let Some(shop) = shop.as_ref().filter(|_| bring) {
                // What was given before it goes before it.
                let brought = with_new(&written, &mut new, Some(shop), statuses).and_then(|text| brought(&text, &key, shop, statuses));
                let Ok(brought) = brought else { return Added::InCode };
                written = brought;
            }
        }
        match with_new(&written, &mut new, shop.as_ref(), statuses) {
            Err(Closed) => Added::InCode,
            Ok(now) if now == text => Added::There,
            Ok(now) => Added::Written(now),
        }
    }

    /// [text] with the open item on [line], reading [item], at the end of
    /// [section], with its indented lines, every byte of its text and its
    /// days as they were; one that was under another item loses its own
    /// indentation, and its lines as much. The heading it leaves stays. When
    /// the line moved, the first item that reads the same goes.
    pub fn moved(text: &str, line: usize, item: &str, section: &str, statuses: &TaskStatuses) -> MovedItem {
        let named: Vec<ParsedTask> =
            Self::to_buy(text, statuses).into_iter().filter(|task| task.text == item && can_lift(text, task)).collect();
        let Some(task) = named.iter().find(|task| task.line == line).or_else(|| named.first()) else { return MovedItem::Gone };
        let headings = NoteParser::parse(text).headings;
        let Some(shop) = shop_of(&headings, Some(section)) else { return MovedItem::There };
        if section_of(&headings, task) == shop.name {
            return MovedItem::There;
        }
        lifted(text, task, &shop, statuses).map_or(MovedItem::InCode, MovedItem::Written)
    }
}

/// [text] with the lines of [new], which are taken, in [shop].
fn with_new(text: &str, new: &mut Vec<String>, shop: Option<&Shop>, statuses: &TaskStatuses) -> Result<String, Closed> {
    if new.is_empty() {
        return Ok(text.to_string());
    }
    let before = NoteParser::parse(text).tasks.len() + new.len();
    let written = inserted(text, std::mem::take(new), shop, statuses);
    // In a code block that is not closed an item would be no task.
    if NoteParser::parse(&written).tasks.len() == before { Ok(written) } else { Err(Closed) }
}

/// [text] with what is to buy as [wanted] in [shop]: as it is when it is
/// there, or stands where it cannot be taken from.
fn brought(text: &str, wanted: &str, shop: &Shop, statuses: &TaskStatuses) -> Result<String, Closed> {
    let headings = NoteParser::parse(text).headings;
    let mut named = ShoppingList::to_buy(text, statuses);
    named.retain(|task| key(&task.text) == wanted);
    if named.iter().any(|task| section_of(&headings, task) == shop.name) {
        return Ok(text.to_string());
    }
    named.iter().find(|task| can_lift(text, task)).map_or_else(|| Ok(text.to_string()), |task| lifted(text, task, shop, statuses))
}

/// Whether [task] is a line of its own: one in a quote is part of the quote.
fn can_lift(text: &str, task: &ParsedTask) -> bool {
    text.split('\n').nth(task.line).is_some_and(|line| !line.trim_start().starts_with('>'))
}

/// [text] with [task] and its lines taken out and written again in [shop].
fn lifted(text: &str, task: &ParsedTask, shop: &Shop, statuses: &TaskStatuses) -> Result<String, Closed> {
    let note = NoteParser::parse(text);
    let lines = crate::text::lines(text);
    let at = task.line;
    let indent = note_lines::indentation(lines[at]);
    let next = note.headings.iter().map(|h| h.line).find(|line| *line > at).unwrap_or(lines.len());
    let last = note_lines::end_of_indented_item(&lines, at, next, &fenced(&lines), indent);
    let block = lines[at..=last].iter().map(|line| line[indent.min(note_lines::indentation(line))..].to_string()).collect();
    let mut left: Vec<&str> = text.split('\n').collect();
    left.drain(at..=last);
    if at > 0 && at < left.len() && left[at - 1].trim().is_empty() && left[at].trim().is_empty() {
        left.remove(at);
    }
    let moved = inserted(&left.join("\n"), block, Some(shop), statuses);
    let mut lines: Vec<&str> = moved.split('\n').collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let mut written = lines.join("\n");
    // The last line's own `\r` is there when the note has them.
    written.push_str(if written.ends_with('\r') { "\n" } else { line_end(text) });
    if NoteParser::parse(&written).tasks.len() == note.tasks.len() { Ok(written) } else { Err(Closed) }
}

/// [text] with the lines [block] after the last task, with its lines, of
/// [shop]'s section: the first of its name with something to buy, else the
/// last of them. With no task in it they go after its last line, a blank
/// line on each side, and with no such heading under one made at the note's
/// end. With no [shop] the section is that of the note's first task, and
/// the note's end when it has none. Every other line stays byte for byte.
fn inserted(text: &str, block: Vec<String>, shop: Option<&Shop>, statuses: &TaskStatuses) -> String {
    let end = line_end(text);
    let note = NoteParser::parse(text);
    // Where the section starts: the line after its heading.
    let from = match shop {
        None => note.tasks.first().map(|task| over(&note.headings, task.line).map_or(0, |h| h.line + 1)),
        Some(shop) => {
            let named: Vec<&Heading> = note.headings.iter().filter(|h| name_of(h) == shop.name).collect();
            let open: HashSet<usize> = note
                .tasks
                .iter()
                .filter(|task| !statuses.kind(task.status).is_closed())
                .filter_map(|task| over(&note.headings, task.line).map(|h| h.line))
                .collect();
            named.iter().find(|h| open.contains(&h.line)).or_else(|| named.last()).map(|h| h.line + 1)
        }
    };
    let Some(from) = from else {
        let mut lines: Vec<String> = Vec::new();
        let kept = text.trim_end();
        if !kept.is_empty() {
            lines.extend([kept.to_string(), String::new()]);
        }
        if let Some(shop) = shop {
            lines.extend([format!("## {}", shop.written), String::new()]);
        }
        lines.extend(block);
        return lines.join(end) + end;
    };
    let ret = &end[..end.len() - 1];
    let shown = crate::text::lines(text);
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let next = note.headings.iter().map(|h| h.line).find(|line| *line >= from).unwrap_or(lines.len());
    let block = block.into_iter().map(|line| line + ret);
    if let Some(task) = note.tasks.iter().rfind(|task| (from..next).contains(&task.line)) {
        let at = note_lines::end_of_item(&shown, task.line, next, &fenced(&shown)) + 1;
        let is_end = at == lines.len();
        if is_end {
            lines[at - 1].push_str(ret);
            lines.push(String::new());
        }
        lines.splice(at..at, block);
    } else {
        // The heading itself, when nothing is under it.
        let last = (from..next).rfind(|&at| !shown[at].trim().is_empty()).unwrap_or(from - 1);
        if last + 1 == lines.len() {
            lines[last].push_str(ret);
        }
        let close = if next == lines.len() { "" } else { ret };
        let gap: Vec<String> = std::iter::once(ret.to_string()).chain(block).chain([close.to_string()]).collect();
        lines.splice(last + 1..next, gap);
    }
    lines.join("\n")
}

fn fenced(lines: &[&str]) -> HashSet<usize> {
    note_lines::fenced(lines, FrontMatter::parse(lines).line_count)
}

fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// [section] as one of [headings], or as the heading to make: one line,
/// without the `#`s a person typed in front. None when it says nothing.
fn shop_of(headings: &[Heading], section: Option<&str>) -> Option<Shop> {
    let written = spaced(section?);
    let name = name_when_written(&written);
    if !name.is_empty() && headings.iter().any(|h| name_of(h) == name) {
        return Some(Shop { written, name });
    }
    let bare = written.trim_start_matches('#').trim().to_string();
    let name = name_when_written(&bare);
    (!name.is_empty()).then_some(Shop { written: bare, name })
}

/// A heading's text as a person reads it.
fn name_of(heading: &Heading) -> String {
    spaced(&plain(&heading.text))
}

/// The name a heading made of [written] is read back with.
fn name_when_written(written: &str) -> String {
    NoteParser::parse(&format!("## {written}")).headings.first().map_or_default(name_of)
}

/// The heading that what is on [line] is under.
fn over(headings: &[Heading], line: usize) -> Option<&Heading> {
    headings.iter().rfind(|h| h.line < line)
}

/// The name of the section [task] is in; empty above every heading.
fn section_of(headings: &[Heading], task: &ParsedTask) -> String {
    over(headings, task.line).map_or_default(name_of)
}

/// [items] by the key each is compared by, each once, as they are written:
/// blank ones left out.
fn said(items: &[String]) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    items.iter().map(|item| (key_of(item), spaced(item))).filter(|(key, _)| !key.is_empty() && seen.insert(key.clone())).collect()
}

fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// [text] with each link as its label, else its target, and no emphasis marks.
fn plain(text: &str) -> String {
    MARKUP.iter().fold(text.to_string(), |text, (pattern, with)| pattern.replace_all(&text, *with).into_owned())
}

/// [key] of an item that is not in the note yet, read as the note would read it.
fn key_of(item: &str) -> String {
    TaskLine::parse(&format!("- [ ] {}", spaced(item)), 0, "").map_or_default(|task| key(&task.text))
}

/// An item's text as two are compared: as it reads, without case, with the
/// Arabic `ي` and `ك` as the Persian letters, a zero-width non-joiner as a
/// space, runs of white space as one, and without the part in round
/// brackets it ends with, unless it is nothing else.
fn key(text: &str) -> String {
    let text = plain(text).replace('\u{200c}', " ").to_lowercase().replace('ي', "ی").replace('ك', "ک");
    let whole = spaced(&text);
    let bare = BRACKETS.replace(&whole, "").into_owned();
    if bare.is_empty() { whole } else { bare }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "## Food\n\n- [ ] Bread ➕ 2026-12-20\n- [x] Milk ✅ 2026-12-01\n- [x] milk ✅ 2026-12-10\n- [x] Rice ✅ 2026-12-12\n\n## House\n\n- [ ] Lamp\n";

    fn statuses() -> TaskStatuses {
        TaskStatuses::from_json("{}")
    }

    fn add(note: &str, item: &str) -> Added {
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
        assert_eq!(add(NOTE, "Eggs"), Added::Written(NOTE.replace("2026-12-12\n", "2026-12-12\n- [ ] Eggs ➕ 2026-12-27\n")));
    }

    #[test]
    fn an_item_is_added_once() {
        assert_eq!(add(NOTE, " bread "), Added::There);
        assert_eq!(add("- [ ] کره\n", "كره"), Added::There);
        assert_eq!(add(NOTE, "  "), Added::Empty);
    }

    #[test]
    fn a_new_note() {
        assert_eq!(add("", "Eggs"), Added::Written("- [ ] Eggs ➕ 2026-12-27\n".into()));
        assert_eq!(add("# Shop\n", "Eggs"), Added::Written("# Shop\n\n- [ ] Eggs ➕ 2026-12-27\n".into()));
    }

    #[test]
    fn an_item_keeps_its_lines() {
        let note = "## A\n\n- [ ] Bread\n    - brown\n\n## A\n\n- [ ] Lamp\n";
        assert_eq!(add(note, "Eggs"), Added::Written(note.replace("brown\n", "brown\n- [ ] Eggs ➕ 2026-12-27\n")));
    }

    #[test]
    fn an_open_code_block_is_refused() {
        assert_eq!(add("```text\nx\n", "Eggs"), Added::InCode);
    }

    fn put(note: &str, items: &[&str], section: Option<&str>, bring: bool) -> Added {
        let items: Vec<String> = items.iter().map(ToString::to_string).collect();
        ShoppingList::added_all(note, &items, section, bring, Day::parse("2026-12-27").unwrap(), &statuses())
    }

    fn written(text: impl Into<String>) -> Added {
        Added::Written(text.into())
    }

    /// [item] of [note] moved to [section], from the first line that has it.
    fn shift(note: &str, item: &str, section: &str) -> MovedItem {
        let line = note.lines().position(|line| line.contains(item)).unwrap_or(0);
        ShoppingList::moved(note, line, item, section, &statuses())
    }

    #[test]
    fn only_the_brackets_differ() {
        for item in ["soap", "Soap (hand)", "SOAP  (jabón)", "**Soap**", "Soap ⏳ 2026-12-30"] {
            assert_eq!(add("- [ ] Soap (jabón)\n", item), Added::There, "{item}");
        }
        for item in ["Soap dish", "(jabón)"] {
            assert!(matches!(add("- [ ] Soap (jabón)\n", item), Added::Written(_)), "{item}");
        }
        assert_eq!(add("- [ ] نیم کره\n", "نیم\u{200c}کره"), Added::There);
        assert_eq!(add("- [ ] [[Things/Soap|Hand *soap*]]\n", "hand soap"), Added::There);
        let bought = "- [x] Soap (hand) ✅ 2026-12-01\n- [x] Tea ✅ 2026-12-05\n- [x] soap ✅ 2026-12-02\n";
        assert_eq!(ShoppingList::bought_before(bought, &statuses()), ["soap", "Tea"]);
    }

    #[test]
    fn an_item_goes_in_its_section() {
        assert_eq!(put(NOTE, &["Eggs"], Some("House"), false), written(format!("{NOTE}- [ ] Eggs ➕ 2026-12-27\n")));
        let food = NOTE.replace("2026-12-12\n", "2026-12-12\n- [ ] Eggs ➕ 2026-12-27\n");
        assert_eq!(put(NOTE, &["Eggs"], Some("Food"), false), written(food));
        // The last line of a note with no line break at its end.
        assert_eq!(put(NOTE.trim_end(), &["Eggs"], Some("House"), false), written(format!("{NOTE}- [ ] Eggs ➕ 2026-12-27\n")));
    }

    #[test]
    fn an_empty_section_gets_a_blank_line() {
        let filled = "## Food\n\n- [ ] Eggs ➕ 2026-12-27\n\n## House\n\n- [ ] Lamp\n";
        assert_eq!(put("## Food\n\n## House\n\n- [ ] Lamp\n", &["Eggs"], Some("Food"), false), written(filled));
        assert_eq!(put("## Food\n## House\n\n- [ ] Lamp\n", &["Eggs"], Some("Food"), false), written(filled));
        let friday = "## Food\nBy Friday.\n\n- [ ] Eggs ➕ 2026-12-27\n";
        assert_eq!(put("## Food\nBy Friday.", &["Eggs"], Some("Food"), false), written(friday));
        assert_eq!(put("## Food", &["Eggs"], Some("Food"), false), written("## Food\n\n- [ ] Eggs ➕ 2026-12-27\n"));
    }

    #[test]
    fn a_section_that_is_not_there_is_made() {
        let made = format!("{NOTE}\n## Corner shop\n\n- [ ] Soap ➕ 2026-12-27\n");
        assert_eq!(put(NOTE, &["Soap"], Some("Corner shop"), false), written(made.clone()));
        assert_eq!(put(NOTE, &["Soap"], Some(" ## Corner\n  shop "), false), written(made));
        assert_eq!(put("", &["Soap"], Some("Corner shop"), false), written("## Corner shop\n\n- [ ] Soap ➕ 2026-12-27\n"));
        // Nothing but marks is no section.
        assert_eq!(put(NOTE, &["Eggs"], Some(" # "), false), add(NOTE, "Eggs"));
    }

    #[test]
    fn a_section_is_found_again() {
        let note = "# Shop\n\n## [[Places/Corner|Corner]] *shop*\n\n## #1 Market\n\n## Two  words\n";
        let sections = ShoppingList::sections(note);
        assert_eq!(sections, ["Corner shop", "#1 Market", "Two words"]);
        for section in sections {
            let Added::Written(now) = put(note, &["Soap"], Some(&section), false) else { panic!("{section}") };
            let headings = |text: &str| text.lines().filter(|l| l.starts_with('#')).map(String::from).collect::<Vec<_>>();
            assert_eq!(headings(&now), headings(note));
        }
        for section in ["*Big* shop", "Shop C#", "a_b"] {
            let Added::Written(once) = put("", &["Soap"], Some(section), false) else { panic!("{section}") };
            assert_eq!(put(&once, &["Eggs"], Some(section), false), written(format!("{once}- [ ] Eggs ➕ 2026-12-27\n")));
        }
    }

    #[test]
    fn two_sections_of_one_name() {
        let two = "## A\n\n- [ ] Rice\n\n## A\n\n- [x] Lamp ✅ 2026-12-01\n";
        assert_eq!(put(two, &["Eggs"], Some("A"), false), written(two.replace("Rice\n", "Rice\n- [ ] Eggs ➕ 2026-12-27\n")));
        let done = two.replace("[ ] Rice", "[x] Rice");
        assert_eq!(put(&done, &["Eggs"], Some("A"), false), written(format!("{done}- [ ] Eggs ➕ 2026-12-27\n")));
    }

    #[test]
    fn the_sections_offered() {
        assert_eq!(ShoppingList::sections("# Shop\n\n## A\n\n## B\n\n## A\n"), ["A", "B"]);
        assert_eq!(ShoppingList::sections("# Shop\n\n- [x] Tea\n\n## A\n"), ["Shop", "A"]);
    }

    #[test]
    fn the_section_offered_is_the_last_added_to() {
        let offered = |note: &str| ShoppingList::offered(note, &statuses());
        assert_eq!(offered(NOTE).as_deref(), Some("Food"));
        assert_eq!(offered(&NOTE.replace("Lamp", "Lamp ➕ 2026-12-20")).as_deref(), Some("House"));
        assert_eq!(offered(&NOTE.replace("[ ]", "[x]")), None);
        assert_eq!(offered(&format!("- [ ] Tea ➕ 2026-12-21\n\n{NOTE}")), None);
    }

    #[test]
    fn several_are_one_write() {
        let both = format!("{NOTE}- [ ] Eggs ➕ 2026-12-27\n- [ ] Soap ➕ 2026-12-27\n");
        assert_eq!(put(NOTE, &["Eggs", "bread", "eggs (large)", "Soap"], Some("House"), false), written(both));
        assert_eq!(put(NOTE, &["Bread"], Some("House"), false), Added::There);
        assert_eq!(put(NOTE, &[" ", ""], Some("Corner shop"), false), Added::Empty);
    }

    #[test]
    fn an_item_moves_with_its_lines() {
        let bread = "- [ ] Bread ➕ 2026-12-20 ⏳ 2026-12-30\n    - brown\n";
        let before = format!("## A\n\n{bread}- [ ] Eggs\n\n## B\n\n- [ ] Lamp\n");
        let after = format!("## A\n\n- [ ] Eggs\n\n## B\n\n- [ ] Lamp\n{bread}");
        assert_eq!(shift(&before, "Bread", "B"), MovedItem::Written(after.clone()));
        assert_eq!(shift(&before, "Bread", "A"), MovedItem::There);
        // The same move again, its line still the one it had.
        assert_eq!(ShoppingList::moved(&after, 2, "Bread", "B", &statuses()), MovedItem::There);
        // Two that read the same: the one on the line is the one that goes.
        let two = "## A\n\n- [ ] Eggs\n- [ ] Eggs ➕ 2026-12-20\n\n## B\n";
        assert_eq!(
            ShoppingList::moved(two, 3, "Eggs", "B", &statuses()),
            MovedItem::Written("## A\n\n- [ ] Eggs\n\n## B\n\n- [ ] Eggs ➕ 2026-12-20\n".into())
        );
    }

    #[test]
    fn an_item_under_another_loses_its_indentation() {
        let nested = "## A\n\n- [ ] Cake\n    - [ ] Eggs\n        - large\n    - [ ] Milk\n\n## B\n\n- [ ] Lamp\n";
        let moved = "## A\n\n- [ ] Cake\n    - [ ] Milk\n\n## B\n\n- [ ] Lamp\n- [ ] Eggs\n    - large\n";
        assert_eq!(shift(nested, "Eggs", "B"), MovedItem::Written(moved.into()));
    }

    #[test]
    fn the_heading_it_leaves_stays() {
        let two = "## A\n\n- [ ] Eggs\n\n## B\n\n- [ ] Lamp\n";
        assert_eq!(shift(two, "Eggs", "B"), MovedItem::Written("## A\n\n## B\n\n- [ ] Lamp\n- [ ] Eggs\n".into()));
        assert_eq!(shift(two, "Lamp", "A"), MovedItem::Written("## A\n\n- [ ] Eggs\n- [ ] Lamp\n\n## B\n".into()));
        assert_eq!(shift(two.trim_end(), "Lamp", "A"), MovedItem::Written("## A\n\n- [ ] Eggs\n- [ ] Lamp\n\n## B\n".into()));
        assert_eq!(shift(two, "Lamp", "C"), MovedItem::Written("## A\n\n- [ ] Eggs\n\n## B\n\n## C\n\n- [ ] Lamp\n".into()));
    }

    #[test]
    fn an_item_that_is_gone_is_not_moved() {
        assert_eq!(shift(NOTE, "Tea", "House"), MovedItem::Gone);
        assert_eq!(shift(NOTE, "Rice", "House"), MovedItem::Gone);
        assert_eq!(shift("", "Tea", "House"), MovedItem::Gone);
        // A line of a quote cannot be taken out of it.
        assert_eq!(shift(&format!("> - [ ] Tea\n\n{NOTE}"), "Tea", "House"), MovedItem::Gone);
    }

    #[test]
    fn an_item_under_another_heading_is_moved_by_add() {
        let left = NOTE.replace("- [ ] Bread ➕ 2026-12-20\n", "");
        let (bread, eggs) = ("- [ ] Bread ➕ 2026-12-20\n", "- [ ] Eggs ➕ 2026-12-27\n");
        assert_eq!(put(NOTE, &["Bread", "Eggs"], Some("House"), true), written(format!("{left}{bread}{eggs}")));
        assert_eq!(put(NOTE, &["Eggs", "Bread"], Some("House"), true), written(format!("{left}{eggs}{bread}")));
        assert_eq!(put(NOTE, &["Bread", "Eggs"], Some("House"), false), written(format!("{NOTE}{eggs}")));
        // One that is to buy in the section too is there already.
        assert_eq!(put(&format!("{NOTE}- [ ] bread\n"), &["Bread"], Some("House"), true), Added::There);
    }

    #[test]
    fn what_an_add_finds_is_said() {
        let items: Vec<String> = ["Eggs", "bread", "Lamp", "eggs (large)", " "].map(String::from).to_vec();
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let look = |section| ShoppingList::look(NOTE, &items, section, &statuses());
        let house = ShoppingLook { new: vec!["Eggs".into()], here: vec![pair("Lamp", "House")], elsewhere: vec![pair("bread", "Food")] };
        assert_eq!(look(Some("House")), house);
        assert_eq!(look(None).here, [pair("bread", "Food"), pair("Lamp", "House")]);
        assert_eq!(look(Some("Corner shop")).elsewhere, [pair("bread", "Food"), pair("Lamp", "House")]);
    }

    #[test]
    fn the_line_endings_are_kept() {
        let windows = NOTE.replace('\n', "\r\n");
        assert_eq!(put(&windows, &["Eggs"], Some("House"), false), written(format!("{windows}- [ ] Eggs ➕ 2026-12-27\r\n")));
        assert_eq!(
            put(&windows, &["Soap"], Some("Corner shop"), false),
            written(format!("{windows}\r\n## Corner shop\r\n\r\n- [ ] Soap ➕ 2026-12-27\r\n"))
        );
        assert_eq!(
            shift(&windows, "Bread", "House"),
            MovedItem::Written(windows.replace("- [ ] Bread ➕ 2026-12-20\r\n", "") + "- [ ] Bread ➕ 2026-12-20\r\n")
        );
        assert_eq!(
            put("## A\r\n\r\n## B\r\n", &["Eggs"], Some("A"), false),
            written("## A\r\n\r\n- [ ] Eggs ➕ 2026-12-27\r\n\r\n## B\r\n")
        );
    }

    #[test]
    fn a_section_in_an_open_code_block_is_refused() {
        let open = format!("{NOTE}\n```text\nx\n");
        assert_eq!(put(&open, &["Eggs"], Some("Corner shop"), false), Added::InCode);
        assert_eq!(shift(&open, "Bread", "Corner shop"), MovedItem::InCode);
        // A section above it is none of its business.
        let above = open.replace("Lamp\n", "Lamp\n- [ ] Eggs ➕ 2026-12-27\n");
        assert_eq!(put(&open, &["Eggs"], Some("House"), false), written(above));
    }
}
