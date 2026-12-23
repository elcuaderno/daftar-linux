//! `archive-history`: the old entries of a note's dated history moved to a
//! note beside it (`docs/specs/long-notes.md`). The core's `HistoryArchive`
//! says what moves; here is what the rest of the vault asks of it: the
//! links that follow, the ones that would break, and the writes, the
//! archive first and the note last, all put back when one fails.

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use daftar_core::{
    Bookmarks, HistoryArchive, HistoryCut, HistoryPlan, LinkResolver, NoteParser, Vault, VaultEdits, VaultIndex, VaultMoves,
};
use percent_encoding::percent_decode_str;
use regex::Regex;

use crate::check::{BLOCK_ID, FRAGMENT, INLINE_CODE, plain, slug, split_code};

/// What the line that links a history to its archive starts with.
const POINTER: &str = "Older entries: ";

/// A path the parser takes for no link: an HTML tag's, or a link definition's.
static OTHER_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b(?:src|href)\s*=\s*["']([^"']+)["']|^ {0,3}\[[^\]]+\]:\s*<?([^\s>]+)"#).unwrap());
/// A link or footnote definition, `[name]: …` or `[^1]: …`.
static DEFINITION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(\[[^\]]+\]):").unwrap());

pub struct Options<'a> {
    pub heading: &'a str,
    pub cut: HistoryCut,
    /// The archive note; else the one the history links to, else
    /// `<note> <heading>.md` in the note's folder.
    pub to: Option<&'a str>,
    pub dry_run: bool,
}

/// What it did, or would do.
#[derive(Debug)]
pub struct Outcome {
    /// `path:line`, the archive and the start of each entry that moves,
    /// then each other note whose links follow.
    pub lines: Vec<String>,
    pub to: String,
    pub entries: usize,
    pub words: usize,
}

/// A file to write: its text before, none for a new one, and after.
struct Write {
    path: String,
    before: Option<String>,
    after: String,
}

pub fn archive(root: &Path, index: &VaultIndex, note: &str, options: &Options) -> Result<Outcome, String> {
    let path = crate::note_path(index, note)?;
    let text = VaultEdits::text_within(root, &path).ok_or_else(|| format!("{path} cannot be read"))?;
    let plan = HistoryArchive::plan(&text, options.heading, options.cut).map_err(|e| format!("{path}: {e}"))?;
    let to = match options.to {
        Some(to) => target(to)?,
        None => linked(index, &path, &text, options.heading)?.map_or_else(|| beside(&path, &plan.heading), Ok)?,
    };
    let (own, other) = (VaultEdits::within(root, &path), VaultEdits::within(root, &to));
    let Some(other) = other else { return Err(format!("{to} is outside the vault")) };
    if own.as_ref() == Some(&other) || to.to_lowercase() == path.to_lowercase() {
        return Err(format!("{to} is the note itself"));
    }
    let archived = VaultEdits::text_within(root, &to);
    if archived.is_none() && other.exists() {
        return Err(format!("{to} is there and cannot be read"));
    }
    let words = plan.moved.iter().flat_map(|e| &e.lines).map(|l| l.split_whitespace().count()).sum();
    let mut outcome = Outcome { lines: Vec::new(), to: to.clone(), entries: plan.moved.len(), words };
    if plan.moved.is_empty() {
        return Ok(outcome);
    }
    let resolver = VaultMoves::resolver_with(index, &to);
    let merged = HistoryArchive::merged(archived.as_deref(), &VaultMoves::link_name(index, &path, &to, &resolver), &plan)
        .map_err(|e| format!("{to}: {e}"))?;
    let mut source = plan.source.clone();
    if !points_to(index, &path, &source, options.heading, &to)? {
        let link = format!("{POINTER}[[{}]]", VaultMoves::link_name(index, &to, &path, &resolver));
        source = HistoryArchive::with_head_line(&source, options.heading, &link)?;
    }
    if !HistoryArchive::loses_nothing(&text, &plan, &source, &merged) {
        return Err(format!("{path}: a line would be lost, so nothing is written; please report it"));
    }
    let moved = Moved::new(&text, &plan);
    let mut refused = moved.broken(index, &path, &to, &merged, &resolver);
    refused.extend(moved.elsewhere(root, index, &path));
    if archived.is_none() {
        refused.extend(taken(index, &to, &resolver));
    }
    if !refused.is_empty() {
        return Err(format!("nothing is written; mend these first:\n{}", refused.join("\n")));
    }

    let mut links = VaultMoves::reanchored(
        index,
        &path,
        &to,
        |anchor| moved.has(anchor),
        |other| {
            if other == path {
                Some(source.clone())
            } else if other == to {
                Some(merged.clone())
            } else {
                VaultEdits::text_within(root, other)
            }
        },
    );
    let mut writes = vec![Write { path: to.clone(), before: archived, after: links.remove(&to).unwrap_or(merged) }];
    let last = Write { path: path.clone(), before: Some(text), after: links.remove(&path).unwrap_or(source) };
    outcome.lines = plan.moved.iter().map(|e| format!("{path}:{}\t{to}\t{}", e.line + 1, start(&e.lines[0]))).collect();
    let verb = if options.dry_run { "would rewrite links" } else { "links rewritten" };
    for (other, after) in links {
        outcome.lines.push(format!("{verb}\t{other}"));
        // Read again: `write` refuses when it is no longer what the links were written in.
        writes.push(Write { before: VaultEdits::text_within(root, &other), path: other, after });
    }
    writes.push(last);
    if !options.dry_run {
        write(root, &writes)?;
    }
    Ok(outcome)
}

