//! Trackers: one tap that writes a line in a note (`docs/specs/trackers.md`).
//! A `[trackers.<id>]` section names the note that keeps a log and how a
//! day's line of it looks; the day is written, and read back, by that line.

use std::fmt;

use chrono::{Datelike, Weekday};

use crate::note_lines;
use crate::notification_rules::{is_id, is_note_path, one_line, weekday};
use crate::periodic_notes::Clock;
use crate::{ConfigFile, Day, FrontMatter, MomentFormat, NoteParser, Value};

/// The section every tracker is under, with its id after the dot.
pub const SECTION: &str = "trackers";
const DATE: &str = "{date:";
const VALUE: &str = "{value}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerKind {
    Check,
    Number,
    Text,
}

impl TrackerKind {
    pub fn name(self) -> &'static str {
        match self {
            TrackerKind::Check => "check",
            TrackerKind::Number => "number",
            TrackerKind::Text => "text",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracker {
    pub id: String,
    pub name: String,
    pub note: String,
    pub heading: Option<String>,
    pub kind: TrackerKind,
    pub unit: Option<String>,
    pub options: Vec<String>,
    pub days: Option<Vec<Weekday>>,
    pub order: i64,
    /// The template of a day's line.
    pub line: String,
}

/// Why a day was not logged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerFailure {
    NotANumber(String),
    NotAValue,
    NoNote(String),
    NoHeading(String, String),
    NoTable(String),
    /// The line would be code, which nothing reads.
    InCode(String),
}

impl fmt::Display for TrackerFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrackerFailure::NotANumber(value) => write!(f, "“{value}” is not a number of 0 or more"),
            TrackerFailure::NotAValue => write!(f, "The value is empty, or does not fit on the line"),
            TrackerFailure::NoNote(note) => write!(f, "No note {note}"),
            TrackerFailure::NoHeading(heading, note) => write!(f, "No heading {heading} in {note}"),
            TrackerFailure::NoTable(place) => write!(f, "No table under {place}"),
            TrackerFailure::InCode(note) => write!(f, "A code block in {note} is not closed"),
        }
    }
}

/// The template cut at its two fields.
struct Shape<'a> {
    before: &'a str,
    format: &'a str,
    /// The text between the date and the value, or all that follows the date.
    between: &'a str,
    /// The text after `{value}`; None when there is no value.
    after: Option<&'a str>,
}

/// A day's line in a note.
struct Found {
    line: usize,
    /// Where its value is in the line, in bytes.
    at: std::ops::Range<usize>,
}

impl Tracker {
    /// The trackers [file] sets, by their order, then as it writes them.
    pub fn all(file: &ConfigFile) -> Vec<Tracker> {
        let mut ids: Vec<String> = Vec::new();
        for (key, _) in file.keys() {
            if let Some((id, _)) = tracker_key(&key)
                && !ids.iter().any(|known| known == id)
            {
                ids.push(id.to_string());
            }
        }
        let mut all: Vec<Tracker> = ids.into_iter().filter_map(|id| Self::read(file, id)).collect();
        all.sort_by_key(|tracker| tracker.order);
        all
    }

    fn read(file: &ConfigFile, id: String) -> Option<Tracker> {
        let path = |name: &str| format!("{SECTION}.{id}.{name}");
        // A key of the wrong kind, or of more than one line, is no tracker.
        let text = |name: &str| -> Option<Option<String>> {
            match file.get(&path(name)) {
                None => Some(None),
                Some(Value::String(text)) if one_line(&text) => Some(Some(text).filter(|t| !t.trim().is_empty())),
                Some(_) => None,
            }
        };
        let kind = match text("kind")??.as_str() {
            "check" => TrackerKind::Check,
            "number" => TrackerKind::Number,
            "text" => TrackerKind::Text,
            _ => return None,
        };
        let days = match file.get(&path("days")) {
            None => None,
            Some(Value::Strings(words)) => {
                let days: Vec<Weekday> = words.iter().map(|word| weekday(word)).collect::<Option<_>>()?;
                Some(days).filter(|days| !days.is_empty()).map(Some)?
            }
            Some(_) => return None,
        };
        let options = match file.get(&path("options")) {
            None => Vec::new(),
            Some(Value::Strings(options)) if options.iter().all(|o| one_line(o)) => options,
            Some(_) => return None,
        };
        let order = match file.get(&path("order")) {
            None => 0,
            Some(_) => file.int(&path("order"))?,
        };
        let line = text("line")??;
        shape(&line).filter(|shape| fits(shape, &line, kind))?;
        Some(Tracker {
            name: text("name")?.unwrap_or_else(|| id.clone()),
            note: text("note")?.filter(|note| is_note_path(note))?.trim().to_string(),
            heading: text("heading")?.map(|heading| heading.trim().to_string()),
            unit: text("unit")?,
            id,
            kind,
            options,
            days,
            order,
            line,
        })
    }

