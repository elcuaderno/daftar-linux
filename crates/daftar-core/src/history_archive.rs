//! The archive of a note's history (`docs/specs/long-notes.md`): the old
//! entries of a dated, append-only section (`## History`), moved to a note
//! beside it, so the note a person reads stays short. An entry is a
//! paragraph that starts with a bold date (`**2026-12-08** — …`) and all
//! that comes under it, to the next entry or heading. Only whole lines
//! move, and none is changed.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::day::Day;
use crate::note_parser::FrontMatter;
use crate::sections::Sections;

static ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*(\d{4}-\d{2}-\d{2})\b").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})[ \t]+(.*?)[ \t]*#*[ \t]*$").unwrap());
/// A fence, in a quote or on a list item's own line too.
static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:>\s*|[-*+]\s+|\d+[.)]\s+)*(`{3,}|~{3,})(.*)$").unwrap());
static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]*`").unwrap());

/// An entry of a history section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// Its first line in the note, from 0.
    pub line: usize,
    pub day: Day,
    /// Its lines as written, without the blank ones after its last.
    pub lines: Vec<String>,
}

/// Which entries stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryCut {
    /// The entries dated before this day move.
    Before(Day),
    /// All but this many of the newest move.
    Keep(usize),
}

/// What archiving a history does to its note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPlan {
    /// The heading's line, as written.
    pub heading: String,
    /// The entries that move, in the note's order.
    pub moved: Vec<HistoryEntry>,
    /// Whether the section has its newest entry first; none when its days do not say.
    pub newest_first: Option<bool>,
    /// The note without them.
    pub source: String,
}

pub struct HistoryArchive;

/// Lines of the section that go together: an entry with its trailing blanks.
struct Piece {
    start: usize,
    /// After its last line that is not blank.
    content: usize,
    end: usize,
    day: Option<Day>,
}

struct Section {
    heading: usize,
    /// After the last line, not blank, of what stands before the first entry or sub-heading.
    head: usize,
    /// After the section's last line that is not blank.
    content: usize,
    pieces: Vec<Piece>,
}

/// Why a section cannot be read.
enum Unread {
    /// No heading has the name.
    Missing(String),
    Refused(String),
}

/// The block a line may be in, where neither a heading nor an entry starts.
#[derive(Default)]
struct Blocks {
    /// The mark that opened a fence, whether it is in a quote, and its line.
    fence: Option<(String, bool, usize)>,
    /// What ends the open comment (`%%` or `-->`), and the line it opened on.
    comment: Option<(&'static str, usize)>,
}

impl Blocks {
    /// Reads [line], the [at]th: whether it starts outside every block.
    fn outside(&mut self, line: &str, at: usize) -> bool {
        if let Some((mark, quoted, _)) = &self.fence {
            // A quote that ends closes the fence in it.
            if !*quoted || line.trim_start().starts_with('>') {
                let closes = FENCE.captures(line).is_some_and(|c| c[1].starts_with(mark.as_str()) && c[2].trim().is_empty());
                if closes {
                    self.fence = None;
                }
                return false;
            }
            self.fence = None;
        }
        let outside = self.comment.is_none();
        if outside
            && let Some(c) = FENCE.captures(line)
            && !(c[1].starts_with('`') && c[2].contains('`'))
        {
            self.fence = Some((c[1].to_string(), line.trim_start().starts_with('>'), at));
            return false;
        }
        let code = INLINE_CODE.replace_all(line, "");
        let mut rest: &str = if outside { &code } else { line };
        loop {
            if let Some((mark, _)) = self.comment {
                let Some(end) = rest.find(mark) else { break };
                rest = &rest[end + mark.len()..];
                self.comment = None;
            } else {
                let (percent, html) = (rest.find("%%"), rest.find("<!--"));
                match (percent, html) {
                    (Some(p), h) if h.is_none_or(|h| p < h) => {
                        self.comment = Some(("%%", at));
                        rest = &rest[p + 2..];
                    }
                    (_, Some(h)) => {
                        self.comment = Some(("-->", at));
                        rest = &rest[h + 4..];
                    }
                    _ => break,
                }
            }
        }
        outside
    }

