//! Dates ahead: what expires, and what comes each year
//! (`docs/specs/dates-ahead.md`). `[expires:: 2030-02-10 Residence card]`
//! and `[yearly:: 1990-05-04 Sara's birthday]` mark a day beside the thing
//! it is about. The label is never the line's own text, which can hold a
//! document's number.

use crate::note_parser::{INLINE_CODE, fenced, strip_comments};
use crate::task_line::InlineFields;
use crate::{ConfigFile, Day, FrontMatter, NoteParser, Vault};

const KEYS: [&str; 2] = ["expires", "yearly"];
/// The months ahead the list holds when the settings do not say.
const MONTHS: i64 = 12;
/// From so many days on, how far a day is is said in months.
const IN_MONTHS: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DateKind {
    Expires,
    Yearly,
}

impl DateKind {
    pub fn name(self) -> &'static str {
        match self {
            DateKind::Expires => KEYS[0],
            DateKind::Yearly => KEYS[1],
        }
    }
}

/// A day marked in a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateField {
    pub path: String,
    /// Zero-based; 0 for a property.
    pub line: usize,
    pub day: Day,
    pub kind: DateKind,
    pub label: String,
}

/// A day as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateAhead {
    pub field: DateField,
    /// The day itself, or a yearly one's next time.
    pub day: Day,
    /// Days from today; less than 0 when it expired.
    pub days: i64,
    /// The years since a yearly day's own; None the first time.
    pub years: Option<i32>,
}

