//! Tonight's read: one note to read each night, the same on every device
//! (`docs/specs/tonights-read.md`). The vault's `[tonight]` says which
//! folders the notes come from and how long one may be; with no folder it
//! is off. The port of the Android app's `TonightsRead.kt`.

use std::sync::LazyLock;

use chrono::{Datelike, NaiveDate, NaiveDateTime, TimeDelta};
use regex::Regex;

use crate::{ConfigFile, Day};

/// A note begun before midnight is still tonight's until this hour.
const TURNS_OVER: i64 = 4;
/// The words read in a minute.
const PER_MINUTE: usize = 220;
/// 2^64 over the golden ratio: a step that keeps the nights of a year far
/// apart on the ring.
const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
/// The most either limit of the words may say.
pub const MOST_WORDS: i64 = 100_000;

static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{N}\p{M}]+(?:['’\x{200C}][\p{L}\p{N}\p{M}]+)*").expect("a regular expression"));
static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})(.*)$").expect("a regular expression"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TonightsRead {
    pub folders: Vec<String>,
    pub exclude: Vec<String>,
    pub min_words: usize,
    pub max_words: usize,
}

impl Default for TonightsRead {
    fn default() -> TonightsRead {
        TonightsRead { folders: Vec::new(), exclude: Vec::new(), min_words: 600, max_words: 3000 }
    }
}

/// The note a night names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TonightsNote {
    pub path: String,
    pub minutes: usize,
}

impl TonightsRead {
    /// What [file] says of it; a limit out of its range is as not there.
    pub fn of(file: &ConfigFile) -> TonightsRead {
        let default = TonightsRead::default();
        let paths = |key: &str| -> Vec<String> {
            let said = file.strings(key).unwrap_or_default();
            said.iter().map(|path| path.trim().trim_matches('/').to_string()).filter(|path| !path.is_empty()).collect()
        };
        let words = |key: &str, least: i64, or: usize| {
            let said = file.int(key).filter(|words| (least..=MOST_WORDS).contains(words));
            said.and_then(|words| usize::try_from(words).ok()).unwrap_or(or)
        };
        TonightsRead {
            folders: paths("tonight.folders"),
            exclude: paths("tonight.exclude"),
            min_words: words("tonight.min_words", 0, default.min_words),
            max_words: words("tonight.max_words", 1, default.max_words),
        }
    }

    pub fn is_on(&self) -> bool {
        !self.folders.is_empty()
    }

    /// Whether the note at [path] is one of those a night is picked from: a
    /// folder note is not, being mostly a list of the others.
    pub fn takes(&self, path: &str) -> bool {
        let holds = |entry: &String| path.strip_prefix(entry.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        self.folders.iter().any(holds) && !self.exclude.iter().any(holds) && !crate::Drill::is_folder_note(path)
    }

    /// The night's note of [paths], the notes the lists show, after passing
    /// over [skip] of them; [read] gives a note's text. None when it is off
    /// or no note is of a length to read. Past the last it is the first
    /// again.
    pub fn pick<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a str>,
        night: Day,
        skip: usize,
        read: impl Fn(&str) -> Option<String>,
    ) -> Option<TonightsNote> {
        let taken = paths.into_iter().filter(|path| self.takes(path)).collect();
        let mut fitting: Vec<TonightsNote> = Vec::new();
        for path in Self::order(taken, night) {
            let Some(words) = read(path).map(|text| Self::words(&text)) else { continue };
            if !(self.min_words..=self.max_words).contains(&words) {
                continue;
            }
            fitting.push(TonightsNote { path: path.to_string(), minutes: Self::minutes(words) });
            if fitting.len() > skip {
                break;
            }
        }
        if fitting.is_empty() {
            return None;
        }
        let at = skip % fitting.len();
        Some(fitting.swap_remove(at))
    }

    /// The night [now] is in: it turns over at four, not at midnight.
    pub fn night(now: NaiveDateTime) -> Day {
        Day::from((now - TimeDelta::hours(TURNS_OVER)).date())
    }

    /// [paths] in the order [night] goes through them: from its own place
    /// on the ring, once round.
    pub fn order(paths: Vec<&str>, night: Day) -> Vec<&str> {
        let from = night_place(night);
        let mut ring: Vec<(u64, &str)> = paths.into_iter().map(|path| (note_place(night.year(), path), path)).collect();
        ring.sort_unstable();
        let first = ring.partition_point(|(place, _)| *place < from);
        ring.rotate_left(first);
        ring.into_iter().map(|(_, path)| path).collect()
    }

    /// The words of a note's [text] that are read: neither its front matter
    /// nor its fenced code.
    pub fn words(text: &str) -> usize {
        let lines: Vec<&str> = text.lines().collect();
        let front = lines.first().is_some_and(|line| line.trim_end() == "---");
        let end = if front { lines.iter().skip(1).position(|line| line.trim_end() == "---") } else { None };
        let mut fence: Option<&str> = None;
        let mut words = 0;
        for line in lines.iter().skip(end.map_or(0, |end| end + 2)) {
            let Some(marks) = FENCE.captures(line) else {
                if fence.is_none() {
                    words += WORD.find_iter(line).count();
                }
                continue;
            };
            let (_, [sign, rest]) = marks.extract();
            match fence {
                None => fence = Some(sign),
                Some(open) if sign.starts_with(open) && rest.trim().is_empty() => fence = None,
                Some(_) => {}
            }
        }
        words
    }