    /// The line of the block that is still open.
    fn open(&self) -> Option<usize> {
        self.fence.as_ref().map(|(_, _, at)| *at).or_else(|| self.comment.map(|(_, at)| at))
    }
}

fn blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// After the last line in [from]..[to] that is not blank, else [from].
fn content_end(lines: &[&str], from: usize, to: usize) -> usize {
    (from..to).rev().find(|&i| !blank(lines[i])).map_or(from, |i| i + 1)
}

/// [new] put in [lines] at [at], with a blank line on each side where there is none.
fn insert(lines: &mut Vec<String>, at: usize, new: &[String], empty: &str) {
    let mut all = Vec::new();
    if at > 0 && !blank(&lines[at - 1]) {
        all.push(empty.to_string());
    }
    all.extend_from_slice(new);
    if lines.get(at).is_some_and(|line| !blank(line)) {
        all.push(empty.to_string());
    }
    lines.splice(at..at, all);
}

fn section(lines: &[&str], name: &str) -> Result<Section, Unread> {
    let front = FrontMatter::parse(lines).line_count;
    let mut blocks = Blocks::default();
    let mut headings: Vec<(usize, usize, String)> = Vec::new();
    let mut starts: Vec<(usize, Option<Day>)> = Vec::new();
    for (at, line) in lines.iter().enumerate().skip(front) {
        if !blocks.outside(line, at) {
            continue;
        }
        let line = line.trim_end_matches('\r');
        if let Some(c) = HEADING.captures(line) {
            headings.push((at, c[1].len(), c[2].trim().to_string()));
        } else if let Some(c) = ENTRY.captures(line) {
            starts.push((at, Day::parse(&c[1])));
        }
    }
    let wanted = name.trim().trim_start_matches('#').trim().to_lowercase();
    let found: Vec<usize> = (0..headings.len()).filter(|&i| headings[i].2.to_lowercase() == wanted).collect();
    let index = match found.as_slice() {
        [index] => *index,
        [] => return Err(Unread::Missing(format!("no heading is named “{name}”"))),
        many => {
            let at: Vec<String> = many.iter().map(|&i| (headings[i].0 + 1).to_string()).collect();
            return Err(Unread::Refused(format!("{} headings are named “{name}”, on lines {}", many.len(), at.join(", "))));
        }
    };
    let (heading, level, _) = headings[index];
    // What an unclosed block swallows cannot be told apart, so nothing of it moves.
    if let Some(at) = blocks.open().filter(|&at| at > heading) {
        return Err(Unread::Refused(format!("the code block or comment that opens on line {} is never closed", at + 1)));
    }
    let end = headings[index + 1..].iter().find(|(_, l, _)| *l <= level).map_or(lines.len(), |(at, ..)| *at);
    let within = heading + 1..end;
    let mut bounds: Vec<usize> = starts.iter().map(|(at, _)| *at).chain(headings.iter().map(|(at, ..)| *at)).collect();
    bounds.retain(|at| within.contains(at));
    bounds.sort_unstable();
    let next = |after: usize| bounds.iter().copied().find(|&at| at > after).unwrap_or(end);
    let pieces = starts
        .iter()
        .filter(|(at, _)| within.contains(at))
        .map(|&(start, day)| Piece { start, content: content_end(lines, start, next(start)), end: next(start), day })
        .collect();
    let head = content_end(lines, heading + 1, next(heading));
    Ok(Section { heading, head, content: content_end(lines, heading + 1, end), pieces })
}

impl Unread {
    fn message(self) -> String {
        match self {
            Unread::Missing(why) | Unread::Refused(why) => why,
        }
    }
}

/// Whether the days of [pieces] go down the section: newest first.
fn newest_first(pieces: &[Piece]) -> Option<bool> {
    let days: Vec<Day> = pieces.iter().filter_map(|p| p.day).collect();
    let down = days.windows(2).filter(|d| d[0] > d[1]).count();
    let up = days.windows(2).filter(|d| d[0] < d[1]).count();
    (down != up).then_some(down > up)
}

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(ToString::to_string).collect()
}