    /// Whether the tracker is asked for on [day].
    pub fn asks_on(&self, day: Day) -> bool {
        self.days.as_ref().is_none_or(|days| days.contains(&day.date().weekday()))
    }

    /// The value [text], the note's, has for [day]: a number as it is
    /// written, with a `.`; an empty text for a check that is there.
    pub fn value(&self, text: &str, day: Day) -> Option<String> {
        let lines: Vec<&str> = text.split('\n').collect();
        let section = self.section(text, &lines).ok()?;
        let found = self.find(&lines, &section, day)?;
        let value = &lines[found.line][found.at];
        Some(if self.kind == TrackerKind::Number { value.replace(',', ".") } else { value.to_string() })
    }

    /// The days with an entry among the [count] that end on [last], oldest first.
    pub fn entries(&self, text: &str, last: Day, count: i64) -> Vec<(Day, String)> {
        let lines: Vec<&str> = text.split('\n').collect();
        let Ok(section) = self.section(text, &lines) else { return Vec::new() };
        let days = (0..count.max(0)).rev().map(|back| last.adding_days(-back));
        days.filter_map(|day| {
            let found = self.find(&lines, &section, day)?;
            let value = &lines[found.line][found.at];
            Some((day, if self.kind == TrackerKind::Number { value.replace(',', ".") } else { value.to_string() }))
        })
        .collect()
    }

    /// [typed] as it is written: a number in ASCII digits with a `.`.
    pub fn cleaned(&self, typed: &str) -> Result<String, TrackerFailure> {
        let typed = typed.trim();
        match self.kind {
            TrackerKind::Check => Ok(String::new()),
            TrackerKind::Number => {
                let number: String = typed.chars().map(ascii).collect();
                if number_in(&number) == Some(0..number.len()) { Ok(number) } else { Err(TrackerFailure::NotANumber(typed.to_string())) }
            }
            TrackerKind::Text if typed.is_empty() || !one_line(typed) || (self.is_row() && typed.contains('|')) => {
                Err(TrackerFailure::NotAValue)
            }
            TrackerKind::Text => Ok(typed.to_string()),
        }
    }

    /// [text], the note's, with [typed] logged on [day].
    pub fn logged(&self, text: &str, day: Day, typed: &str) -> Result<String, TrackerFailure> {
        let value = self.cleaned(typed)?;
        let lines: Vec<&str> = text.split('\n').collect();
        let (from, to) = self.bounds(text, &lines)?;
        let section = self.section(text, &lines)?;
        if let Some(found) = self.find(&lines, &section, day) {
            let old = lines[found.line];
            if old[found.at.clone()] == value {
                return Ok(text.to_string());
            }
            let new = format!("{}{value}{}", &old[..found.at.start], &old[found.at.end..]);
            return Ok(with_line(lines, found.line, &new));
        }
        let empty = self.of_day(&lines, &section, day).next();
        if let Some((line, at)) = empty {
            let new = self.filled(lines[line], at, day, &value);
            return Ok(with_line(lines, line, &new));
        }
        let line = self.written(day, &value);
        let crlf = text.contains("\r\n");
        let end = if crlf { "\r" } else { "" };
        let mut out: Vec<String> = lines.iter().map(ToString::to_string).collect();
        let last = if self.is_row() {
            let place = || self.heading.clone().unwrap_or_else(|| crate::Vault::title(&self.note));
            Some(section.iter().copied().rfind(|at| lines[*at].trim().starts_with('|')).ok_or_else(|| TrackerFailure::NoTable(place()))?)
        } else {
            let fenced = note_lines::fenced(&lines, FrontMatter::parse(&crate::text::lines(text)).line_count);
            section.iter().copied().rfind(|at| is_item(lines[*at])).map(|at| note_lines::end_of_item(&lines, at, to, &fenced))
        };
        if let Some(last) = last {
            // The last line of a file with no newline at its end gets one.
            if last + 1 == out.len() && crlf {
                out[last].push('\r');
                out.push(line);
            } else {
                out.insert(last + 1, line + end);
            }
            return self.read_back(out.join("\n"), day);
        }
        // No list yet: at the section's end, after one blank line.
        let from = (from..to).rev().find(|at| !lines[*at].trim().is_empty()).map_or(from, |at| at + 1);
        let mut rest: Vec<String> = out.split_off(from);
        while rest.first().is_some_and(|line| line.trim().is_empty()) {
            rest.remove(0);
        }
        if from > 0 {
            if from == lines.len() && crlf {
                out[from - 1].push('\r');
            }
            out.push(end.to_string());
        }
        out.push(line + end);
        if !rest.is_empty() {
            out.push(end.to_string());
        }
        out.extend(rest);
        let mut said = out.join("\n");
        if !said.ends_with('\n') {
            said.push('\n');
        }
        self.read_back(said, day)
    }