/// Writes [writes] in order, each only while its file is as it was read.
/// When one fails, those before it are put back, last first.
fn write(root: &Path, writes: &[Write]) -> Result<(), String> {
    let swap = |path: &str, from: &str, to: &str| {
        VaultEdits::apply(path, root, |now| if now == from { Ok(to.to_string()) } else { Err(daftar_core::Failure::TextMoved) })
            .map_err(|e| e.to_string())
    };
    for (at, file) in writes.iter().enumerate() {
        let written = match &file.before {
            Some(before) => swap(&file.path, before, &file.after),
            None => VaultEdits::create(&file.path, root, &file.after).map_err(|e| e.to_string()),
        };
        let Err(why) = written else { continue };
        let mut kept = Vec::new();
        for done in writes[..at].iter().rev() {
            let undone = match &done.before {
                Some(before) => swap(&done.path, &done.after, before),
                None if VaultEdits::text_within(root, &done.path).as_deref() == Some(done.after.as_str()) => {
                    VaultEdits::delete(&done.path, root).map_err(|e| e.to_string())
                }
                None => Err("it changed meanwhile".to_string()),
            };
            if let Err(e) = undone {
                kept.push(format!("{} ({e})", done.path));
            }
        }
        return Err(if kept.is_empty() {
            format!("{}: {why}; nothing was archived", file.path)
        } else {
            format!(
                "{}: {why}; no text is lost, but these keep the change: {}. Run it again: an entry the archive has is not added twice",
                file.path,
                kept.join(", ")
            )
        });
    }
    Ok(())
}

/// The path [to] names: in the vault, a note, no hidden file.
fn target(to: &str) -> Result<String, String> {
    let to = to.trim().trim_start_matches("./");
    let (folder, name) = to.rsplit_once('/').map_or((None, to), |(f, n)| (Some(f), n));
    let name = VaultMoves::note_name(name);
    let path = folder.map_or_else(|| name.clone(), |f| format!("{f}/{name}"));
    if !Vault::is_note(&path) || !path.split('/').all(VaultMoves::is_valid_name) {
        return Err(format!("{to} cannot be the path of a note in the vault"));
    }
    Ok(path)
}