impl DateAhead {
    /// `Residence card`, or `Sara's birthday · 36 years`.
    pub fn title(&self) -> String {
        match self.years {
            Some(1) => format!("{} · 1 year", self.field.label),
            Some(years) => format!("{} · {years} years", self.field.label),
            None => self.field.label.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatesAhead {
    /// The latest first.
    pub expired: Vec<DateAhead>,
    /// The soonest first.
    pub ahead: Vec<DateAhead>,
}

impl DatesAhead {
    /// The months of `ahead.months`.
    pub fn months(file: &ConfigFile) -> i64 {
        file.int("ahead.months").filter(|months| (1..=120).contains(months)).unwrap_or(MONTHS)
    }

    /// The last day [months] on from [today].
    pub fn until(today: Day, months: i64) -> Day {
        today.checked_adding_months(months).unwrap_or(today)
    }

    /// The days marked in the note at [path], whose text is [text].
    pub fn in_note(path: &str, text: &str) -> Vec<DateField> {
        let lines = crate::text::lines(text);
        let front = FrontMatter::parse(&lines);
        let title = Vault::title(path);
        let mut found = Vec::new();
        for kind in [DateKind::Expires, DateKind::Yearly] {
            let day = front.values(kind.name()).first().and_then(|value| Day::parse(value.trim()));
            found.extend(day.map(|day| DateField { path: path.into(), line: 0, day, kind, label: title.clone() }));
        }
        if !text.contains("::") {
            return found;
        }
        let headings = NoteParser::parse(text).headings;
        let (mut fence, mut comment) = (None, false);
        for (at, raw) in lines.iter().enumerate().skip(front.line_count) {
            let inside = fence.is_some();
            fenced(raw, &mut fence);
            if inside || fence.is_some() {
                continue;
            }
            let line = strip_comments(raw, &mut comment);
            if !line.contains("::") {
                continue;
            }
            // A code span is one mark while the fields are read, so a field in
            // it is none, and a label keeps the code it holds.
            let mut spans: Vec<String> = Vec::new();
            let marked = INLINE_CODE.replace_all(&line, |span: &regex::Captures| {
                spans.push(span[0].to_string());
                mark(spans.len() - 1)
            });
            for (key, _, value) in InlineFields::find_in(&marked, &KEYS, true) {
                let (day, label) = value.split_once(char::is_whitespace).unwrap_or((&value, ""));
                let Some(day) = Day::parse(day) else { continue };
                let kind = if key == KEYS[0] { DateKind::Expires } else { DateKind::Yearly };
                let label = match label.trim() {
                    "" => match headings
                        .iter()
                        .rev()
                        .find(|heading| heading.line < at)
                        .map(|heading| InlineFields::without(&heading.text, &KEYS))
                    {
                        Some(heading) if !heading.trim().is_empty() && heading.trim() != title => format!("{} · {title}", heading.trim()),
                        _ => title.clone(),
                    },
                    label => spans.iter().enumerate().fold(label.to_string(), |label, (at, span)| label.replace(&mark(at), span)),
                };
                found.push(DateField { path: path.into(), line: at, day, kind, label });
            }
        }
        found
    }

    /// The days of [fields] as [today] sees them, up to [until].
    pub fn new(fields: impl IntoIterator<Item = DateField>, today: Day, until: Day) -> DatesAhead {
        let mut list = DatesAhead::default();
        for field in fields {
            let day = if field.kind == DateKind::Yearly { next_time(field.day, today) } else { field.day };
            let years = Some(day.year() - field.day.year()).filter(|years| field.kind == DateKind::Yearly && *years > 0);
            let seen = DateAhead { day, days: today.days_to(day), years, field };
            if seen.days < 0 {
                list.expired.push(seen);
            } else if day <= until {
                list.ahead.push(seen);
            }
        }
        let place = |a: &DateAhead, b: &DateAhead| {
            (&a.field.label, &a.field.path, a.field.line).cmp(&(&b.field.label, &b.field.path, b.field.line))
        };
        list.expired.sort_by(|a, b| b.day.cmp(&a.day).then_with(|| place(a, b)));
        list.ahead.sort_by(|a, b| a.day.cmp(&b.day).then_with(|| place(a, b)));
        list
    }

    /// How far a day [days] from [today] is: `today`, `in 14 days`, `in 2 months`.
    pub fn how_far(today: Day, day: Day) -> String {
        let days = today.days_to(day);
        let count = |n: i64, what: &str| if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") };
        match days {
            0 => "today".to_string(),
            1 => "tomorrow".to_string(),
            ..0 => format!("{} ago", count(-days, "day")),
            _ if days < IN_MONTHS => format!("in {}", count(days, "day")),
            _ => {
                let whole =
                    (1..=days / 28).take_while(|n| today.checked_adding_months(*n).is_some_and(|then| then <= day)).last().unwrap_or(1);
                format!("in {}", count(whole, "month"))
            }
        }
    }
}

/// What stands for the code span number [at] of a line: a character of
/// Unicode's private area, which no one writes.
fn mark(at: usize) -> String {
    u32::try_from(at).ok().and_then(|at| char::from_u32(0xF0000 + at)).unwrap_or('\u{FFFFD}').to_string()
}

/// The first time on or after [today] that the month and day of [day] come,
/// never before its own year; 29 February is the 28th in a year without one.
fn next_time(day: Day, today: Day) -> Day {
    let on = |year: i32| Day::new(year, day.month(), day.day()).or_else(|| Day::new(year, day.month(), 28)).unwrap_or(day);
    if day >= today {
        return day;
    }
    let this = on(today.year());
    if this >= today { this } else { on(today.year() + 1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn today() -> Day {
        day("2026-12-27")
    }

    fn marked(line: &str) -> Vec<(String, String)> {
        DatesAhead::in_note("House/Papers.md", line).into_iter().map(|f| (f.day.to_string(), f.label)).collect()
    }

    fn list(text: &str) -> DatesAhead {
        DatesAhead::new(DatesAhead::in_note("House/Papers.md", text), today(), DatesAhead::until(today(), 12))
    }

    #[test]
    fn a_field_is_read_on_any_line() {
        assert_eq!(
            marked("- **Expires:** 2030-02-10 [expires:: 2030-02-10 Residence card]"),
            [("2030-02-10".into(), "Residence card".into())]
        );
        assert_eq!(marked("| a [expires:: 2030-02-10 A] | [yearly:: 1990-05-04 B] |").len(), 2);
        assert_eq!(marked("`x` [expires:: 2030-02-10 Key of `web-1`]"), [("2030-02-10".into(), "Key of `web-1`".into())]);
        assert_eq!(marked("Lease [Expires ::2030-02-10]"), [("2030-02-10".into(), "Papers".into())]);
    }

    #[test]
    fn a_day_that_is_not_real_is_text() {
        assert!(marked("[expires:: 2030-02-30] [expires:: soon] [expires:: ]").is_empty());
    }

    #[test]
    fn code_is_not_read() {
        assert!(marked("```text\n[expires:: 2030-02-10]\n```\n`[expires:: 2030-02-10]`\n%% [expires:: 2030-02-10] %%\n").is_empty());
    }

    #[test]
    fn a_label_is_never_the_line() {
        let text = "# Alex Identity\n\n## Passport\n\n- Number X123 [expires:: 2030-03-15]";
        let found = DatesAhead::in_note("Identity/Alex Identity.md", text);
        assert_eq!(found[0].label, "Passport · Alex Identity");
        assert!(!format!("{found:?}").contains("X123"));
    }

    #[test]
    fn a_yearly_day_comes_again() {
        let next = |written: &str| {
            let seen =
                DatesAhead::new(DatesAhead::in_note("A.md", &format!("[yearly:: {written} B]")), today(), DatesAhead::until(today(), 12));
            (seen.ahead[0].day.to_string(), seen.ahead[0].years)
        };
        assert_eq!(next("1990-05-04"), ("2027-05-04".into(), Some(37)));
        assert_eq!(next("1990-12-27"), ("2026-12-27".into(), Some(36)));
        assert_eq!(next("2000-02-29"), ("2027-02-28".into(), Some(27)));
        assert_eq!(next("2027-03-01"), ("2027-03-01".into(), None));
    }

    #[test]
    fn expired_is_kept_apart() {
        let seen = list("[expires:: 2026-12-26 a] [expires:: 2026-12-27 b] [expires:: 2027-12-27 c] [expires:: 2027-12-28 d]");
        let labels = |list: &[DateAhead]| list.iter().map(|d| d.field.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(&seen.expired), ["a"]);
        assert_eq!(labels(&seen.ahead), ["b", "c"]);
    }

    #[test]
    fn a_property_is_read() {
        let found = DatesAhead::in_note("House/Lease.md", "---\nexpires: 2027-02-01\n---\n");
        assert_eq!((found[0].day.to_string().as_str(), found[0].label.as_str()), ("2027-02-01", "Lease"));
        assert_eq!(DatesAhead::in_note("House/Lease.md", "---\nexpires: [2027-02-01, 2028-02-01]\n---\n").len(), 1);
    }

    #[test]
    fn how_far_is_whole() {
        let far = |days: i64| DatesAhead::how_far(today(), today().adding_days(days));
        assert_eq!(far(0), "today");
        assert_eq!(far(1), "tomorrow");
        assert_eq!(far(59), "in 59 days");
        assert_eq!(far(60), "in 1 month");
        assert_eq!(DatesAhead::how_far(today(), day("2027-02-27")), "in 2 months");
        assert_eq!(far(-1), "1 day ago");
    }
}