    /// [said], the note with a line added for [day]: refused when the day is
    /// not read back from it, as it would be written again at each log.
    fn read_back(&self, said: String, day: Day) -> Result<String, TrackerFailure> {
        if self.value(&said, day).is_some() { Ok(said) } else { Err(TrackerFailure::InCode(self.note.clone())) }
    }

    /// The template with [day] and [value] in it.
    fn written(&self, day: Day, value: &str) -> String {
        let Some(shape) = shape(&self.line) else { return String::new() };
        let date = written(shape.format, day);
        match shape.after {
            Some(after) => format!("{}{date}{}{value}{after}", shape.before, shape.between),
            None => format!("{}{date}{}", shape.before, shape.between),
        }
    }

    /// [raw], a line of [day] that has no value, with [value]: in the empty
    /// cell at [at] of a row, and any other line as the template writes it.
    fn filled(&self, raw: &str, at: std::ops::Range<usize>, day: Day, value: &str) -> String {
        let text = raw.trim_end();
        let end = &raw[text.len()..];
        if !self.is_row() {
            return format!("{}{}{end}", &raw[..raw.len() - raw.trim_start().len()], self.written(day, value));
        }
        if at.start < text.len() {
            return format!("{} {value} {}", raw[..at.start].trim_end(), &raw[at.start..]);
        }
        // A row cut short of the value's cell gets the cells up to it.
        let place = cells(&self.line).iter().position(|cell| &self.line[cell.clone()] == VALUE).unwrap_or(0);
        let missing = "  |".repeat(place.saturating_sub(cells(text).len()));
        format!("{text}{}{missing} {value} |{end}", if text.ends_with('|') { "" } else { " |" })
    }

    fn is_row(&self) -> bool {
        self.line.starts_with('|')
    }

    /// The first line of the tracker's section and the one after its last:
    /// under its heading, or the whole note after the front matter.
    fn bounds(&self, text: &str, lines: &[&str]) -> Result<(usize, usize), TrackerFailure> {
        let Some(named) = &self.heading else {
            return Ok((FrontMatter::parse(&crate::text::lines(text)).line_count, lines.len()));
        };
        let headings = NoteParser::parse(text).headings;
        let at = headings.iter().position(|heading| heading.text.trim() == named);
        let at = at.ok_or_else(|| TrackerFailure::NoHeading(named.clone(), self.note.clone()))?;
        let next = headings[at + 1..].iter().find(|heading| heading.level <= headings[at].level);
        Ok((headings[at].line + 1, next.map_or(lines.len(), |heading| heading.line)))
    }

    /// The numbers of the section's lines that are not fenced code.
    fn section(&self, text: &str, lines: &[&str]) -> Result<Vec<usize>, TrackerFailure> {
        let (from, to) = self.bounds(text, lines)?;
        let front = FrontMatter::parse(&crate::text::lines(text)).line_count;
        let fenced = note_lines::fenced(lines, front);
        Ok((from.max(front)..to).filter(|at| !fenced.contains(at)).collect())
    }