/// `<note> <heading>.md` in the folder of [path].
fn beside(path: &str, heading: &str) -> Result<String, String> {
    let folder = path.rsplit_once('/').map_or_default(|(folder, _)| format!("{folder}/"));
    let heading = heading.trim_matches(['#', ' ', '\t']);
    let name = format!("{} {heading}", Vault::title(path));
    if !VaultMoves::is_valid_name(&name) {
        return Err(format!("“{name}” cannot be a note's name; give the archive with --to"));
    }
    Ok(format!("{folder}{name}.md"))
}

/// The lines of [text] in [range] and the notes their links go to.
fn head_links(index: &VaultIndex, path: &str, text: &str, range: &Range<usize>) -> Vec<(usize, String)> {
    let links = NoteParser::parse(text).links;
    links
        .iter()
        .filter(|l| range.contains(&l.line) && !l.target.is_empty())
        .filter_map(|l| Some((l.line, index.resolve(&l.target, path)?)))
        .collect()
}

/// The archive an earlier run made: where the head's `Older entries:` goes.
fn linked(index: &VaultIndex, path: &str, text: &str, heading: &str) -> Result<Option<String>, String> {
    let range = HistoryArchive::head(text, heading)?;
    let lines: Vec<&str> = text.split('\n').collect();
    Ok(head_links(index, path, text, &range)
        .into_iter()
        .find(|(line, to)| lines[*line].starts_with(POINTER) && Vault::is_note(to) && to != path)
        .map(|(_, to)| to))
}

/// Whether what stands before the first entry links to [to] already.
fn points_to(index: &VaultIndex, path: &str, text: &str, heading: &str, to: &str) -> Result<bool, String> {
    let range = HistoryArchive::head(text, heading)?;
    Ok(head_links(index, path, text, &range).iter().any(|(_, linked)| linked == to))
}

/// The start of an entry's first line, for the list.
fn start(line: &str) -> String {
    let line = line.trim_end();
    let mut short: String = line.chars().take(100).collect();
    if short.len() < line.len() {
        short.push('…');
    }
    short
}

/// The links that go to another note, or to none, today and would go to
/// the new note [to] for its name.
fn taken(index: &VaultIndex, to: &str, resolver: &LinkResolver) -> Vec<String> {
    let name = Vault::title(to).to_lowercase();
    let mut found = Vec::new();
    for note in index.notes.values() {
        for link in &note.parsed.links {
            let last = link.target.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_lowercase();
            if last.strip_suffix(".md").unwrap_or(&last) != name {
                continue;
            }
            let was = index.resolve(&link.target, &note.path);
            if was.is_some() && was != resolver.resolve(&link.target, &note.path) {
                found.push(format!("{}:{}\t[[{}]] would go to {to}: give another name with --to", note.path, link.line + 1, link.target));
            }
        }
    }
    found.sort();
    found
}

/// The text that moves, for what the vault says of it.
struct Moved {
    text: String,
    /// The note's lines outside code, and whether each one moves.
    lines: Vec<(String, bool)>,
    ids: HashSet<String>,
}

/// The block ids of [lines], in lower case.
fn block_ids<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    lines.filter_map(|line| BLOCK_ID.captures(&INLINE_CODE.replace_all(line, "")).map(|c| c[1].to_lowercase())).collect()
}

/// The block id an anchor (`^id`, `Heading#^id`) names, in lower case.
fn block_of(anchor: &str) -> Option<String> {
    anchor.rsplit('#').next().unwrap_or(anchor).trim().strip_prefix('^').map(str::to_lowercase)
}

/// The headings and the block ids of a note, which an anchor may name.
struct Parts {
    headings: Vec<String>,
    ids: Vec<String>,
}

impl Parts {
    fn of(text: &str) -> Parts {
        Parts {
            headings: NoteParser::parse(text).headings.into_iter().map(|h| h.text).collect(),
            ids: block_ids(split_code(text).0.iter().map(String::as_str)),
        }
    }

    /// Whether [anchor] names one, in either way a link writes a heading.
    fn hold(&self, anchor: &str) -> bool {
        let anchor = anchor.trim();
        if let Some(id) = block_of(anchor) {
            return self.ids.contains(&id);
        }
        let last = anchor.rsplit('#').next().unwrap_or(anchor);
        self.headings.iter().any(|h| [anchor, last].iter().any(|a| plain(h) == plain(a) || slug(h) == a.to_lowercase()))
    }
}