/// The blank line of [text], by its line endings.
fn empty_line(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r" } else { "" }
}

fn joined(lines: &[String], newline: bool) -> String {
    lines.join("\n") + if newline { "\n" } else { "" }
}

impl HistoryArchive {
    /// The entries that leave the section [heading] of [text] by [cut],
    /// and the note without them. An entry whose date is no day, and what
    /// stands under no entry, stay. What to say instead when there is no
    /// such section, or two, or a block in it is never closed.
    pub fn plan(text: &str, heading: &str, cut: HistoryCut) -> Result<HistoryPlan, String> {
        let (lines, newline) = Sections::lines(text);
        let section = section(&lines, heading).map_err(Unread::message)?;
        let direction = newest_first(&section.pieces);
        let mut dated: Vec<(usize, Day)> = section.pieces.iter().enumerate().filter_map(|(i, p)| Some((i, p.day?))).collect();
        match cut {
            HistoryCut::Before(day) => dated.retain(|(_, d)| *d < day),
            HistoryCut::Keep(count) => {
                // Newest last; of one day, the one the section's order says is newer.
                dated.sort_by_key(|&(i, day)| (day, if direction == Some(true) { usize::MAX - i } else { i }));
                dated.truncate(dated.len().saturating_sub(count));
                dated.sort_unstable();
            }
        }
        let empty = empty_line(text);
        let mut moved = Vec::new();
        let mut kept: Vec<String> = Vec::new();
        let mut next = 0;
        for (index, day) in dated {
            let piece = &section.pieces[index];
            moved.push(HistoryEntry { line: piece.start, day, lines: owned(&lines[piece.start..piece.content]) });
            kept.extend(owned(&lines[next..piece.start]));
            next = piece.end;
            let gap = piece.content < piece.end;
            if next == lines.len() {
                while !gap && kept.last().is_some_and(|line| blank(line)) {
                    kept.pop();
                }
            } else if gap && kept.last().is_some_and(|line| !blank(line)) {
                kept.push(empty.to_string());
            }
        }
        kept.extend(owned(&lines[next..]));
        Ok(HistoryPlan {
            heading: lines[section.heading].trim_end_matches('\r').to_string(),
            moved,
            newest_first: direction,
            source: joined(&kept, newline),
        })
    }

    /// The lines of [text] between the heading [heading] and its first
    /// entry or sub-heading, where the link to the archive stands.
    pub fn head(text: &str, heading: &str) -> Result<Range<usize>, String> {
        let (lines, _) = Sections::lines(text);
        section(&lines, heading).map(|s| s.heading + 1..s.head).map_err(Unread::message)
    }

    /// [text] with the paragraph [line] after what stands before the first
    /// entry of the section [heading].
    pub fn with_head_line(text: &str, heading: &str, line: &str) -> Result<String, String> {
        let (lines, newline) = Sections::lines(text);
        let at = section(&lines, heading).map_err(Unread::message)?.head;
        let empty = empty_line(text);
        let mut lines = owned(&lines);
        insert(&mut lines, at, &[format!("{line}{empty}")], empty);
        Ok(joined(&lines, newline))
    }