    /// The last line of [section] that is [day]'s and has an entry.
    fn find(&self, lines: &[&str], section: &[usize], day: Day) -> Option<Found> {
        self.of_day(lines, section, day).find_map(|(line, at)| {
            let at = match self.kind {
                TrackerKind::Number => {
                    let number = number_in(&lines[line][at.clone()])?;
                    at.start + number.start..at.start + number.end
                }
                TrackerKind::Text if at.is_empty() => return None,
                TrackerKind::Text | TrackerKind::Check => at,
            };
            Some(Found { line, at })
        })
    }

    /// The lines of [section] that are [day]'s, the last first, and where
    /// the value is in each: an empty place when it has none.
    fn of_day<'a>(
        &'a self,
        lines: &'a [&str],
        section: &'a [usize],
        day: Day,
    ) -> impl Iterator<Item = (usize, std::ops::Range<usize>)> + 'a {
        let shape = shape(&self.line).map(|shape| (written(shape.format, day), shape));
        section.iter().rev().filter_map(move |&line| {
            let (date, shape) = shape.as_ref()?;
            let raw = lines[line];
            Some((line, if self.is_row() { self.in_row(raw, date) } else { self.in_line(raw, shape, date) }?))
        })
    }

    fn in_row(&self, raw: &str, date: &str) -> Option<std::ops::Range<usize>> {
        let template = cells(&self.line);
        let row = cells(raw.trim_end());
        let place = template.iter().position(|cell| self.line[cell.clone()].starts_with(DATE))?;
        if row.get(place).is_none_or(|cell| raw[cell.clone()] != *date) {
            return None;
        }
        match template.iter().position(|cell| &self.line[cell.clone()] == VALUE) {
            Some(value) if value < row.len() => row.get(value).cloned(),
            _ => Some(raw.trim_end().len()..raw.trim_end().len()),
        }
    }

    fn in_line(&self, raw: &str, shape: &Shape, date: &str) -> Option<std::ops::Range<usize>> {
        let start = raw.len() - raw.trim_start().len();
        let end = raw.trim_end().len();
        let head = format!("{}{date}{}", shape.before, shape.between);
        let rest = raw.get(start..end)?.strip_prefix(head.trim())?;
        if self.kind == TrackerKind::Check {
            return rest.chars().next().is_none_or(|c| !c.is_alphanumeric()).then_some(end..end);
        }
        let from = end - rest.trim_start().len();
        let after = shape.after.unwrap_or_default().trim();
        let value = &raw[from..end];
        let value = if after.is_empty() { value } else { value.strip_suffix(after).unwrap_or(value) };
        Some(from..from + value.trim_end().len())
    }
}

/// The id and the key's name in `trackers.<id>.<name>`.
pub fn tracker_key(key: &str) -> Option<(&str, &str)> {
    let (id, name) = key.strip_prefix(SECTION)?.strip_prefix('.')?.rsplit_once('.')?;
    is_id(id).then_some((id, name))
}

fn shape(line: &str) -> Option<Shape<'_>> {
    let (before, rest) = line.split_once(DATE)?;
    let (format, rest) = rest.split_once('}')?;
    if format.is_empty() || rest.contains(DATE) || before.contains(VALUE) {
        return None;
    }
    let (between, after) = match rest.split_once(VALUE) {
        Some((_, after)) if after.contains(VALUE) => return None,
        Some((between, after)) => (between, Some(after)),
        None => (rest, None),
    };
    Some(Shape { before, format, between, after })
}

/// Whether [shape], of the template [line], can be read back for [kind].
fn fits(shape: &Shape, line: &str, kind: TrackerKind) -> bool {
    if (kind == TrackerKind::Check) != shape.after.is_none() || (shape.after.is_some() && shape.between.trim().is_empty()) {
        return false;
    }
    if !line.starts_with('|') {
        return true;
    }
    let cells: Vec<&str> = cells(line).into_iter().map(|cell| &line[cell]).collect();
    let date = format!("{DATE}{}}}", shape.format);
    cells.contains(&date.as_str()) && (kind == TrackerKind::Check || cells.contains(&VALUE))
}

fn written(format: &str, day: Day) -> String {
    MomentFormat::format(format, day, Clock::new(0, 0, 0))
}