impl Moved {
    fn new(text: &str, plan: &HistoryPlan) -> Moved {
        let ranges: Vec<Range<usize>> = plan.moved.iter().map(|e| e.line..e.line + e.lines.len()).collect();
        let lines: Vec<(String, bool)> =
            split_code(text).0.into_iter().enumerate().map(|(i, line)| (line, ranges.iter().any(|r| r.contains(&i)))).collect();
        let ids = block_ids(lines.iter().filter(|(_, moves)| *moves).map(|(line, _)| line.as_str())).into_iter().collect();
        Moved { text: text.to_string(), lines, ids }
    }

    /// Whether [anchor], as a link has it after its `#`, is a block that moves.
    fn has(&self, anchor: &str) -> bool {
        block_of(anchor).is_some_and(|id| self.ids.contains(&id))
    }

    /// What in the moved text would name something else, or nothing, from
    /// the archive [to] with the text [merged]. The entries are never
    /// changed, so each is for the person to mend first.
    fn broken(&self, index: &VaultIndex, path: &str, to: &str, merged: &str, resolver: &LinkResolver) -> Vec<String> {
        let mut found: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        let mut say = |line: usize, what: String| found.entry(line).or_default().push(format!("{path}:{}\t{what}", line + 1));
        let title = Vault::title(path);
        let there = split_code(merged).0;
        let ids = block_ids(there.iter().map(String::as_str));
        let (own, archive) = (Parts::of(&self.text), Parts::of(merged));
        // One that names nothing today breaks nothing.
        let holds = |anchor: &str| archive.hold(anchor) || !own.hold(anchor);
        let moves = |line: usize| self.lines.get(line).is_some_and(|(_, moves)| *moves);
        for link in NoteParser::parse(&self.text).links.iter().filter(|l| moves(l.line)) {
            let anchor = link.anchor.as_deref().unwrap_or_default();
            if link.target.is_empty() {
                if !anchor.is_empty() && !holds(anchor) {
                    say(link.line, format!("[[#{anchor}]] is a part of this note that stays: write [[{title}#{anchor}]] first"));
                }
                continue;
            }
            let goes = index.resolve(&link.target, path);
            if goes.is_some() && goes != resolver.resolve(&link.target, to) {
                say(
                    link.line,
                    format!(
                        "{} goes elsewhere from {to}: write the path from the vault's folder first, or keep the archive in the note's folder",
                        link.target
                    ),
                );
            } else if goes.as_deref() == Some(path) && self.has(anchor) {
                say(link.line, format!("[[{}#{anchor}]] is in the text that moves: write [[#{anchor}]] first", link.target));
            }
        }
        for (at, (line, _)) in self.lines.iter().enumerate().filter(|(_, (_, moves))| *moves) {
            let code = INLINE_CODE.replace_all(line, "");
            for m in FRAGMENT.captures_iter(&code) {
                let anchor = percent_decode_str(&m[2]).decode_utf8_lossy().into_owned();
                if !anchor.is_empty() && !holds(&anchor) {
                    say(at, format!("(#{}) is a part of this note that stays: write a link with the note's name first", &m[2]));
                }
            }
            for m in OTHER_PATH.captures_iter(&code) {
                let written = m.get(1).or_else(|| m.get(2)).map_or("", |m| m.as_str());
                if written.contains(':') || written.starts_with('#') {
                    continue;
                }
                let target = percent_decode_str(written.split('#').next().unwrap_or(written)).decode_utf8_lossy().into_owned();
                let goes = index.resolve(&target, path);
                if goes.is_some() && goes != resolver.resolve(&target, to) {
                    say(at, format!("{written} goes elsewhere from {to}: keep the archive in the note's folder"));
                }
            }
        }
        // `[text][name]` and `[^1]` work only in the note that defines them.
        for (at, (line, moves)) in self.lines.iter().enumerate() {
            let Some(name) = DEFINITION.captures(line).map(|c| c[1].to_lowercase()) else { continue };
            let split = self.lines.iter().enumerate().any(|(i, (other, m))| i != at && m != moves && other.to_lowercase().contains(&name));
            if split {
                say(at, format!("{name} is defined on one side of the cut and used on the other"));
            }
        }
        let defined = |name: &str| there.iter().filter(|l| DEFINITION.captures(l).is_some_and(|c| c[1].to_lowercase() == name)).count();
        for (at, (line, _)) in self.lines.iter().enumerate().filter(|(_, (_, moves))| *moves) {
            if let Some(c) = DEFINITION.captures(line)
                && defined(&c[1].to_lowercase()) > 1
            {
                say(at, format!("{to} defines {} too", &c[1]));
            }
            for id in block_ids(std::iter::once(line.as_str())) {
                let stays = block_ids(self.lines.iter().filter(|(_, moves)| !moves).map(|(l, _)| l.as_str())).contains(&id);
                if stays || ids.iter().filter(|i| **i == id).count() > 1 {
                    say(at, format!("^{id} is on two blocks: give one of them another id first"));
                }
            }
        }
        found.into_values().flatten().collect()
    }