    /// The minutes [words] take to read, at least one.
    pub fn minutes(words: usize) -> usize {
        ((words + PER_MINUTE / 2) / PER_MINUTE).max(1)
    }
}

/// Where the note at [path] stands on the ring of [year].
fn note_place(year: i32, path: &str) -> u64 {
    crate::reading_places::fnv(&format!("{year}\n{path}"))
}

/// Where [night] stands on the ring.
fn night_place(night: Day) -> u64 {
    let days = night.date().num_days_from_ce() - NaiveDate::default().num_days_from_ce();
    i64::from(days).cast_unsigned().wrapping_mul(STEP)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTES: [&str; 8] = [
        "Learning/A.md",
        "Learning/B.md",
        "Learning/C.md",
        "Learning/D.md",
        "Learning/E.md",
        "Learning/F.md",
        "Learning/G.md",
        "Learning/H.md",
    ];

    fn night() -> Day {
        Day::parse("2026-12-26").unwrap()
    }

    fn said(toml: &str) -> TonightsRead {
        TonightsRead::of(crate::Settings::resolved(toml, "").file())
    }

    fn letters(paths: &[&str]) -> String {
        paths.iter().map(|path| path.trim_start_matches("Learning/").trim_end_matches(".md")).collect()
    }

    #[test]
    fn the_night_turns_over_at_four() {
        let at = |h, m| Day::parse("2026-12-27").unwrap().date().and_hms_opt(h, m, 0).unwrap();
        assert_eq!(TonightsRead::night(at(0, 30)), night());
        assert_eq!(TonightsRead::night(at(3, 59)), night());
        assert_eq!(TonightsRead::night(at(4, 0)), night().adding_days(1));
    }

    #[test]
    fn the_hash_is_fnv() {
        assert_eq!(note_place(2026, "Learning/A.md"), 0xf696_6349_f779_3f6c);
        assert_eq!(night_place(night()), 0x2433_4e11_daa9_f751);
    }

    #[test]
    fn the_order_of_a_night() {
        assert_eq!(letters(&TonightsRead::order(NOTES.to_vec(), night())), "CFDEBHAG");
        let turned = NOTES.iter().rev().copied().collect();
        assert_eq!(letters(&TonightsRead::order(turned, night().adding_days(1))), "HAGCFDEB");
        assert!(TonightsRead::order(Vec::new(), night()).is_empty());
    }

    #[test]
    fn a_note_that_does_not_fit_is_passed_over() {
        let read = said("[tonight]\nfolders = [\"Learning\"]\n");
        let text = |path: &str| Some("word ".repeat(if path == "Learning/C.md" { 599 } else { 600 }));
        let picked: String =
            (0..8).map(|skip| read.pick(NOTES, night(), skip, text).unwrap().path.replace("Learning/", "").replace(".md", "")).collect();
        assert_eq!(picked, "FDEBHAGF");
        assert_eq!(read.pick(NOTES, night(), 0, text).unwrap().minutes, 3);
        assert_eq!(read.pick(NOTES, night(), 0, |_| Some("word ".repeat(3001))), None);
        assert_eq!(read.pick(NOTES, night(), 0, |_| None), None);
    }

    #[test]
    fn a_new_note_leaves_the_order_of_the_others() {
        let mut more = TonightsRead::order(NOTES.iter().copied().chain(["Learning/I.md"]).collect(), night());
        assert_eq!(more.len(), 9);
        more.retain(|path| *path != "Learning/I.md");
        assert_eq!(more, TonightsRead::order(NOTES.to_vec(), night()));
    }

    #[test]
    fn the_folders_are_a_path() {
        let read = said("[tonight]\nfolders = [\"/Learning/\", \" / \"]\nexclude = [\"Learning/References\", \"Learning/Fruits.md\"]\n");
        assert_eq!(read.folders, ["Learning"]);
        assert!(read.takes("Learning/Go/Maps.md"));
        for path in ["Learning/Go/Go.md", "Learning2/X.md", "Learning/References/X.md", "Learning/Fruits.md", "Tasks/X.md"] {
            assert!(!read.takes(path), "{path}");
        }
    }

    #[test]
    fn the_words_are_of_the_prose() {
        assert_eq!(TonightsRead::words("---\ntags: a b c\n---\nDon't stop.\n\n```yaml\na: b\n```\n\nمی‌خواهم بروم\n"), 4);
        // A longer fence holds a shorter one, another sign does not close it, and one never closed runs to the end.
        assert_eq!(TonightsRead::words("one\n````\n```\ntwo\n```\n~~~~\n````\nthree"), 2);
        assert_eq!(TonightsRead::words("one\n~~~\ntwo\nthree"), 1);
        // A rule that nothing closes is no front matter.
        assert_eq!(TonightsRead::words("---\none two"), 2);
        assert_eq!(TonightsRead::words(""), 0);
        assert_eq!((TonightsRead::minutes(1000), TonightsRead::minutes(10)), (5, 1));
    }

    #[test]
    fn off_with_no_folders() {
        for off in ["", "[tonight]\nfolders = []\n", "[tonight]\nfolders = [\"/\"]\n"] {
            assert!(!said(off).is_on());
            assert_eq!(said(off).pick(NOTES, night(), 0, |_| Some("word ".repeat(700))), None);
        }
        assert!(said("[tonight]\nfolders = [\"Learning\"]\n").is_on());
        // A limit that does not fit is as not there.
        assert_eq!(said("[tonight]\nmin_words = -1\nmax_words = 0\n"), TonightsRead::default());
    }
}