/// Where each cell of [row] is, trimmed; none for a line that is no row.
fn cells(row: &str) -> Vec<std::ops::Range<usize>> {
    let from = row.len() - row.trim_start().len();
    if !row[from..].starts_with('|') {
        return Vec::new();
    }
    let mut bars: Vec<usize> = row.match_indices('|').map(|(at, _)| at).filter(|at| !row[..*at].ends_with('\\')).collect();
    if bars.last().is_none_or(|last| !row[last + 1..].trim().is_empty()) {
        bars.push(row.len());
    }
    bars.windows(2)
        .map(|pair| {
            let cell = &row[pair[0] + 1..pair[1]];
            let start = pair[0] + 1 + (cell.len() - cell.trim_start().len());
            start..start + cell.trim().len()
        })
        .collect()
}

/// Where the first number of [text] is: digits with one `.` or `,` in them.
fn number_in(text: &str) -> Option<std::ops::Range<usize>> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let digits = |from: usize| from + text[from..].find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len() - from);
    let whole = digits(start);
    let point = text[whole..].starts_with(['.', ',']) && text[whole + 1..].starts_with(|c: char| c.is_ascii_digit());
    Some(start..if point { digits(whole + 1) } else { whole })
}

/// A Persian or Arabic digit or decimal point as the ASCII one.
fn ascii(c: char) -> char {
    match c {
        '۰'..='۹' => char::from(b'0' + u8::try_from(u32::from(c) - u32::from('۰')).unwrap_or(0)),
        '٠'..='٩' => char::from(b'0' + u8::try_from(u32::from(c) - u32::from('٠')).unwrap_or(0)),
        ',' | '٫' => '.',
        _ => c,
    }
}

fn is_item(line: &str) -> bool {
    let line = line.trim_start();
    let mark = line.trim_start_matches(|c: char| c.is_ascii_digit());
    ["- ", "* ", "+ "].iter().any(|mark| line.starts_with(mark))
        || (mark.len() < line.len() && (mark.starts_with(". ") || mark.starts_with(") ")))
}

/// [lines] as one text, with [new] in the place of the line [at].
fn with_line<'a>(mut lines: Vec<&'a str>, at: usize, new: &'a str) -> String {
    lines[at] = new;
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: &str = r#"
[trackers.weight]
name = "Weight"
note = "Diet/Weight.md"
heading = "Alex"
kind = "number"
unit = "Kg"
line = "- {date:D MMM YYYY}: {value} Kg"
days = ["wed"]

[trackers.exercise]
name = "Exercise"
note = "Exercise/Exercise Log.md"
heading = "Log"
kind = "text"
options = ["A", "B", "C", "Walk"]
line = "| {date:YYYY-MM-DD} | {value} | yes | | |"