    /// The canvases and bookmarks that name a block that moves, which are
    /// JSON this command does not write.
    fn elsewhere(&self, root: &Path, index: &VaultIndex, path: &str) -> Vec<String> {
        if self.ids.is_empty() {
            return Vec::new();
        }
        let title = Vault::title(path).to_lowercase();
        let marks = Regex::new(r"\^([A-Za-z0-9-]+)").unwrap();
        let names = |text: &str| {
            let text = text.to_lowercase();
            text.contains(&title) && marks.captures_iter(&text).any(|c| self.ids.contains(&c[1]))
        };
        let mut found: Vec<String> = index
            .files
            .iter()
            .filter(|f| f.to_lowercase().ends_with(".canvas") && VaultEdits::text_within(root, f).is_some_and(|text| names(&text)))
            .map(|f| format!("{f}\tnames a block that moves: change it by hand first"))
            .collect();
        if Bookmarks::load(root).items.iter().any(|item| names(&item.to_string())) {
            found.push("the bookmarks\tname a block that moves: remove that bookmark first".to_string());
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    // Every fixture here is made up. The repository is public; the vault is not.

    const NOTE: &str = "---\nstatus: active\n---\n\nSee [[#^keel]].\n\n## History\n\n**2026-12-08** — Launched, see ![[#^paint]].\n\n**2026-11-20** — Painted. ![](./red.png) and [[Yard]] ^paint\n\n**2026-11-06** — Keel laid. [[#^paint]]\n\n^keel\n";

    fn vault(files: &[(&str, &str)]) -> (tempfile::TempDir, VaultIndex) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = root.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let index = Vault::index(root.path(), None);
        (root, index)
    }

    fn read(root: &tempfile::TempDir, path: &str) -> String {
        fs::read_to_string(root.path().join(path)).unwrap()
    }

    fn before(day: &str) -> Options<'static> {
        let cut = HistoryCut::Before(daftar_core::Day::parse(day).unwrap());
        Options { heading: "History", cut, to: None, dry_run: false }
    }

    fn everything(root: &tempfile::TempDir) -> Vec<(String, String)> {
        Vault::scan(root.path()).into_iter().map(|p| (p.clone(), fs::read_to_string(root.path().join(&p)).unwrap())).collect()
    }

