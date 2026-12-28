//! One task as it is written in the file, and the edits the app makes to it.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::day::Day;
use crate::jalali::Jalali;
use crate::task_status::{TaskStatuses, TaskType};
use crate::text::{is_blank, trim, trim_end};

/// A task as the index keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParsedTask {
    /// Zero-based line in the file.
    pub line: usize,
    pub status: char,
    /// The sentence, without the Tasks plugin's trailing emoji.
    pub text: String,
    /// The nearest heading above it, which in this vault is the project.
    pub section: String,
    pub created: Option<String>,
    pub scheduled: Option<String>,
    pub due: Option<String>,
    pub start: Option<String>,
    pub done: Option<String>,
    pub cancelled: Option<String>,
    pub recurring: Option<String>,
    pub priority: Option<String>,
    /// Why it is cancelled, or waiting: its `[reason:: …]` field.
    pub reason: Option<String>,
    /// Who owes the next step: its `[waiting:: …]` field.
    pub waiting: Option<String>,
    /// The epic it is put in: its `[epic:: …]` field, as written.
    pub epic: Option<String>,
    /// Its `🆔`, when that is an ID.
    pub id: Option<String>,
    /// The IDs of its `⛔`: the tasks it waits to start on.
    pub depends_on: Vec<String>,
    /// Indented under another item.
    pub nested: bool,
    /// The line of the task it is a sub-task of: the nearest task above it,
    /// under the same heading, that it is indented under with nothing less
    /// indented between them (a plain list item ends the tree). The note's
    /// parser sets it; `None` for a task read alone.
    pub parent: Option<usize>,
}

impl ParsedTask {
    /// Still to do: open or in progress.
    pub fn is_open(&self) -> bool {
        !TaskLine::is_closed(self.status)
    }

    /// The day the task belongs to: due, else scheduled.
    pub fn day(&self) -> Option<&str> {
        self.due.as_deref().or(self.scheduled.as_deref())
    }

    /// It repeats by the Jalali calendar, so its planned days are shown as
    /// Jalali days (`docs/specs/jalali-dates-on-tasks.md`).
    pub fn repeats_by_jalali(&self) -> bool {
        self.recurring.as_deref().and_then(Recurrence::parse).is_some_and(|rule| matches!(rule.unit, Unit::JalaliMonth | Unit::JalaliYear))
    }
}

/// One of the Tasks plugin's signifiers and the value after it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Meta {
    pub emoji: String,
    pub value: String,
}

impl Meta {
    pub fn new(emoji: &str, value: &str) -> Meta {
        Meta { emoji: emoji.to_string(), value: value.to_string() }
    }
}

/// The Tasks plugin's trailing emoji, pulled off a task line.
pub struct TaskMetadata;

static SYMBOLS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("✅", "done"),
        ("➕", "created"),
        ("⏳", "scheduled"),
        ("❌", "cancelled"),
        ("📅", "due"),
        ("🔁", "recurring"),
        ("⛔", "blocked"),
        ("🛫", "start"),
        ("🆔", "id"),
        ("🔺", "priority"),
        ("⏫", "priority"),
        ("🔼", "priority"),
        ("🔽", "priority"),
        ("⏬", "priority"),
        ("🏁", "onCompletion"),
    ])
});
static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9A-Za-z_/,:. -]{0,32}$").unwrap());
/// The longest `⛔` list: it may name many tasks.
const LONGEST_LIST: usize = 512;
static DATE_VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());
static TRAILING_TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*?)((?:\s*#[\p{L}\p{N}_/-]+)+)$").unwrap());
const DATED: [&str; 6] = ["done", "created", "scheduled", "cancelled", "due", "start"];

impl TaskMetadata {
    /// The kind of field a signifier starts: `due`, `priority`, …
    pub fn kind(emoji: &str) -> Option<&'static str> {
        SYMBOLS.get(emoji).copied()
    }

    /// Whether [value] can follow [symbol]: nothing after a priority, only
    /// a date after a date, a rule or an id after the rest.
    fn takes(symbol: &str, value: &str) -> bool {
        if value.is_empty() {
            return true;
        }
        let kind = SYMBOLS.get(symbol).copied().unwrap_or("");
        if kind == "priority" {
            return false;
        }
        if DATED.contains(&kind) {
            DATE_VALUE.is_match(value)
        } else if kind == "blocked" {
            // Only IDs with commas between them (work-items.md, 3.3): a sentence after a `⛔` is the task's text.
            value.len() <= LONGEST_LIST && value.split(',').map(trim).all(|id| id.is_empty() || TaskIds::is_id(id))
        } else {
            VALUE.is_match(value)
        }
    }

    /// The sentence and its metadata, in the order written. From the right:
    /// the metadata is always a suffix, and an emoji with prose after it is
    /// part of the sentence, as is a second field of a kind already found.
    pub fn split(line: &str) -> (String, Vec<Meta>) {
        let (text, found) = Self::fields(line);
        (text, found.into_iter().map(|(meta, _)| meta).collect())
    }

    /// `split`, and where each field starts in [line], in bytes: for an edit
    /// that takes one field out and leaves the rest as it is written.
    fn fields(line: &str) -> (String, Vec<(Meta, usize)>) {
        let mut remaining = line.to_string();
        let mut found: Vec<(Meta, usize)> = Vec::new();
        // Tags after the signifiers (`📅 2026-10-20 ⏫ #kit`) stay part of
        // the text, as the Tasks plugin keeps them.
        let mut tags: Vec<String> = Vec::new();
        let mut kinds: HashSet<&str> = HashSet::new();
        // Only the symbols in the line are looked for, not all of them at each step.
        let present: Vec<&str> = SYMBOLS.keys().copied().filter(|symbol| line.contains(symbol)).collect();
        loop {
            let last = present.iter().filter_map(|symbol| remaining.rfind(symbol).map(|at| (*symbol, at))).max_by_key(|(_, at)| *at);
            let Some((symbol, at)) = last else { break };
            let kind = SYMBOLS[symbol];
            if kinds.contains(kind) {
                break;
            }
            let mut value = trim(Self::past_selector(&remaining[at + symbol.len()..])).to_string();
            if !Self::takes(symbol, &value) {
                let Some(caps) = TRAILING_TAGS.captures(&value) else { break };
                if !Self::takes(symbol, &caps[1]) {
                    break;
                }
                tags.insert(0, trim(&caps[2]).to_string());
                value = caps[1].to_string();
            }
            found.push((Meta { emoji: symbol.to_string(), value }, at));
            kinds.insert(kind);
            remaining.truncate(at);
            remaining.truncate(trim_end(&remaining).len());
        }
        if !tags.is_empty() {
            // No space before the tags of a task that is only its tags: its text reads back the same.
            if !remaining.is_empty() {
                remaining.push(' ');
            }
            remaining.push_str(&tags.join(" "));
        }
        found.reverse();
        (remaining, found)
    }

    /// What follows a signifier, past the variation selector some keyboards
    /// write after an emoji: it asks for the coloured form and says nothing,
    /// as the Tasks plugin reads it.
    fn past_selector(after: &str) -> &str {
        after.strip_prefix('\u{FE0F}').unwrap_or(after)
    }

    /// [line] with the day of its field [emoji] set to [day], and nothing
    /// else changed; `None` when it has no such field with a day.
    fn with_day(emoji: &str, day: &str, line: &str) -> Option<String> {
        let (meta, start) = Self::fields(line).1.into_iter().find(|(meta, _)| meta.emoji == emoji && !meta.value.is_empty())?;
        let from = start + emoji.len();
        let at = from + line[from..].find(meta.value.as_str())?;
        Some(format!("{}{day}{}", &line[..at], &line[at + meta.value.len()..]))
    }

    /// [line] without the fields of [emoji] that hold a value, and without
    /// the spaces before each: only the fields, the trailing ones `split`
    /// reads. The same emoji and date in the sentence is the sentence's.
    fn removing(emoji: &[&str], line: &str) -> String {
        let mut out = line.to_string();
        for (meta, start) in Self::fields(line).1.into_iter().rev() {
            if meta.value.is_empty() || !emoji.contains(&meta.emoji.as_str()) {
                continue;
            }
            let after = Self::past_selector(&line[start + meta.emoji.len()..]).trim_start_matches(is_blank);
            let Some(rest) = after.strip_prefix(meta.value.as_str()) else { continue };
            out.replace_range(line[..start].trim_end_matches(is_blank).len()..line.len() - rest.len(), "");
        }
        out
    }
}

/// `- [ ] `, `* [x] `, `1. [/] `, and the same inside a quote or callout. A
/// space or the line's end follows the box, as in Obsidian:
/// `- [x](https://example.com)` is a link in a list, not a task.
static PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s*(?:>\s?)*\s*(?:[-*+]|\d+[.)])\s+)\[([^\]\n])\](?:\s+|$)(.*)$").unwrap());
static FIELDS_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s*(?:>\s?)*\s*(?:[-*+]|\d+[.)])\s+)\[([^\]\n])\](?:\s+|$)(.*?)(\s+\^[A-Za-z0-9-]+)?\s*$").unwrap());
static BLOCK_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+(\^[A-Za-z0-9-]+)\s*$").unwrap());

const DONE: &str = "✅";
const CANCELLED: &str = "❌";
const RECUR: &str = "🔁";
const ID: &str = "🆔";
const BLOCKED: &str = "⛔";
const MOVED: [&str; 3] = ["📅", "⏳", "🛫"];

/// A task's text as a list shows it: each wikilink by its label, else its
/// target (`[[People/Sara|Sara]]` is `Sara`).
pub fn plain_text(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(end) = rest[start + 2..].find("]]") else { break };
        out.push_str(&rest[..start]);
        let inner = &rest[start + 2..start + 2 + end];
        out.push_str(inner.split_once('|').map_or(inner, |(_, label)| label));
        rest = &rest[start + 2 + end + 2..];
    }
    out.push_str(rest);
    out
}

/// The rules are Daftar's on Android (`TaskLine.kt`) and macOS
/// (`TaskLine.swift`): the done date goes on the end, a repeating task
/// leaves its next occurrence above the one just done, and every edit is a
/// function of the line as it is now.
pub struct TaskLine;

impl TaskLine {
    /// Done or cancelled, as the vault's Tasks plugin settings type the
    /// status. In progress and a status the settings do not know are open.
    pub fn is_closed(status: char) -> bool {
        TaskStatuses::current().kind(status).is_closed()
    }