[trackers.prayer]
name = "Prayer"
note = "Religious/Prayer Log.md"
kind = "check"
line = "- {date:YYYY-MM-DD}"
"#;
    const WEIGHT: &str = "## Sara\n\n- 4 Jun 2025: 60.00 Kg\n\n## Alex\n\n- 21 Oct 2026: 80.50 Kg (start)\n- 22 Oct 2026: 79.40 Kg\n";
    const EXERCISE: &str = "## Log\n\n| Date | Session | Alex | Sara | Notes |\n| --- | --- | --- | --- | --- |\n| 2026-12-26 | A 30/30 | yes | no | late start |\n";

    fn all() -> Vec<Tracker> {
        Tracker::all(&ConfigFile::new(SETTINGS))
    }

    fn tracker(id: &str) -> Tracker {
        all().into_iter().find(|tracker| tracker.id == id).unwrap()
    }

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    #[test]
    fn a_tracker_is_read_from_its_section() {
        assert_eq!(all().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Weight", "Exercise", "Prayer"]);
        for (from, to) in [
            ("line = \"- {date:D MMM YYYY}: {value} Kg\"\n", ""),
            ("kind = \"number\"", "kind = \"mood\""),
            ("Diet/Weight.md", "../x.md"),
            ("kind = \"number\"", "kind = \"check\""),
            ("- {date:D MMM YYYY}: {value} Kg", "- {value}"),
        ] {
            let left = Tracker::all(&ConfigFile::new(SETTINGS.replacen(from, to, 1)));
            assert_eq!(left.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["exercise", "prayer"], "{to}");
        }
        let moved = Tracker::all(&ConfigFile::new(SETTINGS.replace("name = \"Prayer\"", "name = \"Prayer\"\norder = -1")));
        assert_eq!(moved[0].id, "prayer");
    }

    #[test]
    fn a_line_is_read_back() {
        let weight = tracker("weight");
        assert_eq!(weight.value(WEIGHT, day("2026-10-21")).as_deref(), Some("80.50"));
        assert_eq!(weight.value(WEIGHT, day("2026-10-22")).as_deref(), Some("79.40"));
        assert_eq!(weight.value(WEIGHT, day("2025-06-04")), None);
        let entries = weight.entries(WEIGHT, day("2026-10-23"), 3);
        assert_eq!(entries, [(day("2026-10-21"), "80.50".to_string()), (day("2026-10-22"), "79.40".to_string())]);
    }

    #[test]
    fn a_row_is_read_by_its_cells() {
        let padded = EXERCISE.replace("| 2026-12-26 | A 30/30 |", "|  2026-12-26  |   A 30/30   |");
        for note in [EXERCISE, padded.as_str()] {
            assert_eq!(tracker("exercise").value(note, day("2026-12-26")).as_deref(), Some("A 30/30"));
        }
    }

    #[test]
    fn the_first_number_counts() {
        let note = "## Alex\n\n- 30 May 2025: 70.70 Kg / 72.35 Kg (two)\n- 31 May 2025: none\n";
        assert_eq!(tracker("weight").value(note, day("2025-05-30")).as_deref(), Some("70.70"));
        assert_eq!(tracker("weight").value(note, day("2025-05-31")), None);
    }

    #[test]
    fn a_line_goes_after_the_last_item() {
        let weight = tracker("weight");
        let said = weight.logged(WEIGHT, day("2026-12-30"), "78.8").unwrap();
        assert_eq!(said, format!("{WEIGHT}- 30 Dec 2026: 78.8 Kg\n"));
        let windows = WEIGHT.replace('\n', "\r\n");
        assert_eq!(weight.logged(&windows, day("2026-12-30"), "78.8").unwrap(), format!("{windows}- 30 Dec 2026: 78.8 Kg\r\n"));
        let above = format!("{WEIGHT}\n## After\n\n- x\n");
        let said = weight.logged(&above, day("2026-12-30"), "78.8").unwrap();
        assert_eq!(said, format!("{WEIGHT}- 30 Dec 2026: 78.8 Kg\n\n## After\n\n- x\n"));
    }

    #[test]
    fn a_row_goes_after_the_last_row() {
        let said = tracker("exercise").logged(EXERCISE, day("2026-12-27"), "Walk").unwrap();
        assert_eq!(said, format!("{EXERCISE}| 2026-12-27 | Walk | yes | | |\n"));
    }

    #[test]
    fn a_day_is_written_once() {
        let said = tracker("weight").logged(WEIGHT, day("2026-10-21"), "79").unwrap();
        assert_eq!(said, WEIGHT.replace("80.50 Kg (start)", "79 Kg (start)"));
        let said = tracker("exercise").logged(EXERCISE, day("2026-12-26"), "B").unwrap();
        assert_eq!(said, EXERCISE.replace("A 30/30", "B"));
        assert_eq!(tracker("weight").logged(WEIGHT, day("2026-10-21"), "80.50").unwrap(), WEIGHT);
    }

    #[test]
    fn digits_of_any_keyboard() {
        let weight = tracker("weight");
        for typed in ["۷۸٫۸", "78,8", " 78.8 "] {
            assert_eq!(weight.cleaned(typed).as_deref(), Ok("78.8"));
        }
        for typed in ["about 78", "", "-3", "78.8.1"] {
            assert!(weight.cleaned(typed).is_err(), "{typed}");
        }
        assert!(tracker("exercise").cleaned("A | B").is_err());
    }

    #[test]
    fn a_check_is_a_line() {
        let prayer = tracker("prayer");
        let note = "- 2026-12-26\n";
        assert_eq!(prayer.value(note, day("2026-12-26")).as_deref(), Some(""));
        assert_eq!(prayer.value(note, day("2026-12-27")), None);
        assert_eq!(prayer.value("- 2026-12-261\n", day("2026-12-26")), None);
        assert_eq!(prayer.logged(note, day("2026-12-26"), "").unwrap(), note);
        assert_eq!(prayer.logged(note, day("2026-12-27"), "").unwrap(), "- 2026-12-26\n- 2026-12-27\n");
    }

    #[test]
    fn a_missing_place_is_named() {
        let on = day("2026-12-30");
        let said = |tracker: &Tracker, note: &str| tracker.logged(note, on, "9").unwrap_err().to_string();
        assert_eq!(said(&tracker("weight"), "## Sara\n"), "No heading Alex in Diet/Weight.md");
        assert_eq!(said(&tracker("exercise"), "## Log\n\nNothing yet.\n"), "No table under Log");
        assert_eq!(TrackerFailure::NoNote("Diet/Weight.md".into()).to_string(), "No note Diet/Weight.md");
    }

    #[test]
    fn only_the_days_asked_for() {
        assert!(tracker("weight").asks_on(day("2026-12-30")));
        assert!(!tracker("weight").asks_on(day("2026-12-27")));
        assert!(tracker("prayer").asks_on(day("2026-12-27")));
        let sunday = tracker("weight").logged(WEIGHT, day("2026-12-27"), "78").unwrap();
        assert_eq!(tracker("weight").value(&sunday, day("2026-12-27")).as_deref(), Some("78"));
    }

    #[test]
    fn an_empty_list_gets_its_first_line() {
        let prayer = tracker("prayer");
        assert_eq!(prayer.logged("# Prayers\n", day("2026-12-27"), "").unwrap(), "# Prayers\n\n- 2026-12-27\n");
        assert_eq!(prayer.logged("", day("2026-12-27"), "").unwrap(), "- 2026-12-27\n");
        let weight = "## Alex\n\n## Sara\n";
        assert_eq!(tracker("weight").logged(weight, day("2026-12-30"), "9").unwrap(), "## Alex\n\n- 30 Dec 2026: 9 Kg\n\n## Sara\n");
    }

    #[test]
    fn a_fence_and_the_front_matter_are_not_read() {
        let note = "---\nday: 1\n---\n```text\n- 2026-12-26\n```\n";
        assert_eq!(tracker("prayer").value(note, day("2026-12-26")), None);
        let said = tracker("prayer").logged(note, day("2026-12-27"), "").unwrap();
        assert!(said.starts_with("---\nday: 1\n---\n"), "{said}");
        assert_eq!(tracker("prayer").value(&said, day("2026-12-27")).as_deref(), Some(""), "{said}");
    }

    #[test]
    fn an_open_code_block_is_refused() {
        let refused = tracker("prayer").logged("# Log\n\n```text\nx\n", day("2026-12-27"), "");
        assert_eq!(refused.unwrap_err().to_string(), "A code block in Religious/Prayer Log.md is not closed");
    }

    #[test]
    fn a_day_with_no_value_gets_it() {
        let weight = tracker("weight");
        let said = weight.logged("## Alex\n\n- 30 Dec 2026: none Kg\n- 31 Dec 2026: 80 Kg\n", day("2026-12-30"), "79").unwrap();
        assert_eq!(said, "## Alex\n\n- 30 Dec 2026: 79 Kg\n- 31 Dec 2026: 80 Kg\n");
        let table = "## Log\n\n| Date | Session | Alex |\n| --- | --- | --- |\n";
        for (row, new) in [("| 2026-12-27 |  | yes |", "| 2026-12-27 | B | yes |"), ("| 2026-12-27 |", "| 2026-12-27 | B |")] {
            let said = tracker("exercise").logged(&format!("{table}{row}\n"), day("2026-12-27"), "B").unwrap();
            assert_eq!(said, format!("{table}{new}\n"));
        }
    }

    #[test]
    fn a_line_goes_after_the_whole_item() {
        let note = "- 2026-12-26\n    a note\n\n    ```text\n    x\n    ```\n\nThe end.\n";
        let said = tracker("prayer").logged(note, day("2026-12-27"), "").unwrap();
        assert_eq!(said, note.replace("    ```\n\nThe", "    ```\n- 2026-12-27\n\nThe"));
    }
}