    #[test]
    fn old_entries_move_and_the_links_follow() {
        let home = "[[Ship#^paint|the paint]] ![[Ships/Ship.md#^keel]] [[Ship]] [[Ship#History]] [k](Ships/Ship.md#^keel) [[Boat#^keel]] `[[Ship#^keel]]`\n";
        let (root, index) = vault(&[
            ("Ships/Ship.md", &NOTE.replace("active\n", "active\naliases: [Boat]\n")),
            ("Ships/red.png", ""),
            ("Yard.md", "x"),
            ("Home.md", home),
        ]);
        let looked = archive(root.path(), &index, "Ship", &Options { dry_run: true, ..before("2026-12-01") }).unwrap();
        assert_eq!(
            looked.lines,
            [
                "Ships/Ship.md:12\tShips/Ship History.md\t**2026-11-20** — Painted. ![](./red.png) and [[Yard]] ^paint",
                "Ships/Ship.md:14\tShips/Ship History.md\t**2026-11-06** — Keel laid. [[#^paint]]",
                "would rewrite links\tHome.md",
            ]
        );
        assert_eq!(read(&root, "Home.md"), home);
        assert!(!root.path().join("Ships/Ship History.md").exists());

        let done = archive(root.path(), &index, "Ship", &before("2026-12-01")).unwrap();
        assert_eq!((done.entries, done.words, done.to.as_str()), (2, 13, "Ships/Ship History.md"));
        assert_eq!(
            read(&root, "Ships/Ship History.md"),
            "---\narchived_from: \"[[Ship]]\"\n---\n\n## History\n\n**2026-11-20** — Painted. ![](./red.png) and [[Yard]] ^paint\n\n**2026-11-06** — Keel laid. [[#^paint]]\n\n^keel\n"
        );
        assert_eq!(
            read(&root, "Ships/Ship.md"),
            "---\nstatus: active\naliases: [Boat]\n---\n\nSee [[Ship History#^keel]].\n\n## History\n\nOlder entries: [[Ship History]]\n\n**2026-12-08** — Launched, see ![[Ship History#^paint]].\n"
        );
        assert_eq!(
            read(&root, "Home.md"),
            "[[Ship History#^paint|the paint]] ![[Ships/Ship History.md#^keel]] [[Ship]] [[Ship#History]] [k](Ships/Ship%20History.md#%5Ekeel) [[Ship History#^keel]] `[[Ship#^keel]]`\n"
        );
        // Every link goes where it went.
        let index = Vault::index(root.path(), None);
        for note in index.notes.values() {
            for link in &note.parsed.links {
                assert!(index.resolve(&link.target, &note.path).is_some(), "{}: {}", note.path, link.target);
            }
        }
        // A later run goes to the same archive, with no second link to it.
        assert_eq!(archive(root.path(), &index, "Ship", &before("2026-12-31")).unwrap().entries, 1);
        assert!(read(&root, "Ships/Ship.md").ends_with("## History\n\nOlder entries: [[Ship History]]\n"));
        assert!(
            read(&root, "Ships/Ship History.md")
                .contains("## History\n\n**2026-12-08** — Launched, see ![[Ship History#^paint]].\n\n**2026-11-20**")
        );
    }

    #[test]
    fn a_second_run_adds_to_the_archive() {
        let text = "## History\n\n**2026-12-03** c\n\n**2026-12-02** b\n\n**2026-12-01** a\n";
        let (root, index) = vault(&[("N.md", text)]);
        archive(root.path(), &index, "N", &Options { to: Some("Old/Log"), ..before("2026-12-02") }).unwrap();
        // The note says where its archive is, so `--to` is not needed again.
        let index = Vault::index(root.path(), None);
        let done = archive(root.path(), &index, "N", &before("2026-12-03")).unwrap();
        assert_eq!(done.to, "Old/Log.md");
        assert_eq!(read(&root, "N.md"), "## History\n\nOlder entries: [[Log]]\n\n**2026-12-03** c\n");
        assert_eq!(read(&root, "Old/Log.md"), "---\narchived_from: \"[[N]]\"\n---\n\n## History\n\n**2026-12-02** b\n\n**2026-12-01** a\n");
        // Nothing older is left: nothing is written.
        let before_all = everything(&root);
        let index = Vault::index(root.path(), None);
        assert_eq!(archive(root.path(), &index, "N", &before("2026-12-03")).unwrap().entries, 0);
        assert_eq!(everything(&root), before_all);
    }