    pub fn is_task(raw: &str) -> bool {
        PATTERN.is_match(raw)
    }

    /// Where the text of the task on [raw] starts, after its box and the
    /// spaces behind it, in bytes; none when the line is no task.
    pub fn text_start(raw: &str) -> Option<usize> {
        PATTERN.captures(raw)?.get(3).map(|text| text.start())
    }

    /// How far [line] is indented, in columns (a tab is 4), inside its
    /// quote or callout: the columns after its last leading `>`.
    pub fn depth(line: &str) -> usize {
        let mut depth = 0;
        for c in line.chars() {
            match c {
                ' ' => depth += 1,
                '\t' => depth += 4,
                '>' => depth = 0,
                _ => break,
            }
        }
        depth
    }

    pub fn parse(raw: &str, line: usize, section: &str) -> Option<ParsedTask> {
        if !raw.contains('[') {
            return None;
        }
        let caps = PATTERN.captures(raw)?;
        let status = caps[2].chars().next()?;
        let body = if caps[3].contains('^') { BLOCK_ID.replace(&caps[3], "") } else { Cow::Borrowed(&caps[3]) };
        let (text, meta) = TaskMetadata::split(&body);
        let (text, fields) = InlineFields::take(&text);
        let date = |emoji: &str| meta.iter().find(|m| m.emoji == emoji).map(|m| m.value.clone()).filter(|v| !v.is_empty());
        let prefix = &caps[1];
        let indent: String = prefix.chars().take_while(|c| matches!(c, ' ' | '\t' | '>')).collect();
        Some(ParsedTask {
            line,
            status,
            text,
            section: section.to_string(),
            created: date("➕"),
            scheduled: date("⏳"),
            due: date("📅"),
            start: date("🛫"),
            done: date(DONE),
            cancelled: date(CANCELLED),
            recurring: date(RECUR),
            priority: meta.iter().find(|m| TaskMetadata::kind(&m.emoji) == Some("priority")).map(|m| m.emoji.clone()),
            reason: fields.reason,
            waiting: fields.waiting,
            epic: fields.epic,
            id: meta.iter().find(|m| m.emoji == ID).map(|m| m.value.clone()).filter(|v| TaskIds::is_id(v)),
            depends_on: meta.iter().find(|m| m.emoji == BLOCKED).map_or_default(|m| TaskIds::list(&m.value)),
            nested: indent.contains([' ', '\t']),
            parent: None,
        })
    }

    /// The line after a click on its checkbox: an open task is completed, and
    /// a closed one is opened again without its done or cancelled date. More
    /// than one line when a repeating task leaves its next occurrence.
    pub fn toggled(raw: &str, today: &str) -> Option<Vec<String>> {
        let caps = PATTERN.captures(raw)?;
        let status = caps[2].chars().next()?;
        let prefix = &caps[1];
        // The block id `^abc` stays the line's last word, on the line it named.
        let mut body = caps[3].to_string();
        let mut id = String::new();
        if let Some(found) = BLOCK_ID.captures(&body) {
            id = format!(" {}", &found[1]);
            let start = found.get(0).unwrap().start();
            body.truncate(start);
        }
        // The reason and who it waits for were the old status's: they go with it.
        let body = InlineFields::without(&body, &["reason", "waiting"]);
        if Self::is_closed(status) {
            // Only the done and cancelled fields go: "✅ 2026-01-01" in the sentence is the sentence's.
            let text = TaskMetadata::removing(&[DONE, CANCELLED], &body);
            return Some(vec![format!("{prefix}[ ] {text}{id}")]);
        }
        if let Some(mut lines) = Self::complete_recurring(prefix, &body, today) {
            lines.last_mut().unwrap().push_str(&id);
            return Some(lines);
        }
        Some(vec![format!("{prefix}[x] {} {DONE} {today}{id}", trim_end(&body))])
    }

    /// The line after its status is set to [status] from a status menu, a
    /// board column or the command line. Done from open is the tick, a
    /// repeat and all; else the done and cancelled dates follow the status's
    /// type, kept when it was of that type already. The old reason goes with
    /// the old status unless [reason] gives one, and a blank one takes it
    /// away; to the same status only the reason changes. `None` when nothing
    /// does.
    pub fn with_status(raw: &str, status: char, reason: Option<&str>, today: &str) -> Option<Vec<String>> {
        Self::with_status_waiting(raw, status, reason, None, today)
    }