    /// The archive note [archive] (none when it is not there yet) with the
    /// entries [plan] moves, each byte for byte as it was. A new one has
    /// `archived_from` ([from], a link's target) and the section's heading,
    /// and the entries in the note's order. In one that is there each entry
    /// goes to its day's place, in the order the archive has, and one it
    /// holds already is not added again.
    pub fn merged(archive: Option<&str>, from: &str, plan: &HistoryPlan) -> Result<String, String> {
        let empty = archive.map_or_else(|| empty_line(&plan.source), empty_line);
        let mut lines = match archive {
            Some(text) => owned(&Sections::lines(text).0),
            None => vec![format!("---{empty}"), format!("archived_from: \"[[{from}]]\"{empty}"), format!("---{empty}")],
        };
        let name = HEADING.captures(&plan.heading).map_or_default(|c| c[2].to_string());
        let read = |lines: &[String]| section(&lines.iter().map(String::as_str).collect::<Vec<_>>(), &name);
        let mut there = match read(&lines) {
            Ok(section) => section,
            Err(Unread::Refused(why)) => return Err(why),
            Err(Unread::Missing(_)) => {
                let end = content_end(&lines.iter().map(String::as_str).collect::<Vec<_>>(), 0, lines.len());
                insert(&mut lines, end, &[format!("{}{empty}", plan.heading)], empty);
                read(&lines).map_err(Unread::message)?
            }
        };
        // Those there already, by their text: a run that stopped before the
        // note was written adds nothing twice.
        let mut held: HashMap<String, usize> = HashMap::new();
        for piece in &there.pieces {
            *held.entry(lines[piece.start..piece.content].join("\n")).or_default() += 1;
        }
        let mut new: Vec<&HistoryEntry> = plan.moved.iter().collect();
        new.retain(|entry| match held.get_mut(&entry.lines.join("\n")) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        });
        let fresh = there.pieces.iter().all(|p| p.day.is_none());
        let descending = newest_first(&there.pieces).or(plan.newest_first).unwrap_or(false);
        // Bottom up when the newest is first, so that two of a day keep their order.
        if descending && !fresh {
            new.reverse();
        }
        for entry in new {
            let dated = |p: &&Piece| p.day.is_some();
            let at = if fresh {
                there.content
            } else if descending {
                let older = there.pieces.iter().filter(dated).find(|p| p.day <= Some(entry.day));
                older.map(|p| p.start).or_else(|| there.pieces.iter().rfind(dated).map(|p| p.content)).unwrap_or(there.content)
            } else {
                let older = there.pieces.iter().filter(dated).rfind(|p| p.day <= Some(entry.day));
                older.map(|p| p.content).or_else(|| there.pieces.iter().find(dated).map(|p| p.start)).unwrap_or(there.content)
            };
            insert(&mut lines, at, &entry.lines, empty);
            there = read(&lines).map_err(Unread::message)?;
        }
        Ok(joined(&lines, true))
    }

    /// Whether [archive] holds every entry [plan] moves, byte for byte, and
    /// [note] every other line of [before] that is not blank, in order.
    /// Asked before anything is written.
    pub fn loses_nothing(before: &str, plan: &HistoryPlan, note: &str, archive: &str) -> bool {
        let archived = archive.split('\n').collect::<Vec<_>>();
        let whole = |entry: &HistoryEntry| archived.windows(entry.lines.len()).any(|w| w.iter().zip(&entry.lines).all(|(a, b)| a == b));
        let mut gone = vec![false; before.split('\n').count()];
        for entry in &plan.moved {
            gone[entry.line..entry.line + entry.lines.len()].fill(true);
        }
        let mut left = note.split('\n');
        plan.moved.iter().all(whole)
            && before.split('\n').zip(gone).filter(|(line, gone)| !gone && !blank(line)).all(|(line, _)| left.any(|l| l == line))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every fixture here is made up. The repository is public; the vault is not.

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn before(text: &str) -> HistoryCut {
        HistoryCut::Before(day(text))
    }

    const NOTE: &str = "# Ship\n\nIntro.\n\n## History\n\nHow it went.\n\n**2026-12-08** — Launched.\n\n**2026-11-20 (evening)** — Painted:\n\n- red\n    - dark\n\n```text\n**2026-01-01** in code\n## Not a heading\n```\n\n> [!note] Paint\n> **2026-01-02** in a callout\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n^paint\n\n**2026-11-06 09:30 CET** — Keel laid.  \n\n**2026-13-40** — No such day.\n\n### Loose\n\nUndated.\n\n## After\n\nLast.\n";

    #[test]
    fn an_entry_moves_with_all_that_is_under_it() {
        let plan = HistoryArchive::plan(NOTE, "history", before("2026-12-01")).unwrap();
        assert_eq!(
            plan.moved.iter().map(|e| (e.line, e.day.to_string())).collect::<Vec<_>>(),
            [(10, "2026-11-20".to_string()), (29, "2026-11-06".to_string())]
        );
        assert_eq!(
            plan.source,
            "# Ship\n\nIntro.\n\n## History\n\nHow it went.\n\n**2026-12-08** — Launched.\n\n**2026-13-40** — No such day.\n\n### Loose\n\nUndated.\n\n## After\n\nLast.\n"
        );
        let archive = HistoryArchive::merged(None, "Ship", &plan).unwrap();
        let from = NOTE.find("**2026-11-20").unwrap();
        let to = NOTE.find("\n\n**2026-13").unwrap();
        assert_eq!(archive, format!("---\narchived_from: \"[[Ship]]\"\n---\n\n## History\n\n{}\n", &NOTE[from..to]));
        assert!(HistoryArchive::loses_nothing(NOTE, &plan, &plan.source, &archive));
        assert!(!HistoryArchive::loses_nothing(NOTE, &plan, &plan.source, &archive.replace("laid.  ", "laid.")));
        assert!(!HistoryArchive::loses_nothing(NOTE, &plan, &plan.source.replace("Undated.", ""), &archive));
    }

    #[test]
    fn the_newest_are_kept_whichever_way_the_section_goes() {
        let days = |text: &str, keep| {
            let plan = HistoryArchive::plan(text, "History", HistoryCut::Keep(keep)).unwrap();
            plan.moved.iter().map(|e| e.lines[0].rsplit(' ').next().unwrap().to_string()).collect::<Vec<_>>()
        };
        let down = "## History\n\n**2026-12-03** d\n\n**2026-12-02** c\n\n**2026-12-02** b\n\n**2026-12-01** a\n";
        assert_eq!(days(down, 2), ["b", "a"]);
        let up = "## History\n\n**2026-12-01** a\n\n**2026-12-02** b\n\n**2026-12-02** c\n\n**2026-12-03** d\n";
        assert_eq!(days(up, 2), ["a", "b"]);
        assert!(days(up, 4).is_empty() && days(up, 9).is_empty());
        assert_eq!(days(up, 0).len(), 4);
    }

    #[test]
    fn a_later_run_puts_each_entry_at_its_day_and_none_twice() {
        for (note, all) in [
            (
                "## History\n\n**2026-12-03** d\n\n**2026-12-02** c\n\n**2026-12-02** b\n\n**2026-12-01** a\n",
                "**2026-12-03** d\n\n**2026-12-02** c\n\n**2026-12-02** b\n\n**2026-12-01** a\n",
            ),
            (
                "## History\n\n**2026-12-01** a\n\n**2026-12-02** b\n\n**2026-12-02** c\n\n**2026-12-03** d\n",
                "**2026-12-01** a\n\n**2026-12-02** b\n\n**2026-12-02** c\n\n**2026-12-03** d\n",
            ),
        ] {
            // Between two of one day too.
            let first = HistoryArchive::plan(note, "History", HistoryCut::Keep(2)).unwrap();
            let archive = HistoryArchive::merged(None, "N", &first).unwrap();
            let second = HistoryArchive::plan(&first.source, "History", HistoryCut::Keep(0)).unwrap();
            assert_eq!(second.source, "## History\n");
            let whole = HistoryArchive::merged(Some(&archive), "N", &second).unwrap();
            assert_eq!(whole, format!("---\narchived_from: \"[[N]]\"\n---\n\n## History\n\n{all}"));
            // The same entries again, as after a run that stopped half way.
            let again = HistoryArchive::plan(note, "History", HistoryCut::Keep(0)).unwrap();
            assert_eq!(HistoryArchive::merged(Some(&whole), "N", &again).unwrap(), whole);
        }
        // Two entries that say the same are two.
        let twins = HistoryArchive::plan("## History\n\n**2026-12-01** a\n\n**2026-12-01** a\n", "History", HistoryCut::Keep(0)).unwrap();
        let archive = HistoryArchive::merged(None, "N", &twins).unwrap();
        assert_eq!(archive.matches("**2026-12-01** a").count(), 2);
        assert_eq!(HistoryArchive::merged(Some(&archive), "N", &twins).unwrap(), archive);
    }

    #[test]
    fn an_archive_keeps_what_else_it_holds() {
        let plan = HistoryArchive::plan("## History\n\n**2026-11-05** b\n", "History", HistoryCut::Keep(0)).unwrap();
        let archive = "Mine.\n\n## History\n\n**2026-11-09** c\n\n**2026-11-01** a\n\n## Other\n\nText";
        assert_eq!(
            HistoryArchive::merged(Some(archive), "N", &plan).unwrap(),
            "Mine.\n\n## History\n\n**2026-11-09** c\n\n**2026-11-05** b\n\n**2026-11-01** a\n\n## Other\n\nText\n"
        );
        assert_eq!(HistoryArchive::merged(Some("Mine."), "N", &plan).unwrap(), "Mine.\n\n## History\n\n**2026-11-05** b\n");
    }

    #[test]
    fn a_link_stands_before_the_first_entry() {
        let with = |text: &str| HistoryArchive::with_head_line(text, "History", "Older: [[X]]").unwrap();
        assert_eq!(with("## History\n\n**2026-12-01** a\n"), "## History\n\nOlder: [[X]]\n\n**2026-12-01** a\n");
        assert_eq!(with("## History\n**2026-12-01** a\n"), "## History\n\nOlder: [[X]]\n\n**2026-12-01** a\n");
        assert_eq!(with("## History\n\nWords.\n\n## B\n"), "## History\n\nWords.\n\nOlder: [[X]]\n\n## B\n");
        assert_eq!(HistoryArchive::head("## History\n\nWords.\n\n**2026-12-01** a\n", "History").unwrap(), 1..3);
    }

    #[test]
    fn a_block_never_closed_or_a_heading_twice_is_refused() {
        let plan = |text: &str| HistoryArchive::plan(text, "History", HistoryCut::Keep(0));
        for open in ["```\ncode", "%% a comment", "<!-- a comment"] {
            let error = plan(&format!("## History\n\n**2026-12-01** a\n\n{open}\n\n## B\n")).unwrap_err();
            assert_eq!(error, "the code block or comment that opens on line 5 is never closed");
        }
        assert_eq!(plan("## History\n\n## History\n").unwrap_err(), "2 headings are named “History”, on lines 1, 3");
        assert_eq!(plan("## Log\n").unwrap_err(), "no heading is named “History”");
        // A mark in a code span opens nothing, so the next section is not taken for this one's.
        let text = "## History\n\n**2026-12-01** `date +%%` and `<!--`\n\n## B\n\nStays.\n";
        assert_eq!(plan(text).unwrap().source, "## History\n\n## B\n\nStays.\n");
        // Neither a heading nor an entry starts in a comment or in a longer fence.
        let text = "## History\n\n**2026-12-01** a\n\n<!--\n**2026-12-02** b\n## C\n-->\n\n````md\n```\n**2026-12-03**\n```\n````\n";
        assert_eq!(plan(text).unwrap().moved.len(), 1);
    }

    #[test]
    fn line_endings_and_the_last_line_stay() {
        let text = "## History\r\n\r\n**2026-12-02** b\r\n\r\n**2026-12-01** a\r\n\r\n## B\r\n";
        let plan = HistoryArchive::plan(text, "History", HistoryCut::Keep(1)).unwrap();
        assert_eq!(plan.source, "## History\r\n\r\n**2026-12-02** b\r\n\r\n## B\r\n");
        let archive = HistoryArchive::merged(None, "N", &plan).unwrap();
        assert_eq!(archive, "---\r\narchived_from: \"[[N]]\"\r\n---\r\n\r\n## History\r\n\r\n**2026-12-01** a\r\n");
        let plan = HistoryArchive::plan("## History\n\n**2026-12-02** b\n\n**2026-12-01** a", "History", HistoryCut::Keep(1)).unwrap();
        assert_eq!(plan.source, "## History\n\n**2026-12-02** b");
    }
}