    #[test]
    fn a_link_that_would_break_is_refused() {
        let refused = |files: &[(&str, &str)], to: Option<&str>| {
            let (root, index) = vault(files);
            let was = everything(&root);
            let error = archive(root.path(), &index, "Ships/Ship.md", &Options { to, ..before("2026-12-01") }).unwrap_err();
            assert_eq!(everything(&root), was);
            error
        };
        let note =
            |entry: &str| format!("## Plan\n\n[r]: x\n\nSee [^2].\n\n## History\n\n**2026-12-08** b ^new\n\n**2026-11-01** {entry}\n");
        for (entry, why) in [
            ("[[#Plan]]", "Ships/Ship.md:11\t[[#Plan]] is a part of this note that stays: write [[Ship#Plan]] first"),
            ("[p](#plan)", "(#plan) is a part of this note that stays"),
            ("[[Ship#^a]] ^a", "write [[#^a]] first"),
            ("[text][r]", "[r] is defined on one side of the cut"),
            ("x\n\n[^2]: a foot", "[^2] is defined on one side of the cut"),
            ("x ^new", "^new is on two blocks"),
        ] {
            let error = refused(&[("Ships/Ship.md", &note(entry))], None);
            assert!(error.contains(why), "{entry}: {error}");
        }
        // A link that names nothing today is no reason.
        let (root, index) = vault(&[("Ships/Ship.md", &note("[[#Gone]] [x](#gone)"))]);
        assert_eq!(archive(root.path(), &index, "Ship", &before("2026-12-01")).unwrap().entries, 1);
        // Another folder: what is written from the note's folder is lost there.
        for entry in ["![](./red.png)", "![[red.png]] [x](Sub/A.md)", "<img src=\"red.png\">"] {
            let files = [
                ("Ships/Ship.md", &*note(entry)),
                ("Ships/red.png", ""),
                ("Ships/Sub/A.md", ""),
                ("Old/red.png", ""),
                ("Old/Sub/A.md", ""),
            ];
            assert!(refused(&files, Some("Old/Ship log")).contains("goes elsewhere from Old/Ship log.md"), "{entry}");
        }
        // A canvas is not rewritten.
        let canvas = r##"{"nodes":[{"id":"1","type":"file","file":"Ships/Ship.md","subpath":"#^a"}]}"##;
        assert!(refused(&[("Ships/Ship.md", &note("x ^a")), ("B.canvas", canvas)], None).contains("B.canvas\tnames a block"));
        // The new name would take the links of a note that has it.
        let files = [("Ships/Ship.md", &*note("x")), ("Old/Ship History.md", "x"), ("Ships/A.md", "[[Ship History]]")];
        assert!(refused(&files, None).contains("Ships/A.md:1\t[[Ship History]] would go to Ships/Ship History.md"));
        for to in ["Ships/Ship", "../out", ".daftar/x", "/x", "a.png/"] {
            refused(&[("Ships/Ship.md", &note("x"))], Some(to));
        }
    }

    #[test]
    fn a_write_that_fails_leaves_the_vault_as_it_was() {
        let (root, _) = vault(&[("N.md", "now"), ("L.md", "links")]);
        let file = |path: &str, before: Option<&str>, after: &str| Write {
            path: path.into(),
            before: before.map(String::from),
            after: after.into(),
        };
        let was = everything(&root);
        // The note changed since it was read: the archive and the links are put back.
        let writes = [file("N History.md", None, "old"), file("L.md", Some("links"), "new links"), file("N.md", Some("then"), "short")];
        let error = write(root.path(), &writes).unwrap_err();
        assert_eq!(error, "N.md: the text is not on that line any more; nothing was archived");
        assert_eq!(everything(&root), was);
        // The archive cannot be written: the note is not touched.
        let writes = [file("N.md/N History.md", None, "old"), file("N.md", Some("now"), "short")];
        assert!(write(root.path(), &writes).unwrap_err().ends_with("nothing was archived"));
        assert_eq!(everything(&root), was);
    }
}