    /// `with_status`, and who the task waits for: the old `[waiting:: …]`
    /// goes with the old status as the reason does, unless [waiting] gives
    /// one, and a blank one takes it away (`docs/specs/work-items.md`).
    pub fn with_status_waiting(raw: &str, status: char, reason: Option<&str>, waiting: Option<&str>, today: &str) -> Option<Vec<String>> {
        let statuses = TaskStatuses::current();
        let mut fields = Self::fields(raw)?;
        let one_line = |text: &str| Some(text.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
        let given = reason.map(one_line);
        let waiting = waiting.map(one_line);
        if status == fields.status {
            if given.is_none() && waiting.is_none() {
                return None;
            }
            let mut changed = fields.clone();
            if let Some(reason) = given {
                changed.reason = reason;
            }
            if let Some(waiting) = waiting {
                changed.waiting = waiting;
            }
            if changed == fields {
                return None;
            }
            return Self::edited(raw, &changed).map(|line| vec![line]);
        }
        let (reason, waiting) = (given.flatten(), waiting.flatten());
        let (from, to) = (statuses.kind(fields.status), statuses.kind(status));
        if to == TaskType::Done && !from.is_closed() {
            let mut lines = Self::toggled(raw, today)?;
            if status != 'x' || reason.is_some() || waiting.is_some() {
                let last = lines.last_mut()?;
                let mut done = Self::fields(last)?;
                done.status = status;
                done.reason = reason;
                done.waiting = waiting;
                *last = Self::edited(last, &done)?;
            }
            return Some(lines);
        }
        let date = |kind: TaskType, now: &Option<String>| match (to == kind, from == kind) {
            (true, true) => now.clone(),
            (true, false) => Some(today.to_string()),
            _ => None,
        };
        fields.done = date(TaskType::Done, &fields.done);
        fields.cancelled = date(TaskType::Cancelled, &fields.cancelled);
        fields.status = status;
        fields.reason = reason;
        fields.waiting = waiting;
        Self::edited(raw, &fields).map(|line| vec![line])
    }

    /// The next occurrence above the one just done, every date moved by the
    /// same number of days. `None` when the rule is not a plain interval or
    /// the task has no date to move.
    fn complete_recurring(prefix: &str, body: &str, today: &str) -> Option<Vec<String>> {
        let (text, meta) = TaskMetadata::split(body);
        let rule = &meta.iter().find(|m| m.emoji == RECUR)?.value;
        let recurrence = Recurrence::parse(rule)?;
        let now = Day::parse(today)?;
        let mut dates: HashMap<&str, Day> = HashMap::new();
        for m in &meta {
            if let Some(day) = Day::parse(&m.value) {
                dates.entry(m.emoji.as_str()).or_insert(day);
            }
        }
        let leading = MOVED.iter().find_map(|e| dates.get(e).copied())?;
        let from = if recurrence.when_done { now } else { leading };
        let shift = leading.days_to(recurrence.next(from, now)?);
        // The next one names its own days; the one done keeps its text.
        let next_text = Self::move_named_days(&text, MOVED.iter().filter_map(|e| dates.get(e).copied()), shift);
        let mut parts = vec![trim_end(&next_text).to_string()];
        for m in &meta {
            let value = match dates.get(m.emoji.as_str()) {
                Some(date) if MOVED.contains(&m.emoji.as_str()) => date.adding_days(shift).to_string(),
                _ => m.value.clone(),
            };
            parts.push(trim_end(&format!("{} {}", m.emoji, value)).to_string());
        }
        parts.retain(|p| !p.is_empty());
        // The ID and the dependencies stay with the work still to do, so a
        // link to the task points at it and the ID stays the vault's only one.
        let done = if meta.iter().any(|m| m.emoji == ID || m.emoji == BLOCKED) {
            let kept = meta
                .iter()
                .filter(|m| m.emoji != ID && m.emoji != BLOCKED)
                .map(|m| trim_end(&format!("{} {}", m.emoji, m.value)).to_string());
            std::iter::once(trim_end(&text).to_string()).chain(kept).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
        } else {
            trim_end(body).to_string()
        };
        Some(vec![format!("{prefix}[ ] {}", parts.join(" ")), format!("{prefix}[x] {done} {DONE} {today}")])
    }

    /// A task that names a planned day in its text, `Rent of 16 Dec 2026`
    /// or `مورخ ۱۶ آذر ۱۴۰۵`, names the next occurrence's
    /// (`jalali-recurrence.md` §2): each of [days], said in any of
    /// [Self::day_forms], moves by [shift] and keeps its form, in one pass,
    /// so a day moved is not moved again. A form counts only as a whole
    /// word: `116 Dec 2026` stays.
    fn move_named_days(text: &str, days: impl Iterator<Item = Day>, shift: i64) -> String {
        let mut moves: Vec<(String, String)> = Vec::new();
        for day in days {
            let next = day.adding_days(shift);
            moves.extend(Self::day_forms(day).into_iter().zip(Self::day_forms(next)));
        }
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            let before = out.chars().next_back();
            let found =
                moves.iter().find(|(old, _)| rest.starts_with(old.as_str()) && !word(before) && !word(rest[old.len()..].chars().next()));
            if let Some((old, new)) = found {
                out.push_str(new);
                rest = &rest[old.len()..];
            } else {
                let c = rest.chars().next().unwrap_or_default();
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
        out
    }

    /// The ways a task's text names [day]: `16 Dec 2026`, `16 December
    /// 2026` (each also with the day as `06`), `2026-12-16`, and its Jalali
    /// chip, `۱۶ آذر ۱۴۰۵`. Each form of a day lines up with the same form
    /// of another.
    fn day_forms(day: Day) -> Vec<String> {
        let date = day.date();
        ["%-d %b %Y", "%d %b %Y", "%-d %B %Y", "%d %B %Y", "%Y-%m-%d"]
            .iter()
            .map(|f| date.format(f).to_string())
            .chain(std::iter::once(Jalali::date(day)))
            .collect()
    }

    /// The line a task is on now: the recorded line when it still holds the
    /// same task, else the first line that does.
    pub fn locate(lines: &[&str], line: usize, text: &str) -> Option<usize> {
        let holds = |at: usize| Self::parse(lines[at], at, "").is_some_and(|task| task.text == text);
        if line < lines.len() && holds(line) {
            return Some(line);
        }
        (0..lines.len()).find(|&at| holds(at))
    }

    /// The task on [raw], in parts; `None` when the line is not a task.
    pub fn fields(raw: &str) -> Option<TaskFields> {
        let caps = FIELDS_LINE.captures(raw)?;
        let (text, meta) = TaskMetadata::split(&caps[3]);
        let (text, inline) = InlineFields::take(&text);
        let mut fields = TaskFields {
            status: caps[2].chars().next()?,
            text,
            reason: inline.reason,
            waiting: inline.waiting,
            epic: inline.epic,
            ..TaskFields::default()
        };
        for m in meta {
            let value = (!m.value.is_empty()).then(|| m.value.clone());
            match m.emoji.as_str() {
                "➕" => fields.created = value,
                "🛫" => fields.start = value,
                "⏳" => fields.scheduled = value,
                "📅" => fields.due = value,
                "❌" => fields.cancelled = value,
                "✅" => fields.done = value,
                "🔁" => fields.recurring = value,
                "🔺" | "⏫" | "🔼" | "🔽" | "⏬" => fields.priority = Some(m.emoji),
                _ => fields.other.push(m),
            }
        }
        Some(fields)
    }

    /// [raw] with its 📅, or with none its ⏳, set to [day]; every other
    /// byte stays. `None` when it is no task, or has neither.
    pub fn with_late_day(raw: &str, day: &str) -> Option<String> {
        Self::changing(raw, |body| TaskMetadata::with_day("📅", day, body).or_else(|| TaskMetadata::with_day("⏳", day, body)))
    }

    /// [raw] without its ⏳ and its 📅; every other byte stays.
    pub fn without_days(raw: &str) -> Option<String> {
        Self::changing(raw, |body| Some(TaskMetadata::removing(&["⏳", "📅"], body)))
    }

    /// [raw] with what [change] makes of its text and fields; its box and
    /// its block id stay.
    fn changing(raw: &str, change: impl FnOnce(&str) -> Option<String>) -> Option<String> {
        let body = PATTERN.captures(raw)?.get(3)?;
        let end = body.start() + BLOCK_ID.find(body.as_str()).map_or(body.len(), |id| id.start());
        Some(format!("{}{}{}", &raw[..body.start()], change(&raw[body.start()..end])?, &raw[end..]))
    }

    /// [raw] with its task written from [fields]: the same indent, bullet
    /// and block id, the signifiers in the Tasks plugin's order. A field in
    /// the text with a waiting, reason or epic key (a second
    /// `[waiting:: …]`, text when read) leaves the text: with its key
    /// written it would come first and be read back in place of the value
    /// written, and with its key cleared it would be read as the value.
    pub fn edited(raw: &str, fields: &TaskFields) -> Option<String> {
        let caps = FIELDS_LINE.captures(raw)?;
        let mut parts = vec![InlineFields::without(trim(&fields.text), &InlineFields::KEYS)];
        for (key, value) in [("reason", &fields.reason), ("waiting", &fields.waiting), ("epic", &fields.epic)] {
            if let Some(field) = value.as_deref().and_then(|value| InlineFields::field(key, value)) {
                parts.push(field);
            }
        }
        if let Some(priority) = &fields.priority {
            parts.push(priority.clone());
        }
        if let Some(rule) = fields.recurring.as_deref().map(trim).filter(|r| !r.is_empty()) {
            parts.push(format!("🔁 {rule}"));
        }
        const AFTER_RULE: [&str; 3] = ["🏁", "⛔", "🆔"];
        for emoji in AFTER_RULE {
            for m in fields.other.iter().filter(|m| m.emoji == emoji) {
                parts.push(format!("{} {}", m.emoji, m.value));
            }
        }
        let dated = [
            ("➕", &fields.created),
            ("🛫", &fields.start),
            ("⏳", &fields.scheduled),
            ("📅", &fields.due),
            ("❌", &fields.cancelled),
            ("✅", &fields.done),
        ];
        for (emoji, value) in dated {
            if let Some(value) = value.as_deref().filter(|v| !v.is_empty()) {
                parts.push(format!("{emoji} {value}"));
            }
        }
        for m in fields.other.iter().filter(|m| !AFTER_RULE.contains(&m.emoji.as_str())) {
            parts.push(format!("{} {}", m.emoji, m.value));
        }
        parts.retain(|p| !p.is_empty());
        let id = caps.get(4).map_or("", |m| m.as_str());
        Some(format!("{}[{}] {}{}", &caps[1], fields.status, parts.join(" "), id))
    }

    /// A new task's line from [fields], as `- [ ] text` and its signifiers
    /// in the Tasks plugin's order; none when there is no text. A task is
    /// one line: line breaks in the text become spaces.
    pub fn written(fields: &TaskFields) -> Option<String> {
        let mut fields = fields.clone();
        fields.text = fields.text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if fields.text.is_empty() {
            return None;
        }
        let status = if matches!(fields.status, '\n' | '\r' | ']') { ' ' } else { fields.status };
        Self::edited(&format!("- [{status}]"), &fields)
    }
}

/// A task's inline fields, Dataview's `[key:: value]` in its description,
/// after the text and before the Tasks plugin's signifiers, which the
/// plugin keeps as part of the description: `reason` (why it is in its
/// status, cancelled or waiting), `waiting` (who owes the next step) and
/// `epic` (the epic it is put in). The rules are Daftar's on macOS and
/// Android (`docs/specs/task-reasons-and-statuses.md`, `docs/specs/work-items.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct InlineFields {
    pub reason: Option<String>,
    pub waiting: Option<String>,
    pub epic: Option<String>,
}

impl InlineFields {
    /// The keys, in the order the fields are written.
    pub const KEYS: [&'static str; 3] = ["reason", "waiting", "epic"];

    /// Where the first field of each of [keys] is in [text], in bytes, with
    /// its key and value, in the text's order. The key comes straight after
    /// the bracket, in any case, and the value runs to the bracket that
    /// closes the field, so a `[[link]]` can be in it. A later field with a
    /// key already found is text, and so is a field that never closes.
    fn find<'k>(text: &str, keys: &[&'k str]) -> Vec<(&'k str, std::ops::Range<usize>, String)> {
        Self::find_in(text, keys, false)
    }

    /// `find`, with every field of each of [keys] when [all] is set.
    pub(crate) fn find_in<'k>(text: &str, keys: &[&'k str], all: bool) -> Vec<(&'k str, std::ops::Range<usize>, String)> {
        let mut found: Vec<(&str, std::ops::Range<usize>, String)> = Vec::new();
        let mut from = 0;
        while let Some(at) = text[from..].find('[').map(|i| from + i) {
            from = at + 1;
            let rest = &text[at + 1..];
            let Some(key) = keys.iter().copied().find(|key| rest.get(..key.len()).is_some_and(|k| k.eq_ignore_ascii_case(key))) else {
                continue;
            };
            let after = rest[key.len()..].trim_start_matches(is_blank);
            let Some(value) = after.strip_prefix("::") else { continue };
            let start = text.len() - value.len();
            let mut depth = 1;
            let close = text[start..].char_indices().find_map(|(i, c)| {
                depth += match c {
                    '[' => 1,
                    ']' => -1,
                    _ => 0,
                };
                (depth == 0).then_some(start + i)
            });
            let Some(close) = close else { continue };
            from = close + 1;
            if all || !found.iter().any(|(known, ..)| *known == key) {
                found.push((key, at..close + 1, trim(&text[start..close]).to_string()));
            }
        }
        found
    }

    /// [text] without its fields, the spaces around each folded into one,
    /// and the fields; an empty one is none.
    pub fn take(text: &str) -> (String, InlineFields) {
        if !text.contains("::") {
            return (text.to_string(), InlineFields::default());
        }
        let found = Self::find(text, &Self::KEYS);
        if found.is_empty() {
            return (text.to_string(), InlineFields::default());
        }
        let mut fields = InlineFields::default();
        for (key, _, value) in &found {
            let value = Some(value.clone()).filter(|v| !v.is_empty());
            match *key {
                "reason" => fields.reason = value,
                "waiting" => fields.waiting = value,
                _ => fields.epic = value,
            }
        }
        (Self::removing(text, found.into_iter().map(|(_, range, _)| range).collect()), fields)
    }

    /// [text] without any field of [keys]: the first, which is the value,
    /// and a later one, which would be read as the value once the first is
    /// gone.
    pub fn without(text: &str, keys: &[&str]) -> String {
        if !text.contains("::") {
            return text.to_string();
        }
        let found = Self::find_in(text, keys, true);
        if found.is_empty() {
            return text.to_string();
        }
        Self::removing(text, found.into_iter().map(|(_, range, _)| range).collect())
    }

    /// Where each field is in [text], in bytes, in the text's order.
    pub fn ranges(text: &str) -> Vec<std::ops::Range<usize>> {
        if text.contains("::") { Self::find(text, &Self::KEYS).into_iter().map(|(_, range, _)| range).collect() } else { Vec::new() }
    }

    /// [text] with [ranges] (in the text's order) taken out, the spaces
    /// around each folded into one, trimmed.
    fn removing(text: &str, ranges: Vec<std::ops::Range<usize>>) -> String {
        let mut out = text.to_string();
        for range in ranges.into_iter().rev() {
            let (before, after) = (trim_end(&out[..range.start]), out[range.end..].trim_start_matches(is_blank));
            out = if before.is_empty() || after.is_empty() { format!("{before}{after}") } else { format!("{before} {after}") };
        }
        trim(&out).to_string()
    }

    /// The field `[key:: value]`: on one line, and with brackets that do
    /// not balance made round, so the field still closes where it should.
    /// `None` for a blank value.
    pub fn field(key: &str, value: &str) -> Option<String> {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() {
            return None;
        }
        let mut depth = 0i32;
        let balanced = value.chars().all(|c| {
            depth += match c {
                '[' => 1,
                ']' => -1,
                _ => 0,
            };
            depth >= 0
        }) && depth == 0;
        let value = if balanced { value } else { value.replace('[', "(").replace(']', ")") };
        Some(format!("[{key}:: {value}]"))
    }
}

/// The `[reason:: …]` field alone: see `InlineFields`.
pub struct TaskReason;

