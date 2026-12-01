//! The archive of closed work (`docs/specs/work-items.md`, 10): the trees
//! of a task note whose every task is closed, and closed long enough ago,
//! moved to an archive note of the year they closed in, under the same
//! headings, so the open plan stays short.

use std::sync::LazyLock;

use regex::Regex;

use crate::day::Day;
use crate::note_parser::FrontMatter;
use crate::task_line::TaskLine;
use crate::task_status::TaskStatuses;

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})[ \t]+(.*?)[ \t]*#*[ \t]*$").unwrap());
static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(```+|~~~+)").unwrap());

/// One tree to archive: a top-level task with every line indented under it,
/// and the blank lines between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivedTree {
    /// Its first line in the source note, from 0.
    pub line: usize,
    /// The year of its newest close day: the archive note it goes to.
    pub year: i32,
    /// The headings it was under, outermost first, as written.
    pub headings: Vec<String>,
    pub lines: Vec<String>,
}

/// What archiving a note does: the trees it moves, and the note without them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivePlan {
    pub trees: Vec<ArchivedTree>,
    pub source: String,
}

pub struct TaskArchive;

impl TaskArchive {
    /// The archive note of [note] (its name, without `.md`) for [year].
    pub fn path(folder: &str, note: &str, year: i32) -> String {
        let folder = folder.trim_matches('/');
        if folder.is_empty() { format!("{note} {year}.md") } else { format!("{folder}/{note} {year}.md") }
    }

    /// The trees of [text] to archive on [today]: a top-level task line
    /// with the lines indented more than it and the blank lines between
    /// them (never the blank lines after the last), all of whose tasks are closed
    /// (by [statuses]), and whose newest `✅` or `❌` day is more than
    /// [days] days before today. A tree with no such day stays.
    pub fn plan(text: &str, today: Day, days: i64, statuses: &TaskStatuses) -> ArchivePlan {
        let ends_with_newline = text.ends_with('\n');
        let body = text.strip_suffix('\n').unwrap_or(text);
        let lines: Vec<&str> = body.split('\n').collect();
        let front = FrontMatter::parse(&lines).line_count;
        let mut trees = Vec::new();
        let mut chain: Vec<(usize, String)> = Vec::new();
        let mut fence: Option<String> = None;
        let mut at = front;
        while at < lines.len() {
            let line = lines[at];
            if let Some(caps) = FENCE.captures(line) {
                let marker = caps[1].to_string();
                fence = match fence {
                    None => Some(marker),
                    Some(open) if marker.starts_with(&open[..1]) && marker.len() >= open.len() => None,
                    still => still,
                };
                at += 1;
                continue;
            }
            if fence.is_some() {
                at += 1;
                continue;
            }
            if let Some(caps) = HEADING.captures(line.trim_end_matches('\r')) {
                let level = caps[1].len();
                chain.retain(|(known, _)| *known < level);
                chain.push((level, line.trim_end_matches('\r').to_string()));
                at += 1;
                continue;
            }
            let top = !line.starts_with([' ', '\t', '>']) && TaskLine::is_task(line.trim_end_matches('\r'));
            if !top {
                at += 1;
                continue;
            }
            // Indented lines, and blank lines followed by one, are the tree's.
            let mut end = at + 1;
            for (i, line) in lines.iter().enumerate().skip(at + 1) {
                if line.trim().is_empty() {
                    continue;
                }
                if !line.starts_with([' ', '\t']) {
                    break;
                }
                end = i + 1;
            }
            if let Some(year) = Self::closed_year(&lines[at..end], today, days, statuses) {
                trees.push(ArchivedTree {
                    line: at,
                    year,
                    headings: chain.iter().map(|(_, heading)| heading.clone()).collect(),
                    lines: lines[at..end].iter().map(ToString::to_string).collect(),
                });
            }
            at = end;
        }
        let mut kept: Vec<&str> = Vec::new();
        let mut next = 0;
        for tree in &trees {
            kept.extend(&lines[next..tree.line]);
            next = tree.line + tree.lines.len();
            // Blank lines that would stand two in a row become one; at the end, none.
            let blank = |line: &&str| line.trim().is_empty();
            if kept.last().is_some_and(blank) && (next == lines.len() || lines.get(next).is_some_and(blank)) {
                kept.pop();
            } else if kept.is_empty() && lines.get(next).is_some_and(blank) {
                next += 1;
            }
        }
        kept.extend(&lines[next.min(lines.len())..]);
        let mut source = kept.join("\n");
        if ends_with_newline {
            source.push('\n');
        }
        ArchivePlan { trees, source }
    }

    /// The year of the newest close day of the tree [lines], when every
    /// task in it is closed and that day is more than [days] before [today].
    fn closed_year(lines: &[&str], today: Day, days: i64, statuses: &TaskStatuses) -> Option<i32> {
        let mut newest: Option<Day> = None;
        for line in lines {
            let Some(task) = TaskLine::parse(line.trim_end_matches('\r'), 0, "") else { continue };
            if !statuses.kind(task.status).is_closed() {
                return None;
            }
            for day in [&task.done, &task.cancelled].into_iter().flatten().filter_map(|d| Day::parse(d)) {
                newest = Some(newest.map_or(day, |n| n.max(day)));
            }
        }
        let newest = newest?;
        (newest.days_to(today) > days).then(|| newest.year())
    }

    /// The archive note [archive] (none when it is not there yet) with
    /// [trees] of the note [name] added: each under its headings, each
    /// heading made at its level after its parent's content when the note
    /// lacks it, and the tree after the last line of its section. A new
    /// note starts with `archived_from` front matter and nothing else.
    pub fn merged(archive: Option<&str>, name: &str, trees: &[&ArchivedTree]) -> String {
        let text = archive.map_or_else(|| format!("---\narchived_from: \"[[{name}]]\"\n---\n"), ToString::to_string);
        let mut lines: Vec<String> = text.strip_suffix('\n').unwrap_or(&text).split('\n').map(String::from).collect();
        if lines.len() == 1 && lines[0].is_empty() {
            lines.clear();
        }
        let start = FrontMatter::parse(&lines.iter().map(String::as_str).collect::<Vec<_>>()).line_count;
        for tree in trees {
            let (mut from, mut to) = (start, lines.len());
            for heading in &tree.headings {
                let level = heading_level(heading).unwrap_or(1);
                let found = (from..to).find(|&i| heading_level(&lines[i]) == Some(level) && lines[i].trim() == heading.trim());
                let at = if let Some(at) = found {
                    at
                } else {
                    let at = after_content(&lines, from, to);
                    let mut new = Vec::new();
                    if at > 0 {
                        new.push(String::new());
                    }
                    new.push(heading.clone());
                    let heading_at = at + new.len() - 1;
                    lines.splice(at..at, new);
                    heading_at
                };
                from = at + 1;
                to = (from..lines.len()).find(|&i| heading_level(&lines[i]).is_some_and(|l| l <= level)).unwrap_or(lines.len());
            }
            // The tree goes after the last line of its own section, before any heading under it.
            let end = (from..to).find(|&i| heading_level(&lines[i]).is_some()).unwrap_or(to);
            let at = after_content(&lines, from, end);
            let mut new = Vec::new();
            let listed = at > 0 && (lines[at - 1].starts_with([' ', '\t']) || TaskLine::is_task(&lines[at - 1]));
            if at > 0 && !listed {
                new.push(String::new());
            }
            new.extend(tree.lines.iter().cloned());
            if lines.get(at).is_some_and(|line| !line.trim().is_empty()) {
                new.push(String::new());
            }
            lines.splice(at..at, new);
        }
        let mut out = lines.join("\n");
        out.push('\n');
        out
    }
}

/// The level of [line] when it is a heading.
fn heading_level(line: &str) -> Option<usize> {
    HEADING.captures(line.trim_end_matches('\r')).map(|caps| caps[1].len())
}

/// Where a line goes at the end of the content in [from]..[to] of [lines]:
/// after its last line that is not blank, else at [from].
fn after_content(lines: &[String], from: usize, to: usize) -> usize {
    (from..to).rev().find(|&i| !lines[i].trim().is_empty()).map_or(from, |i| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Ctx\n\n## A\n\n- [x] old ✅ 2026-01-10\n    - [x] sub ✅ 2026-01-09\n- [x] recent ✅ 2026-11-20\n- [x] mixed ✅ 2026-01-10\n    - [ ] open sub\n\n## B\n\n- [-] dropped ❌ 2025-12-30\n";

    fn today() -> Day {
        Day::parse("2026-12-01").unwrap()
    }

    #[test]
    fn the_archive_moves_old_closed_trees() {
        let plan = TaskArchive::plan(NOTE, today(), 90, &TaskStatuses::default());
        assert_eq!(plan.trees.iter().map(|t| (t.line, t.year)).collect::<Vec<_>>(), [(4, 2026), (12, 2025)]);
        assert_eq!(plan.trees[0].headings, ["# Ctx", "## A"]);
        assert_eq!(plan.trees[0].lines, ["- [x] old ✅ 2026-01-10", "    - [x] sub ✅ 2026-01-09"]);
        assert_eq!(plan.source, "# Ctx\n\n## A\n\n- [x] recent ✅ 2026-11-20\n- [x] mixed ✅ 2026-01-10\n    - [ ] open sub\n\n## B\n");
        assert_eq!(TaskArchive::path("Tasks/Archive", "Ctx", 2026), "Tasks/Archive/Ctx 2026.md");
        let new = TaskArchive::merged(None, "Ctx", &[&plan.trees[0]]);
        assert_eq!(new, "---\narchived_from: \"[[Ctx]]\"\n---\n\n# Ctx\n\n## A\n\n- [x] old ✅ 2026-01-10\n    - [x] sub ✅ 2026-01-09\n");
        let old = TaskArchive::merged(None, "Ctx", &[&plan.trees[1]]);
        assert_eq!(old, "---\narchived_from: \"[[Ctx]]\"\n---\n\n# Ctx\n\n## B\n\n- [-] dropped ❌ 2025-12-30\n");
        // Into a note that has the headings: after the last line of the section,
        // and a heading it lacks after its parent's content.
        let more = TaskArchive::plan(
            "# Ctx\n\n## A\n\n- [x] more ✅ 2026-02-01\n\n## C\n\n- [x] see ✅ 2026-02-02\n",
            today(),
            90,
            &TaskStatuses::default(),
        );
        let both: Vec<&ArchivedTree> = more.trees.iter().collect();
        assert_eq!(
            TaskArchive::merged(Some(&new), "Ctx", &both),
            "---\narchived_from: \"[[Ctx]]\"\n---\n\n# Ctx\n\n## A\n\n- [x] old ✅ 2026-01-10\n    - [x] sub ✅ 2026-01-09\n- [x] more ✅ 2026-02-01\n\n## C\n\n- [x] see ✅ 2026-02-02\n"
        );
        // Lines before the first heading go at the top, after the front matter.
        let top = TaskArchive::plan("- [x] first ✅ 2026-01-01\n\n# H\n", today(), 90, &TaskStatuses::default());
        assert_eq!(top.source, "# H\n");
        assert_eq!(
            TaskArchive::merged(Some("---\narchived_from: \"[[N]]\"\n---\n\n# H\n"), "N", &[&top.trees[0]]),
            "---\narchived_from: \"[[N]]\"\n---\n\n- [x] first ✅ 2026-01-01\n\n# H\n"
        );
    }

    #[test]
    fn a_loose_tree_keeps_its_sub_tasks() {
        let note = "## A\n\n- [x] loose ✅ 2026-01-10\n\n    - [x] sub ✅ 2026-01-09\n\n    - [ ] open sub\n\n- [x] next ✅ 2026-01-10\n\n    - [x] its sub ✅ 2026-01-09\n\n\n## B\n";
        let plan = TaskArchive::plan(note, today(), 90, &TaskStatuses::default());
        // The open sub-task after a blank line holds its tree; the next tree ends
        // at its last indented line, before the blank lines that follow it.
        assert_eq!(plan.trees.len(), 1);
        assert_eq!((plan.trees[0].line, plan.trees[0].year), (8, 2026));
        assert_eq!(plan.trees[0].lines, ["- [x] next ✅ 2026-01-10", "", "    - [x] its sub ✅ 2026-01-09"]);
        assert_eq!(plan.source, "## A\n\n- [x] loose ✅ 2026-01-10\n\n    - [x] sub ✅ 2026-01-09\n\n    - [ ] open sub\n\n\n## B\n");
        assert_eq!(
            TaskArchive::merged(None, "N", &[&plan.trees[0]]),
            "---\narchived_from: \"[[N]]\"\n---\n\n## A\n\n- [x] next ✅ 2026-01-10\n\n    - [x] its sub ✅ 2026-01-09\n"
        );
        // Closed, the loose tree goes whole, its blank lines with it.
        let closed =
            TaskArchive::plan(&note.replace("- [ ] open sub", "- [x] open sub ✅ 2026-01-09"), today(), 90, &TaskStatuses::default());
        assert_eq!(closed.trees.len(), 2);
        assert_eq!(closed.trees[0].lines.len(), 5);
        assert_eq!(closed.source, "## A\n\n\n## B\n");
    }

    #[test]
    fn a_tree_with_no_close_day_or_too_recent_stays() {
        let statuses = TaskStatuses::default();
        for note in [
            "- [x] no day\n",
            "- [x] recent ✅ 2026-11-01\n",
            "- [ ] open\n",
            "```\n- [x] code ✅ 2020-01-01\n```\n",
            "  - [x] nested ✅ 2020-01-01\n",
        ] {
            let plan = TaskArchive::plan(note, today(), 90, &statuses);
            assert!(plan.trees.is_empty(), "{note}");
            assert_eq!(plan.source, note);
        }
        // Ninety days is not more than ninety.
        assert!(TaskArchive::plan("- [x] edge ✅ 2026-09-02\n", today(), 90, &statuses).trees.is_empty());
        assert_eq!(TaskArchive::plan("- [x] edge ✅ 2026-09-01\n", today(), 90, &statuses).trees.len(), 1);
    }
}