impl TaskReason {
    /// [text] without its reason, the spaces around it folded into one,
    /// and the reason; `None` for none or an empty one.
    pub fn take(text: &str) -> (String, Option<String>) {
        if !text.contains("::") {
            return (text.to_string(), None);
        }
        let Some((_, range, value)) = InlineFields::find(text, &["reason"]).pop() else { return (text.to_string(), None) };
        (InlineFields::removing(text, vec![range]), Some(value).filter(|v| !v.is_empty()))
    }

    /// Where the field is in [text], in bytes.
    pub fn range(text: &str) -> Option<std::ops::Range<usize>> {
        if text.contains("::") { InlineFields::find(text, &["reason"]).pop().map(|(_, range, _)| range) } else { None }
    }

    /// [text] without its field.
    pub fn remove(text: &str) -> String {
        Self::take(text).0
    }

    /// The field for [value]; `None` for a blank one.
    pub fn field(value: &str) -> Option<String> {
        InlineFields::field("reason", value)
    }
}

/// A task's ID, `🆔`, and the IDs of its `⛔`: letters, digits, `-` and
/// `_`. A new one is drawn at random (`docs/specs/work-items.md`, 3.2).
pub struct TaskIds;

impl TaskIds {
    /// The characters a new ID is drawn from: no `0 1 i l o`.
    pub const ALPHABET: &'static str = "23456789abcdefghjkmnpqrstuvwxyz";

    pub fn is_id(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    }

    /// The IDs of a `⛔` value: separated by commas, the spaces around
    /// them left out, an empty one skipped.
    pub fn list(value: &str) -> Vec<String> {
        value.split(',').map(trim).filter(|id| !id.is_empty()).map(String::from).collect()
    }

    /// The longest prefix a new ID takes: the ID, `-` and its characters
    /// stay within the 32 a signifier's value is read up to, with room for
    /// the longer draws of a crowded prefix.
    pub const PREFIX_MAX: usize = 24;

    /// The prefix of a new ID in a note with [properties]: its `prefix`,
    /// in small letters, with only `a–z` and `0–9` kept, cut to
    /// `PREFIX_MAX` characters; `None` when nothing is left.
    pub fn prefix(properties: &[(String, Vec<String>)]) -> Option<String> {
        let (_, values) = properties.iter().find(|(key, _)| key.trim().eq_ignore_ascii_case("prefix"))?;
        let prefix: String = values
            .first()?
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            .take(Self::PREFIX_MAX)
            .collect();
        (!prefix.is_empty()).then_some(prefix)
    }

    /// A new ID: `<prefix>-` and 4 characters, or 6 with no prefix, drawn
    /// again while [taken] says a task has it. [random] gives a number
    /// under the one it is passed (`RandomNote::number`, or a fixed list in
    /// a test); after a thousand draws taken, each draw is a character longer.
    pub fn draw(prefix: Option<&str>, taken: impl Fn(&str) -> bool, mut random: impl FnMut(usize) -> usize) -> String {
        let alphabet: Vec<char> = Self::ALPHABET.chars().collect();
        let mut draws = 0;
        loop {
            let length = if prefix.is_some() { 4 } else { 6 } + draws / 1000;
            let drawn: String = (0..length).map(|_| alphabet[random(alphabet.len()) % alphabet.len()]).collect();
            let id = match prefix {
                Some(prefix) => format!("{prefix}-{drawn}"),
                None => drawn,
            };
            if !taken(&id) {
                return id;
            }
            draws += 1;
        }
    }
}

impl TaskLine {
    /// Whether [raw], a task's line, is the task [expected] names: the whole
    /// line, the line after its checkbox, or the task's text, exactly, but for
    /// whitespace around it. A tool that read the task before acts on it only
    /// while this holds.
    pub fn holds(raw: &str, expected: &str) -> bool {
        let raw = raw.trim_end_matches('\r');
        let expected = expected.trim();
        let Some(task) = TaskLine::parse(raw, 0, "") else { return false };
        let body = raw.split_once(']').map_or("", |(_, body)| body.trim());
        !expected.is_empty() && (raw.trim() == expected || body == expected || task.text.trim() == expected)
    }
}

/// How often a task comes back: the plain intervals, and months and years of
/// the Jalali calendar (`docs/specs/jalali-recurrence.md`). A rule with
/// weekdays or ordinals is refused rather than guessed at, because a wrong
/// guess writes a wrong date into the vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recurrence {
    pub amount: u32,
    pub unit: Unit,
    pub when_done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
    /// `every jalali month`: the same day of the Jalali month.
    JalaliMonth,
    /// `every jalali year`.
    JalaliYear,
}

/// The most a rule's number may be, in every app: a larger one is refused,
/// so the task is ticked with no next occurrence.
pub const MAX_AMOUNT: u32 = 10_000;

/// The most chained steps of a month or a year: 333 years of months.
const MAX_STEPS: u32 = 4000;

static RULE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^every(?:\s+(\d+))?\s+(?:(jalali)\s+(month|year)|(day|week|month|year))s?$").unwrap());

impl Recurrence {
    pub fn parse(rule: &str) -> Option<Recurrence> {
        let mut text = trim(rule).to_lowercase();
        let when_done = text.ends_with("when done");
        if when_done {
            text = trim(&text[..text.len() - "when done".len()]).to_string();
        }
        let caps = RULE.captures(&text)?;
        let amount = match caps.get(1) {
            Some(m) => m.as_str().parse().ok()?,
            None => 1,
        };
        if amount == 0 || amount > MAX_AMOUNT {
            return None;
        }
        let unit = match caps.get(3).map(|m| m.as_str()) {
            Some("month") => Unit::JalaliMonth,
            Some(_) => Unit::JalaliYear,
            None => match &caps[4] {
                "day" => Unit::Day,
                "week" => Unit::Week,
                "month" => Unit::Month,
                _ => Unit::Year,
            },
        };
        Some(Recurrence { amount, unit, when_done })
    }

    /// Stepped until it lands after [not_before], so a daily task ticked ten
    /// days late does not come back already overdue: days and weeks in one
    /// jump, months and years a step at a time, as each clamps from the day
    /// the last one reached. `None` when a step runs off the calendar, or
    /// months and years would take more than `MAX_STEPS`.
    pub fn next(&self, from: Day, not_before: Day) -> Option<Day> {
        let days = match self.unit {
            Unit::Day => Some(i64::from(self.amount)),
            Unit::Week => Some(7 * i64::from(self.amount)),
            _ => None,
        };
        if let Some(days) = days {
            let behind = from.days_to(not_before);
            let steps = if behind < 0 { 1 } else { behind / days + 1 };
            return from.checked_adding_days(steps.checked_mul(days)?);
        }
        let mut date = self.step(from)?;
        let mut guard = 0;
        while date <= not_before {
            if guard == MAX_STEPS {
                return None;
            }
            date = self.step(date)?;
            guard += 1;
        }
        Some(date)
    }

    fn step(self, day: Day) -> Option<Day> {
        let n = i64::from(self.amount);
        match self.unit {
            Unit::Day => day.checked_adding_days(n),
            Unit::Week => day.checked_adding_days(7 * n),
            Unit::Month => day.checked_adding_months(n),
            Unit::Year => day.checked_adding_months(12 * n),
            Unit::JalaliMonth => Jalali::adding_months(day, n),
            Unit::JalaliYear => Jalali::adding_months(day, 12 * n),
        }
    }
}

/// A task's parts, as the edit form shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFields {
    pub status: char,
    pub text: String,
    /// The priority's emoji, 🔺 ⏫ 🔼 🔽 or ⏬; `None` for none.
    pub priority: Option<String>,
    pub recurring: Option<String>,
    pub created: Option<String>,
    pub start: Option<String>,
    pub scheduled: Option<String>,
    pub due: Option<String>,
    pub cancelled: Option<String>,
    pub done: Option<String>,
    /// The `[reason:: …]` field's value.
    pub reason: Option<String>,
    /// The `[waiting:: …]` field's value.
    pub waiting: Option<String>,
    /// The `[epic:: …]` field's value.
    pub epic: Option<String>,
    /// Signifiers the form does not show (🏁, ⛔, 🆔), kept as they are.
    pub other: Vec<Meta>,
}

impl Default for TaskFields {
    fn default() -> Self {
        TaskFields {
            status: ' ',
            text: String::new(),
            priority: None,
            recurring: None,
            created: None,
            start: None,
            scheduled: None,
            due: None,
            cancelled: None,
            done: None,
            reason: None,
            waiting: None,
            epic: None,
            other: Vec::new(),
        }
    }
}

impl TaskFields {
    /// Its `🆔`, when that is an ID.
    pub fn id(&self) -> Option<&str> {
        self.other.iter().find(|m| m.emoji == ID).map(|m| m.value.as_str()).filter(|v| TaskIds::is_id(v))
    }

    /// The IDs of its `⛔`.
    pub fn depends_on(&self) -> Vec<String> {
        self.other.iter().find(|m| m.emoji == BLOCKED).map_or_default(|m| TaskIds::list(&m.value))
    }
}

impl TaskLine {
    /// [raw] with the ID [id] (`🆔`), among the signifiers after the rule;
    /// `None` when it is no task or has a `🆔` already.
    pub fn with_id(raw: &str, id: &str) -> Option<String> {
        let mut fields = Self::fields(raw)?;
        if fields.other.iter().any(|m| m.emoji == ID) {
            return None;
        }
        fields.other.push(Meta::new(ID, id));
        Self::edited(raw, &fields)
    }

    /// [raw] waiting on the task [id] too: [id] added to the end of its `⛔`
    /// list, or a new `⛔`. `None` when it is no task, or waits on it already.
    pub fn with_dependency(raw: &str, id: &str) -> Option<String> {
        let mut fields = Self::fields(raw)?;
        match fields.other.iter_mut().find(|m| m.emoji == BLOCKED) {
            Some(meta) if TaskIds::list(&meta.value).iter().any(|known| known == id) => return None,
            Some(meta) => meta.value = if trim(&meta.value).is_empty() { id.to_string() } else { format!("{},{id}", trim(&meta.value)) },
            None => fields.other.push(Meta::new(BLOCKED, id)),
        }
        Self::edited(raw, &fields)
    }

    /// [raw] no longer waiting on the task [id]: the `⛔` goes when its list
    /// is left empty. `None` when it is no task, or does not wait on it.
    pub fn without_dependency(raw: &str, id: &str) -> Option<String> {
        let mut fields = Self::fields(raw)?;
        let at = fields.other.iter().position(|m| m.emoji == BLOCKED)?;
        let list = TaskIds::list(&fields.other[at].value);
        if !list.iter().any(|known| known == id) {
            return None;
        }
        let kept: Vec<String> = list.into_iter().filter(|known| known != id).collect();
        if kept.is_empty() {
            fields.other.remove(at);
        } else {
            fields.other[at].value = kept.join(",");
        }
        Self::edited(raw, &fields)
    }
}

impl TaskFields {
    /// What the New Task form starts with on [today] (`docs/specs/new-task.md`):
    /// ➕ today, and ⏳ `tasks.default_scheduled` days after it when [file],
    /// the settings in use, says more than 0 (`docs/specs/more-vault-settings.md`).
    pub fn new_task(today: Day, file: &crate::ConfigFile) -> TaskFields {
        let days = file.int("tasks.default_scheduled").filter(|days| (1..=365).contains(days));
        TaskFields {
            created: Some(today.to_string()),
            scheduled: days.map(|days| today.adding_days(days).to_string()),
            ..TaskFields::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_task_is_scheduled() {
        let today = Day::parse("2026-11-25").unwrap();
        let fields = TaskFields::new_task(today, &crate::ConfigFile::new("[tasks]\ndefault_scheduled = 3\n"));
        let line = |fields: &TaskFields| TaskLine::written(&TaskFields { text: "Call".into(), ..fields.clone() }).unwrap();
        assert_eq!((fields.created.as_deref(), fields.scheduled.as_deref()), (Some("2026-11-25"), Some("2026-11-28")));
        assert_eq!(line(&fields), "- [ ] Call ➕ 2026-11-25 ⏳ 2026-11-28");
        let plain = TaskFields::new_task(today, &crate::ConfigFile::new("[tasks]\ndefault_scheduled = 0\n"));
        assert_eq!(line(&plain), "- [ ] Call ➕ 2026-11-25");
        assert_eq!(TaskFields::new_task(today, &crate::ConfigFile::new("")), plain);
    }

    fn toggled(raw: &str, today: &str) -> Vec<String> {
        TaskLine::toggled(raw, today).unwrap()
    }

    #[test]
    fn tags_after_the_dates_stay_in_the_text() {
        let task = TaskLine::parse("- [ ] Fix the oven door 📅 2026-10-20 ⏫ #kit #home", 0, "").unwrap();
        assert_eq!(task.due.as_deref(), Some("2026-10-20"));
        assert_eq!(task.priority.as_deref(), Some("⏫"));
        assert_eq!(task.text, "Fix the oven door #kit #home");
    }

    #[test]
    fn complete_adds_the_done_date() {
        assert_eq!(toggled("- [ ] Ship it ⏳ 2026-10-04", "2026-10-05"), ["- [x] Ship it ⏳ 2026-10-04 ✅ 2026-10-05"]);
        assert_eq!(toggled("    - [/] Half done", "2026-10-05"), ["    - [x] Half done ✅ 2026-10-05"]);
    }

    #[test]
    fn reopen_takes_the_date_off() {
        assert_eq!(toggled("- [x] Ship it ⏳ 2026-10-04 ✅ 2026-10-05", "2026-10-06"), ["- [ ] Ship it ⏳ 2026-10-04"]);
        assert_eq!(toggled("- [-] Dropped ❌ 2026-10-05", "2026-10-06"), ["- [ ] Dropped"]);
    }

    #[test]
    fn reopening_takes_only_the_date_field_off() {
        // The done date is a field at the end; the same words in the sentence stay.
        assert_eq!(toggled("- [x] Bought ✅ 2026-01-01 stickers ✅ 2026-11-01", "2026-11-10"), ["- [ ] Bought ✅ 2026-01-01 stickers"]);
        assert_eq!(
            toggled("- [-] Note the ❌ 2026-01-01 rule ⏳ 2026-11-02 ❌ 2026-11-03 #kit ^b1", "2026-11-10"),
            ["- [ ] Note the ❌ 2026-01-01 rule ⏳ 2026-11-02 #kit ^b1"]
        );
        assert_eq!(toggled("- [x] Both ✅\u{FE0F} 2026-11-01 📅 2026-11-02", "2026-11-10"), ["- [ ] Both 📅 2026-11-02"]);
        assert_eq!(toggled("- [x] No date ✅", "2026-11-10"), ["- [ ] No date ✅"]);
    }

    #[test]
    fn a_signifier_with_a_variation_selector_is_read() {
        // Some keyboards write U+FE0F after an emoji; the Tasks plugin reads the date all the same.
        let raw = "- [ ] Water the plants ⏫\u{FE0F} 🔁\u{FE0F} every week ⏳\u{FE0F} 2026-11-10 📅\u{FE0F}2026-11-12";
        let task = TaskLine::parse(raw, 0, "").unwrap();
        assert_eq!((task.text.as_str(), task.priority.as_deref()), ("Water the plants", Some("⏫")));
        assert_eq!(task.recurring.as_deref(), Some("every week"));
        assert_eq!((task.scheduled.as_deref(), task.due.as_deref()), (Some("2026-11-10"), Some("2026-11-12")));
        // Ticked, it repeats; written back, it is the plain form.
        assert_eq!(
            toggled("- [ ] Water 🔁\u{FE0F} every week ⏳\u{FE0F} 2026-11-10", "2026-11-10")[0],
            "- [ ] Water 🔁 every week ⏳ 2026-11-17"
        );
        // An emoji in the sentence keeps its selector.
        assert_eq!(TaskLine::parse("- [ ] Buy ✅\u{FE0F} stickers 📅 2026-11-10", 0, "").unwrap().text, "Buy ✅\u{FE0F} stickers");
    }

    #[test]
    fn a_box_with_no_space_after_it_is_not_a_task() {
        // A one-letter link in a list, `- [x](…)`, is not a done task named "(…)".
        for line in ["- [x](https://example.com) a link", "- [A](Notes/A.md)", "- [ ]glued"] {
            assert!(!TaskLine::is_task(line), "{line}");
            assert_eq!(TaskLine::fields(line), None, "{line}");
            assert_eq!(TaskLine::toggled(line, "2026-11-10"), None, "{line}");
        }
        for line in ["- [ ]", "- [ ] ", "- [ ]\ta tab", "> 1. [/] numbered, in a quote"] {
            assert!(TaskLine::is_task(line) && TaskLine::fields(line).is_some(), "{line}");
        }
    }

    #[test]
    fn a_task_of_only_its_tags_reads_back_the_same() {
        let line = "- [x] ⏳ 2026-02-30#2026word";
        let fields = TaskLine::fields(line).unwrap();
        assert_eq!(fields.text, "#2026word");
        let edited = TaskLine::edited(line, &fields).unwrap();
        assert_eq!(edited, "- [x] #2026word ⏳ 2026-02-30");
        assert_eq!(TaskLine::fields(&edited), Some(fields));
    }

    #[test]
    fn a_blocked_list_takes_only_ids() {
        let prose = "Talk to legal ⛔ the contract is stuck, ask again next week";
        let task = TaskLine::parse(&format!("- [ ] {prose}"), 0, "").unwrap();
        assert_eq!((task.text.as_str(), task.depends_on.len()), (prose, 0));
        let list = TaskLine::parse("- [ ] T ⛔ a1 , ,b_2, 📅 2026-12-05", 0, "").unwrap();
        assert_eq!((list.text.as_str(), list.depends_on), ("T", vec!["a1".to_string(), "b_2".to_string()]));
    }

    #[test]
    fn repeat_leaves_the_next_one_above() {
        assert_eq!(
            toggled("- [ ] Water plants 🔁 every week ⏳ 2026-10-01 📅 2026-10-03", "2026-10-02"),
            [
                "- [ ] Water plants 🔁 every week ⏳ 2026-10-08 📅 2026-10-10",
                "- [x] Water plants 🔁 every week ⏳ 2026-10-01 📅 2026-10-03 ✅ 2026-10-02",
            ]
        );
    }

    #[test]
    fn late_repeat_lands_in_the_future() {
        assert_eq!(toggled("- [ ] Daily 🔁 every day ⏳ 2026-10-01", "2026-10-10")[0], "- [ ] Daily 🔁 every day ⏳ 2026-10-11");
    }

    #[test]
    fn repeat_when_done_counts_from_today() {
        assert_eq!(
            toggled("- [ ] Haircut 🔁 every month when done ⏳ 2026-01-31", "2026-03-15")[0],
            "- [ ] Haircut 🔁 every month when done ⏳ 2026-04-15"
        );
    }

    #[test]
    fn a_line_holds_only_its_own_task() {
        let raw = "  - [ ] Water plants 📅 2026-11-06";
        for named in ["Water plants", "- [ ] Water plants 📅 2026-11-06", "Water plants 📅 2026-11-06", " Water plants "] {
            assert!(TaskLine::holds(raw, named), "{named}");
        }
        for other in ["a", "Water", "plants", ""] {
            assert!(!TaskLine::holds(raw, other), "{other}");
        }
        assert!(!TaskLine::holds("Water plants", "Water plants"));
    }

    #[test]
    fn a_number_over_the_limit_is_refused() {
        assert_eq!(Recurrence::parse("every 10000 years").map(|r| r.amount), Some(10_000));
        for refused in ["every 10001 days", "every 999999999 years", "every 4000000000 days", "every 99999999999999999999 weeks"] {
            assert_eq!(Recurrence::parse(refused), None, "{refused}");
        }
        // Ticked with no next occurrence, never a crash.
        assert_eq!(
            toggled("- [ ] Far 🔁 every 999999999 years 📅 2026-01-01", "2026-01-01"),
            ["- [x] Far 🔁 every 999999999 years 📅 2026-01-01 ✅ 2026-01-01"]
        );
        assert_eq!(
            toggled("- [ ] Far 🔁 every 10000 years 📅 2026-01-01", "2026-01-01")[0],
            "- [ ] Far 🔁 every 10000 years 📅 12026-01-01"
        );
    }

    #[test]
    fn a_task_ticked_years_late_comes_back_after_today() {
        assert_eq!(toggled("- [ ] Water 🔁 every day 📅 1990-01-01", "2026-11-06")[0], "- [ ] Water 🔁 every day 📅 2026-11-07");
        assert_eq!(toggled("- [ ] Bins 🔁 every 2 weeks 📅 1990-01-01", "2026-11-06")[0], "- [ ] Bins 🔁 every 2 weeks 📅 2026-11-16");
        assert_eq!(toggled("- [ ] Rent 🔁 every month 📅 1990-01-31", "2026-11-06")[0], "- [ ] Rent 🔁 every month 📅 2026-11-28");
        assert_eq!(toggled("- [ ] Early 🔁 every day 📅 2026-12-01", "2026-11-06")[0], "- [ ] Early 🔁 every day 📅 2026-12-02");
    }

    #[test]
    fn a_task_repeats_by_jalali_only_with_a_jalali_rule_it_reads() {
        let jalali = |line: &str| TaskLine::parse(line, 0, "").unwrap().repeats_by_jalali();
        assert!(jalali("- [ ] Pay 🔁 every jalali month ⏳ 2027-01-02"));
        assert!(jalali("- [x] Pay 🔁 Every 3 Jalali Months when done ⏳ 2027-01-02 ✅ 2027-01-02"));
        assert!(jalali("- [ ] Pay 🔁 every jalali year 📅 2027-03-20"));
        assert!(!jalali("- [ ] Pay 🔁 every month ⏳ 2027-01-02"));
        assert!(!jalali("- [ ] Pay 🔁 every jalali week ⏳ 2027-01-02"));
        assert!(!jalali("- [ ] Pay ⏳ 2027-01-02"));
    }

    #[test]
    fn jalali_rules_are_read() {
        let rule = |text: &str| Recurrence::parse(text).map(|r| (r.amount, r.unit, r.when_done));
        assert_eq!(rule("every jalali month"), Some((1, Unit::JalaliMonth, false)));
        assert_eq!(rule("Every 3 Jalali Months when done"), Some((3, Unit::JalaliMonth, true)));
        assert_eq!(rule("every jalali year"), Some((1, Unit::JalaliYear, false)));
        assert_eq!(rule("every 2 jalali years"), Some((2, Unit::JalaliYear, false)));
        assert_eq!(rule("every month"), Some((1, Unit::Month, false)));
        for refused in ["every jalali week", "every jalali day", "every jalali", "every 0 jalali months", "every jalali month on the 10th"]
        {
            assert_eq!(rule(refused), None, "{refused}");
        }
    }

    #[test]
    fn jalali_repeat_keeps_the_day_of_the_jalali_month() {
        let next = |line: &str, today: &str| toggled(line, today)[0].clone();
        assert_eq!(next("- [ ] Pay 🔁 every jalali month ⏳ 2026-12-31", "2026-12-31"), "- [ ] Pay 🔁 every jalali month ⏳ 2027-01-30");
        assert_eq!(next("- [ ] Pay 🔁 every jalali month ⏳ 2026-09-22", "2026-09-22"), "- [ ] Pay 🔁 every jalali month ⏳ 2026-10-22");
        assert_eq!(next("- [ ] Pay 🔁 every jalali year ⏳ 2025-03-20", "2025-03-20"), "- [ ] Pay 🔁 every jalali year ⏳ 2026-03-20");
        assert_eq!(next("- [ ] Pay 🔁 every jalali month ⏳ 2026-09-01", "2026-11-03"), "- [ ] Pay 🔁 every jalali month ⏳ 2026-12-01");
        assert_eq!(
            next("- [ ] Pay 🔁 every jalali month when done ⏳ 2026-10-01", "2026-11-01"),
            "- [ ] Pay 🔁 every jalali month when done ⏳ 2026-12-01"
        );
        assert_eq!(
            next("- [ ] Pay 🔁 every jalali month ➕ 2026-12-01 ⏳ 2026-12-31 📅 2027-01-02", "2026-12-31"),
            "- [ ] Pay 🔁 every jalali month ➕ 2026-12-01 ⏳ 2027-01-30 📅 2027-02-01"
        );
        assert_eq!(
            next("- [ ] Pay 🔁 every 3 jalali months ⏳ 2026-12-31", "2026-12-31"),
            "- [ ] Pay 🔁 every 3 jalali months ⏳ 2027-03-30"
        );
        // The day named in the text moves with the leading date; the one done keeps it.
        let named = toggled("- [ ] Pay instalment of ۱۶ بهمن ۱۴۰۵ 🔁 every jalali month ⏳ 2027-02-05", "2027-02-05");
        assert_eq!(named[0], "- [ ] Pay instalment of ۱۶ اسفند ۱۴۰۵ 🔁 every jalali month ⏳ 2027-03-07");
        assert_eq!(named[1], "- [x] Pay instalment of ۱۶ بهمن ۱۴۰۵ 🔁 every jalali month ⏳ 2027-02-05 ✅ 2027-02-05");
        assert_eq!(
            next("- [ ] Pay of ۱۶ اسفند ۱۴۰۵ 🔁 every jalali month ⏳ 2027-03-07 📅 2027-03-08", "2027-03-07"),
            "- [ ] Pay of ۱۶ فروردین ۱۴۰۶ 🔁 every jalali month ⏳ 2027-04-05 📅 2027-04-06"
        );
        let with_id = toggled("- [ ] Pay of ۱۶ بهمن ۱۴۰۵ 🔁 every jalali month ⏳ 2027-02-05 🆔 pay1", "2027-02-05");
        assert_eq!(with_id[0], "- [ ] Pay of ۱۶ اسفند ۱۴۰۵ 🔁 every jalali month ⏳ 2027-03-07 🆔 pay1");
        assert_eq!(with_id[1], "- [x] Pay of ۱۶ بهمن ۱۴۰۵ 🔁 every jalali month ⏳ 2027-02-05 ✅ 2027-02-05");
        // Only a planned day moves.
        assert_eq!(
            next("- [ ] Pay of ۱۷ اسفند ۱۴۰۵ 🔁 every jalali month ⏳ 2027-03-07", "2027-03-07"),
            "- [ ] Pay of ۱۷ اسفند ۱۴۰۵ 🔁 every jalali month ⏳ 2027-04-05"
        );
        assert_eq!(
            toggled("- [ ] Pay 🔁 every jalali month ⏳ 2026-12-31", "2026-12-31")[1],
            "- [x] Pay 🔁 every jalali month ⏳ 2026-12-31 ✅ 2026-12-31"
        );
    }

    #[test]
    fn a_repeat_moves_the_day_named_in_its_text() {
        let next = |line: &str, today: &str| toggled(line, today)[0].clone();
        let rent = toggled("- [ ] Pay rent for 16 Dec 2026 🔁 every month ⏳ 2026-12-16", "2026-12-16");
        assert_eq!(rent[0], "- [ ] Pay rent for 16 Jan 2027 🔁 every month ⏳ 2027-01-16");
        assert_eq!(rent[1], "- [x] Pay rent for 16 Dec 2026 🔁 every month ⏳ 2026-12-16 ✅ 2026-12-16");
        assert_eq!(
            next("- [ ] Report of 30 September 2026 🔁 every week ⏳ 2026-09-30", "2026-09-30"),
            "- [ ] Report of 7 October 2026 🔁 every week ⏳ 2026-10-07"
        );
        assert_eq!(
            next("- [ ] Pay 06 Jan 2027 🔁 every day ⏳ 2027-01-06", "2027-01-06"),
            "- [ ] Pay 07 Jan 2027 🔁 every day ⏳ 2027-01-07"
        );
        assert_eq!(
            next("- [ ] Renew 2026-12-16 to 2027-01-15 🔁 every year ⏳ 2026-12-16 📅 2027-01-15", "2026-12-16"),
            "- [ ] Renew 2027-12-16 to 2028-01-15 🔁 every year ⏳ 2027-12-16 📅 2028-01-15"
        );
        // A Jalali day names the new day under any rule.
        assert_eq!(
            next("- [ ] Pay of ۱۶ اسفند ۱۴۰۵ 🔁 every month ⏳ 2027-03-07", "2027-03-07"),
            "- [ ] Pay of ۱۸ فروردین ۱۴۰۶ 🔁 every month ⏳ 2027-04-07"
        );
        // Another day, or a planned one inside a longer word, stays.
        assert_eq!(
            next("- [ ] Pay 17 Dec 2026 and 116 Dec 2026 🔁 every month ⏳ 2026-12-16", "2026-12-16"),
            "- [ ] Pay 17 Dec 2026 and 116 Dec 2026 🔁 every month ⏳ 2027-01-16"
        );
        assert_eq!(
            next("- [ ] Pay 16 Dec 20260 🔁 every month ⏳ 2026-12-16", "2026-12-16"),
            "- [ ] Pay 16 Dec 20260 🔁 every month ⏳ 2027-01-16"
        );
    }

    #[test]
    fn a_jalali_repeat_off_the_calendar_completes_without_one() {
        assert_eq!(
            toggled("- [ ] Far 🔁 every 9000 jalali years ⏳ 2026-12-31", "2026-12-31"),
            ["- [x] Far 🔁 every 9000 jalali years ⏳ 2026-12-31 ✅ 2026-12-31"]
        );
    }

    #[test]
    fn unknown_rule_completes_without_a_repeat() {
        assert_eq!(
            toggled("- [ ] Gym 🔁 every Monday ⏳ 2026-10-05", "2026-10-05"),
            ["- [x] Gym 🔁 every Monday ⏳ 2026-10-05 ✅ 2026-10-05"]
        );
    }

    #[test]
    fn the_block_id_stays_last() {
        assert_eq!(
            toggled("- [ ] t 🔁 every day 📅 2026-10-25 ^abc", "2026-10-25"),
            ["- [ ] t 🔁 every day 📅 2026-10-26", "- [x] t 🔁 every day 📅 2026-10-25 ✅ 2026-10-25 ^abc"]
        );
        assert_eq!(toggled("- [ ] t ^abc", "2026-10-25"), ["- [x] t ✅ 2026-10-25 ^abc"]);
        assert_eq!(toggled("- [x] t ✅ 2026-10-25 ^abc", "2026-10-26"), ["- [ ] t ^abc"]);
    }

    #[test]
    fn emoji_in_prose_is_prose() {
        let (text, meta) = TaskMetadata::split("Book ✅ the table — for dinner ⏳ 2026-10-04");
        assert_eq!(text, "Book ✅ the table — for dinner");
        assert_eq!(meta, [Meta::new("⏳", "2026-10-04")]);
    }

    const FULL: &str = "    - [/] Call [[Alpha]] #work 🔼 🔁 every week 🆔 abc ⏳ 2026-10-24 📅 2026-10-30 ^block-1";

    #[test]
    fn fields_reads_every_part() {
        let fields = TaskLine::fields(FULL).unwrap();
        assert_eq!(fields.status, '/');
        assert_eq!(fields.text, "Call [[Alpha]] #work");
        assert_eq!(fields.priority.as_deref(), Some("🔼"));
        assert_eq!(fields.recurring.as_deref(), Some("every week"));
        assert_eq!(fields.scheduled.as_deref(), Some("2026-10-24"));
        assert_eq!(fields.due.as_deref(), Some("2026-10-30"));
        assert_eq!(fields.other, [Meta::new("🆔", "abc")]);
        assert_eq!(TaskLine::fields("Just a line"), None);
    }

    #[test]
    fn edited_writes_in_the_plugins_order_and_keeps_the_rest() {
        let mut fields = TaskLine::fields(FULL).unwrap();
        assert_eq!(TaskLine::edited(FULL, &fields).as_deref(), Some(FULL));
        fields.due = Some("2026-11-02".into());
        fields.priority = Some("⏫".into());
        fields.start = Some("2026-10-26".into());
        fields.recurring = None;
        assert_eq!(
            TaskLine::edited(FULL, &fields).as_deref(),
            Some("    - [/] Call [[Alpha]] #work ⏫ 🆔 abc 🛫 2026-10-26 ⏳ 2026-10-24 📅 2026-11-02 ^block-1")
        );
    }

    #[test]
    fn a_new_task_is_written_from_its_fields() {
        let mut fields = TaskFields::default();
        assert_eq!(TaskLine::written(&fields), None);
        fields.text = "  Call Sara\n about the trip ".into();
        assert_eq!(TaskLine::written(&fields).as_deref(), Some("- [ ] Call Sara about the trip"));
        fields.priority = Some("⏫".into());
        fields.created = Some("2026-11-11".into());
        fields.scheduled = Some("2026-11-14".into());
        fields.recurring = Some("every week".into());
        assert_eq!(
            TaskLine::written(&fields).as_deref(),
            Some("- [ ] Call Sara about the trip ⏫ 🔁 every week ➕ 2026-11-11 ⏳ 2026-11-14")
        );
        // What it writes reads back as the same fields.
        let read = TaskLine::fields(&TaskLine::written(&fields).unwrap()).unwrap();
        assert_eq!(read.text, "Call Sara about the trip");
        assert_eq!(read.created.as_deref(), Some("2026-11-11"));
        assert_eq!(read.scheduled.as_deref(), Some("2026-11-14"));
        fields.status = '/';
        assert!(TaskLine::written(&fields).unwrap().starts_with("- [/] Call"));
    }

    #[test]
    fn the_created_date_can_be_changed() {
        let raw = "- [ ] Pay rent ➕ 2026-11-01 📅 2026-11-05";
        let mut fields = TaskLine::fields(raw).unwrap();
        assert_eq!(fields.created.as_deref(), Some("2026-11-01"));
        fields.created = Some("2026-10-28".into());
        assert_eq!(TaskLine::edited(raw, &fields).as_deref(), Some("- [ ] Pay rent ➕ 2026-10-28 📅 2026-11-05"));
        fields.created = None;
        assert_eq!(TaskLine::edited(raw, &fields).as_deref(), Some("- [ ] Pay rent 📅 2026-11-05"));
    }

    #[test]
    fn a_field_cleared_leaves_no_emoji() {
        let mut fields = TaskLine::fields("> - [ ] Pay 📅 2026-10-30").unwrap();
        fields.due = None;
        fields.text = "Pay the rent".into();
        assert_eq!(TaskLine::edited("> - [ ] Pay 📅 2026-10-30", &fields).as_deref(), Some("> - [ ] Pay the rent"));
    }

    #[test]
    fn a_priority_takes_no_value_and_a_date_only_a_date() {
        let urgent = "- [ ] 🔺 urgent thing";
        let fields = TaskLine::fields(urgent).unwrap();
        assert_eq!(fields.priority, None);
        assert_eq!(fields.text, "🔺 urgent thing");
        assert_eq!(TaskLine::edited(urgent, &fields).as_deref(), Some(urgent));
        let (text, meta) = TaskMetadata::split("Call 📅 tomorrow morning ⏫");
        assert_eq!(text, "Call 📅 tomorrow morning");
        assert_eq!(meta, [Meta::new("⏫", "")]);
        assert_eq!(TaskMetadata::split("Gym 🔁 every week").1, [Meta::new("🔁", "every week")]);
    }

    #[test]
    fn two_fields_of_one_kind_drop_nothing() {
        for raw in ["- [ ] Move 📅 2026-10-25 then 📅 2026-10-26", "- [ ] Run 🔁 every day or 🔁 every week", "- [ ] Pick 🔼 ⏫"]
        {
            let fields = TaskLine::fields(raw).unwrap();
            assert_eq!(TaskLine::edited(raw, &fields).as_deref(), Some(raw));
        }
    }

    #[test]
    fn on_completion_is_a_field() {
        let raw = "- [ ] Bins 🔁 every day 🏁 delete 📅 2026-10-25";
        let fields = TaskLine::fields(raw).unwrap();
        assert_eq!(fields.text, "Bins");
        assert_eq!(fields.recurring.as_deref(), Some("every day"));
        assert_eq!(fields.due.as_deref(), Some("2026-10-25"));
        assert_eq!(fields.other, [Meta::new("🏁", "delete")]);
        assert_eq!(TaskLine::edited(raw, &fields).as_deref(), Some(raw));
    }

    #[test]
    fn the_reason_is_a_field_after_the_text() {
        let task = TaskLine::parse("- [-] Deploy [reason:: no budget] ➕ 2025-05-17 ❌ 2025-11-16", 0, "").unwrap();
        assert_eq!((task.text.as_str(), task.reason.as_deref()), ("Deploy", Some("no budget")));
        assert_eq!((task.created.as_deref(), task.cancelled.as_deref()), (Some("2025-05-17"), Some("2025-11-16")));
        let linked = TaskLine::parse("- [r] Ship [reason:: waiting on [[Amir]]] 📅 2026-11-02 ^imp", 0, "").unwrap();
        assert_eq!(
            (linked.text.as_str(), linked.reason.as_deref(), linked.due.as_deref()),
            ("Ship", Some("waiting on [[Amir]]"), Some("2026-11-02"))
        );
        let middle = TaskLine::parse("- [ ] Call [Reason ::busy] the bank", 0, "").unwrap();
        assert_eq!((middle.text.as_str(), middle.reason.as_deref()), ("Call the bank", Some("busy")));
        // Only the first is the reason; one that never closes is text.
        assert_eq!(TaskReason::take("a [reason:: one] b [reason:: two]"), ("a b [reason:: two]".into(), Some("one".into())));
        assert_eq!(TaskReason::take("a [reason:: open"), ("a [reason:: open".into(), None));
        assert_eq!(TaskReason::take("a [reason::] b"), ("a b".into(), None));
    }

    #[test]
    fn the_reason_is_written_before_the_signifiers() {
        let raw = "- [ ] T 📅 2026-11-02 ^b";
        let mut fields = TaskLine::fields(raw).unwrap();
        fields.reason = Some("a ] b".into());
        let with = TaskLine::edited(raw, &fields).unwrap();
        assert_eq!(with, "- [ ] T [reason:: a ) b] 📅 2026-11-02 ^b");
        let mut back = TaskLine::fields(&with).unwrap();
        assert_eq!(back.reason.as_deref(), Some("a ) b"));
        back.reason = Some("  ".into());
        assert_eq!(TaskLine::edited(&with, &back).as_deref(), Some(raw));
    }

    #[test]
    fn cancelling_with_a_reason_and_opening_again() {
        let cancelled = TaskLine::with_status("- [ ] Write ⏳ 2026-10-04", '-', Some("no\n time"), "2026-10-28").unwrap();
        assert_eq!(cancelled, ["- [-] Write [reason:: no time] ⏳ 2026-10-04 ❌ 2026-10-28"]);
        assert_eq!(toggled(&cancelled[0], "2026-10-29"), ["- [ ] Write ⏳ 2026-10-04"]);
        // A new status without a reason leaves the old one behind.
        assert_eq!(TaskLine::with_status(&cancelled[0], '/', None, "2026-10-29").unwrap(), ["- [/] Write ⏳ 2026-10-04"]);
        // The same status: only the reason changes, or nothing does.
        assert_eq!(
            TaskLine::with_status(&cancelled[0], '-', Some("later"), "2026-10-29").unwrap(),
            ["- [-] Write [reason:: later] ⏳ 2026-10-04 ❌ 2026-10-28"]
        );
        assert_eq!(TaskLine::with_status(&cancelled[0], '-', None, "2026-10-29"), None);
        assert_eq!(TaskLine::with_status("- [ ] W", 'x', None, "2026-10-29").unwrap(), ["- [x] W ✅ 2026-10-29"]);
        assert_eq!(TaskLine::with_status("- [x] W ✅ 2026-10-20", 'X', None, "2026-10-29").unwrap(), ["- [X] W ✅ 2026-10-20"]);
    }

    #[test]
    fn a_repeat_ticked_leaves_its_reason_behind() {
        assert_eq!(
            toggled("- [/] Water [reason:: away] 🔁 every week 📅 2026-10-25", "2026-10-25"),
            ["- [ ] Water 🔁 every week 📅 2026-11-01", "- [x] Water 🔁 every week 📅 2026-10-25 ✅ 2026-10-25"]
        );
    }

    #[test]
    fn inline_fields_are_read_by_key() {
        let task =
            TaskLine::parse("- [w] Ship [reason:: staging first] [waiting:: [[Alireza]]] [epic:: [[Bayat]]] ⏳ 2026-12-02", 0, "").unwrap();
        assert_eq!(task.text, "Ship");
        assert_eq!(task.reason.as_deref(), Some("staging first"));
        assert_eq!(task.waiting.as_deref(), Some("[[Alireza]]"));
        assert_eq!(task.epic.as_deref(), Some("[[Bayat]]"));
        assert_eq!(task.scheduled.as_deref(), Some("2026-12-02"));
        let twice = TaskLine::parse("- [ ] A [waiting:: x] B [waiting:: y]", 0, "").unwrap();
        assert_eq!((twice.text.as_str(), twice.waiting.as_deref()), ("A B [waiting:: y]", Some("x")));
        // Read in any order and any case; any other key stays text.
        let (text, fields) = InlineFields::take("T [Epic:: E] [due:: soon] [WAITING :: Sara]");
        assert_eq!(text, "T [due:: soon]");
        assert_eq!(fields, InlineFields { reason: None, waiting: Some("Sara".into()), epic: Some("E".into()) });
    }

    #[test]
    fn inline_fields_are_written_in_order() {
        let raw = "- [ ] T [epic:: [[Old]]] 📅 2026-12-05";
        let mut fields = TaskLine::fields(raw).unwrap();
        fields.waiting = Some("Arian".into());
        fields.epic = Some("[[E]]".into());
        assert_eq!(TaskLine::edited(raw, &fields).as_deref(), Some("- [ ] T [waiting:: Arian] [epic:: [[E]]] 📅 2026-12-05"));
        fields.reason = Some("first".into());
        assert_eq!(
            TaskLine::edited(raw, &fields).as_deref(),
            Some("- [ ] T [reason:: first] [waiting:: Arian] [epic:: [[E]]] 📅 2026-12-05")
        );
        // The value rules of the reason: a bracket that does not balance is made round.
        fields.waiting = Some("a ] b".into());
        fields.reason = None;
        assert!(TaskLine::edited(raw, &fields).unwrap().contains("[waiting:: a ) b]"));
    }

    #[test]
    fn a_write_of_a_field_round_trips_past_a_second_field_with_its_key() {
        // A later field with a key is text when read, so a write takes it
        // out: else it comes first and is read back as the value.
        let raw = "- [ ] A [waiting:: x] B [waiting:: y]";
        let mut fields = TaskLine::fields(raw).unwrap();
        fields.waiting = Some("Arian".into());
        let edited = TaskLine::edited(raw, &fields).unwrap();
        assert_eq!(edited, "- [ ] A B [waiting:: Arian]");
        assert_eq!(TaskLine::parse(&edited, 0, "").unwrap().waiting.as_deref(), Some("Arian"));
        let epics = "- [ ] T [epic:: [[Old]]] U [epic:: [[Other]]]";
        let mut epic = TaskLine::fields(epics).unwrap();
        epic.epic = Some("[[E]]".into());
        assert_eq!(TaskLine::parse(&TaskLine::edited(epics, &epic).unwrap(), 0, "").unwrap().epic.as_deref(), Some("[[E]]"));
        // A field cleared takes its later copies with it, or the next one
        // would be read back as the value.
        epic.epic = None;
        let cleared = TaskLine::edited(epics, &epic).unwrap();
        assert_eq!(cleared, "- [ ] T U");
        assert_eq!(TaskLine::parse(&cleared, 0, "").unwrap().epic, None);
        // A write of another field keeps the value read.
        let mut due = TaskLine::fields(raw).unwrap();
        due.due = Some("2026-12-05".into());
        assert_eq!(TaskLine::edited(raw, &due).as_deref(), Some("- [ ] A B [waiting:: x] 📅 2026-12-05"));
        // A status change takes every waiting and reason field out.
        assert_eq!(toggled(raw, "2026-12-01"), ["- [x] A B ✅ 2026-12-01"]);
        assert_eq!(TaskLine::with_status(raw, '/', None, "2026-12-01").unwrap(), ["- [/] A B"]);
        assert_eq!(
            TaskLine::with_status("- [ ] A [reason:: r] [reason:: s] [epic:: E]", '-', None, "2026-12-01").unwrap(),
            ["- [-] A [epic:: E] ❌ 2026-12-01"]
        );
    }

    #[test]
    fn a_status_change_drops_waiting_but_keeps_the_epic() {
        let raw = "- [w] T [waiting:: Arian] [epic:: [[E]]] ⏳ 2026-11-20";
        assert_eq!(TaskLine::with_status(raw, '/', None, "2026-12-01").unwrap(), ["- [/] T [epic:: [[E]]] ⏳ 2026-11-20"]);
        assert_eq!(toggled(raw, "2026-12-01"), ["- [x] T [epic:: [[E]]] ⏳ 2026-11-20 ✅ 2026-12-01"]);
        // A change that gives one keeps it; to the same status only it changes.
        assert_eq!(TaskLine::with_status_waiting("- [ ] T", '/', None, Some("Sara"), "2026-12-01").unwrap(), ["- [/] T [waiting:: Sara]"]);
        assert_eq!(
            TaskLine::with_status_waiting(raw, 'w', None, Some("Sara"), "2026-12-01").unwrap(),
            ["- [w] T [waiting:: Sara] [epic:: [[E]]] ⏳ 2026-11-20"]
        );
        assert_eq!(TaskLine::with_status_waiting(raw, 'w', None, Some("Arian"), "2026-12-01"), None);
        // The next occurrence of a repeating task keeps its epic.
        assert_eq!(
            toggled("- [ ] Pay [waiting:: Bank] [epic:: E] 🔁 every month 📅 2026-12-01", "2026-12-01"),
            ["- [ ] Pay [epic:: E] 🔁 every month 📅 2027-01-01", "- [x] Pay [epic:: E] 🔁 every month 📅 2026-12-01 ✅ 2026-12-01",]
        );
    }

    #[test]
    fn a_long_prefix_still_gives_an_id() {
        let properties = |value: &str| vec![("prefix".to_string(), vec![value.to_string()])];
        // A long prefix is cut, so the ID it gives is still read as one, and
        // the signifiers written before it stay signifiers.
        let long = TaskIds::prefix(&properties("Hatchup Pathinnova Staff Panel Release")).unwrap();
        assert_eq!(long, "hatchuppathinnovastaffpa");
        let drawn = TaskIds::draw(Some(&long), |_| false, crate::RandomNote::number);
        let raw = "- [ ] Pay ⏫ 🔁 every month ⏳ 2026-12-01";
        let mut fields = TaskLine::fields(raw).unwrap();
        fields.other.push(Meta::new("🆔", &drawn));
        let task = TaskLine::parse(&TaskLine::edited(raw, &fields).unwrap(), 0, "").unwrap();
        assert_eq!(task.id.as_deref(), Some(drawn.as_str()));
        assert_eq!((task.text.as_str(), task.priority.as_deref(), task.recurring.as_deref()), ("Pay", Some("⏫"), Some("every month")));
    }

    #[test]
    fn a_new_id_takes_the_notes_prefix() {
        let properties = |value: &str| vec![("prefix".to_string(), vec![value.to_string()])];
        assert_eq!(TaskIds::prefix(&properties("HU!")).as_deref(), Some("hu"));
        assert_eq!(TaskIds::prefix(&properties("!!")), None);
        assert_eq!(TaskIds::prefix(&[]), None);
        let id = Regex::new("^hu-[23456789abcdefghjkmnpqrstuvwxyz]{4}$").unwrap();
        let random = || crate::RandomNote::number;
        let six = Regex::new("^[23456789abcdefghjkmnpqrstuvwxyz]{6}$").unwrap();
        for _ in 0..50 {
            let drawn = TaskIds::draw(TaskIds::prefix(&properties("HU!")).as_deref(), |_| false, random());
            assert!(id.is_match(&drawn), "{drawn}");
            let bare = TaskIds::draw(None, |_| false, random());
            assert!(six.is_match(&bare), "{bare}");
        }
        // A draw the vault has is drawn again.
        let mut draws = [0, 0, 0, 0, 1, 1, 1, 1].into_iter();
        assert_eq!(TaskIds::draw(Some("hu"), |id| id == "hu-2222", |_| draws.next().unwrap()), "hu-3333");
        assert!(TaskIds::is_id("a_b-9") && !TaskIds::is_id("a b") && !TaskIds::is_id(""));
        assert_eq!(TaskIds::list(" a1, ,zz ,"), ["a1", "zz"]);
    }

    #[test]
    fn a_repeating_task_keeps_its_id_on_the_open_occurrence() {
        assert_eq!(
            toggled("- [ ] Pay 🔁 every month ⛔ a1 🆔 hu-k3f9 ⏳ 2026-12-01", "2026-12-01"),
            ["- [ ] Pay 🔁 every month ⛔ a1 🆔 hu-k3f9 ⏳ 2027-01-01", "- [x] Pay 🔁 every month ⏳ 2026-12-01 ✅ 2026-12-01",]
        );
        let task = TaskLine::parse("- [ ] Pay 🔁 every month ⛔ a1, b_2 🆔 hu-k3f9 ⏳ 2026-12-01", 0, "").unwrap();
        assert_eq!((task.id.as_deref(), task.depends_on.clone()), (Some("hu-k3f9"), vec!["a1".to_string(), "b_2".to_string()]));
        assert_eq!(TaskLine::parse("- [ ] T 🆔 a.b", 0, "").unwrap().id, None);
    }

    #[test]
    fn a_dependency_is_added_once_and_taken_away() {
        assert_eq!(TaskLine::with_dependency("- [ ] B 📅 2026-12-05", "a1").as_deref(), Some("- [ ] B ⛔ a1 📅 2026-12-05"));
        assert_eq!(TaskLine::with_dependency("- [ ] B ⛔ x9 📅 2026-12-05", "a1").as_deref(), Some("- [ ] B ⛔ x9,a1 📅 2026-12-05"));
        assert_eq!(TaskLine::with_dependency("- [ ] B ⛔ x9, a1", "a1"), None);
        assert_eq!(TaskLine::without_dependency("- [ ] B ⛔ x9, a1", "a1").as_deref(), Some("- [ ] B ⛔ x9"));
        assert_eq!(TaskLine::without_dependency("- [ ] B ⛔ a1 📅 2026-12-05", "a1").as_deref(), Some("- [ ] B 📅 2026-12-05"));
        assert_eq!(TaskLine::without_dependency("- [ ] B ⛔ a1", "zz"), None);
        assert_eq!(TaskLine::with_id("- [ ] A ⏳ 2026-12-02", "hu-k3f9").as_deref(), Some("- [ ] A 🆔 hu-k3f9 ⏳ 2026-12-02"));
        assert_eq!(TaskLine::with_id("- [ ] A 🆔 a1", "b2"), None);
    }

    #[test]
    fn locate_follows_a_moved_task() {
        let lines = ["# T", "- [ ] One", "- [ ] Two"];
        assert_eq!(TaskLine::locate(&lines, 2, "Two"), Some(2));
        assert_eq!(TaskLine::locate(&lines, 0, "Two"), Some(2));
        assert_eq!(TaskLine::locate(&lines, 1, "Three"), None);
    }
}
