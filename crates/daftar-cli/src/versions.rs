//! `check --versions <file>`: a note whose current state names an older
//! version of something than the one that is out (`old-version`,
//! `docs/specs/old-versions.md`). The caller knows the real versions and
//! gives them as JSON, `{"daftar-cli": "0.42.0"}`: the audit asks no server
//! and runs nothing, and a vault has no say in what it reads. Only what a
//! note says of now is read: its properties, its introduction and its
//! `**Where it stands (…):**` paragraph. A history, and a sentence that
//! gives its day, are right to name an old version.

use std::path::Path;
use std::sync::LazyLock;

use daftar_core::{FrontMatter, Vault};
use regex::Regex;

use crate::memory::{DAY, ENTRY, QUOTED, STATUS};

/// Between a name and its version: the end of a link or of emphasis, then
/// a space, `:`, `=` or `@`, and at most a few small words.
static AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[`*_\]]*(?:\([^)\s]*\))?(?:\s*[:=@]\s*|\s+)(?:(?:is|now|at|on|runs|version|release)\s+){0,3}[`*_(\x22']*[vV]?(\d+(?:\.\d+)+)(-[0-9A-Za-z][0-9A-Za-z.]*)?",
    )
    .unwrap()
});
/// After a version that is a bound, one end of a change, or no version but an amount.
static BOUND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[0-9A-Za-z%]|[`*_)\]]*\s*(?:\+|→|->|–|%|(?:or|and)\s+(?:later|newer|above|higher|up)\b|to\b|[KMGT]i?B\b))").unwrap()
});
/// Before a name, a word that makes its version a bound or a thing of the past.
static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\b(?:since|before|until|till|from|after|in|with|than|as of|least|minimum|below|above|needs?|requires?|was|replaced|replaces)|[<>≤≥]=?)[\s`*_\[(]*$").unwrap()
});
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?][)*_\x22”]*\s").unwrap());
static STRUCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"~~[^~]*~~").unwrap());

/// The versions that are out, by the name a note writes.
#[derive(Debug, Clone, Default)]
pub struct Versions(Vec<(String, String)>);

impl Versions {
    pub fn read(file: &Path) -> Result<Versions, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// `{"name": "version"}`; a `v` before a version is as none.
    fn parse(text: &str) -> Result<Versions, String> {
        let map: std::collections::BTreeMap<String, String> =
            serde_json::from_str(text).map_err(|e| format!("not a JSON object of names and versions: {e}"))?;
        let mut names = Vec::new();
        for (name, version) in map {
            let plain = version.trim().trim_start_matches(['v', 'V']).to_string();
            if name.trim().is_empty() || numbers(&plain).is_none() {
                return Err(format!("“{name}”: “{version}” is not a version, as 1.2.3"));
            }
            names.push((name.trim().to_string(), plain));
        }
        // The longest first: `Daftar for Linux 0.3` is not a version of `Linux`.
        names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        Ok(Versions(names))
    }

    /// The old versions the note at [path] with [text] names as current:
    /// each line, from 1, and what it says.
    pub fn problems(&self, path: &str, text: &str) -> Vec<(usize, String)> {
        let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
        let front = FrontMatter::parse(&lines);
        // The archive of a history is all past.
        if !front.values("archived_from").is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        let title = Vault::title(path);
        let aliases = [front.values("aliases"), front.values("alias")].concat();
        let own = self.0.iter().find(|(name, _)| *name == title || aliases.contains(name));
        for at in current(&lines, front.line_count) {
            // `version: 1.2` is the version of what the note is about.
            if at < front.line_count
                && let Some((name, now)) = own
                && let Some(value) = lines[at].strip_prefix("version:")
            {
                let value = value.trim().trim_matches(['"', '\'']).trim_start_matches(['v', 'V']);
                if older(value, now) {
                    found.push((at + 1, said(name, value, now)));
                }
                continue;
            }
            let blanked = |text: &str, what: &Regex| what.replace_all(text, |c: &regex::Captures| " ".repeat(c[0].len())).into_owned();
            let line = blanked(&blanked(lines[at], &STRUCK), &STATUS);
            // A version is often in a code span; what is quoted is someone else's.
            let line = if at < front.line_count { line } else { blanked(&line.replace('`', "*"), &QUOTED) };
            let mut taken = Vec::new();
            for (name, now) in &self.0 {
                for (start, _) in line.match_indices(name.as_str()) {
                    let (before, after) = (&line[..start], &line[start + name.len()..]);
                    if before.ends_with(|c: char| c.is_alphanumeric() || "_-./@#".contains(c)) || BEFORE.is_match(before) {
                        continue;
                    }
                    let Some(m) = AFTER.captures(after) else { continue };
                    let end = start + name.len() + m[0].len();
                    if taken.contains(&end) {
                        continue;
                    }
                    taken.push(end);
                    let version = format!("{}{}", &m[1], m.get(2).map_or("", |m| m.as_str().trim_end_matches('.')));
                    // `0.39 was released on 2026-12-16` is as true today: it says its day.
                    if !BOUND.is_match(&line[end..]) && !DAY.is_match(sentence(&line, start, end)) && older(&version, now) {
                        found.push((at + 1, said(name, &version, now)));
                    }
                }
            }
        }
        found
    }
}

/// The sentence of [line] that holds [from]..[to].
fn sentence(line: &str, from: usize, to: usize) -> &str {
    let start = SENTENCE_END.find_iter(&line[..from]).last().map_or(0, |m| m.end());
    let end = SENTENCE_END.find(&line[to..]).map_or(line.len(), |m| to + m.start());
    &line[start..end]
}

fn said(name: &str, version: &str, now: &str) -> String {
    format!("names {name} {version} as current, but {now} is out: write the state again")
}

/// The lines, from 0, that say what is so now: the front matter, the
/// introduction (to the first heading that is no title, or the first dated
/// entry) and the state paragraph. Code and quotes are left out.
fn current(lines: &[&str], body: usize) -> Vec<usize> {
    let mut found: Vec<usize> = (1..body.saturating_sub(1)).collect();
    let (mut intro, mut state, mut fence) = (true, false, false);
    let mut text = false;
    for (at, line) in lines.iter().enumerate().skip(body) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence || trimmed.is_empty() {
            state = state && fence;
            continue;
        }
        if STATUS.is_match(line) {
            state = true;
        } else if ENTRY.is_match(line) {
            (intro, state) = (false, false);
        } else if line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
            // The note's title is before its introduction.
            intro = intro && !text && line.starts_with("# ");
            state = false;
            text = true;
            continue;
        }
        text = true;
        if (intro || state) && !trimmed.starts_with('>') {
            found.push(at);
        }
    }
    found
}

/// The numbers of `1.2.3`, without what follows a `-` or a `+`.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split(['-', '+']).next()?.split('.').map(|part| part.parse().ok()).collect()
}

/// Whether [version] is before [now], in as many numbers as both have:
/// `0.42` is not older than `0.42.3`. A pre-release is before its release.
fn older(version: &str, now: &str) -> bool {
    let (Some(a), Some(b)) = (numbers(version), numbers(now)) else { return false };
    let shared = a.len().min(b.len());
    a[..shared] < b[..shared] || (a == b && version.contains('-') && !now.contains('-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every fixture here is made up. The repository is public; the vault is not.

    fn found(text: &str) -> Vec<usize> {
        let versions = Versions::parse(r#"{"ship-cli": "v1.10.0", "Ship": "2.0.1", "Ship for Sea": "3.1", "Sea": "9.9"}"#).unwrap();
        versions.problems("Tools/ship-cli.md", text).into_iter().map(|(line, _)| line).collect()
    }

    #[test]
    fn an_old_version_in_the_current_state_is_found() {
        for old in [
            "ship-cli 1.9.2 is out.",
            "It has `ship-cli` v1.9 and more.",
            "**ship-cli**: 1.9.2",
            "[[Tools/ship-cli|ship-cli]] is at version 1.9.2.",
            "[ship-cli](https://example.com/x) (1.9.2)",
            "ship-cli 1.10.0-rc1",
            "Ship for Sea 3.0",
            "**Where it stands (2026-12-08):** ship-cli 1.9.2 is out. It came on 2026-12-01.",
            "---\nversion: \"1.9.2\"\n---",
            "---\nuses: ship-cli 1.9.2\n---",
            "# Title\n\nship-cli 1.9.2",
        ] {
            assert_eq!(found(old).len(), 1, "{old}");
        }
        let versions = Versions::parse(r#"{"ship-cli": "v1.10.0"}"#).unwrap();
        assert_eq!(
            versions.problems("A.md", "Now ship-cli 1.9."),
            [(1, "names ship-cli 1.9 as current, but 1.10.0 is out: write the state again".to_string())]
        );
    }

    #[test]
    fn what_is_current_or_no_claim_of_now_is_not() {
        for fine in [
            "ship-cli 1.10.0, ship-cli 1.10 and ship-cli 1.11.0",
            "ship-cli 1.9 or later",
            "ship-cli 1.9+",
            "It needs ship-cli 1.9.",
            "Fixed in ship-cli 1.9.2.",
            "Since `ship-cli` 1.9 it floats.",
            "ship-cli 1.9 → 1.10",
            "from ship-cli 1.8 to 1.10",
            "my-ship-cli 1.9, ship-cli-extra 1.9, x/ship-cli 1.9",
            "ship-cli 1.5 GB, Ship 1.5%",
            "As of ship-cli 1.9 it floats.",
            "Built. On 2026-12-01 ship-cli 1.9 was out, and all was well.",
            "She wrote \"ship-cli 1.9\".",
            "~~ship-cli 1.9~~",
            "> ship-cli 1.9",
            "```\nship-cli 1.9\n```",
            "ship-cli has 3 parts; 1.9 is a number.",
            "Ship for Sea 3.1",
            "## Setup\n\nship-cli 1.9",
            "---\narchived_from: \"[[A]]\"\n---\n\nship-cli 1.9",
        ] {
            assert!(found(fine).is_empty(), "{fine}");
        }
    }

    #[test]
    fn a_history_may_name_an_old_version() {
        let note = "Intro.\n\n## Now\n\nship-cli 1.9\n\n**Where it stands (2026-12-08):** Runs ship-cli 1.9.2.\nAnd Ship 1.0.\n\nship-cli 1.9\n\n## History\n\n**2026-12-01** — ship-cli 1.8 is out.\n";
        assert_eq!(found(note), [7, 8]);
        assert_eq!(found("ship-cli 1.9\n\n**2026-12-01** — ship-cli 1.8\n\nship-cli 1.7\n"), [1]);
    }

    #[test]
    fn a_file_that_is_no_list_of_versions_is_an_error() {
        for bad in ["[]", "{\"a\": 1}", "{\"a\": \"latest\"}", "{\"\": \"1.0\"}", "x"] {
            assert!(Versions::parse(bad).is_err(), "{bad}");
        }
        assert!(Versions::read(Path::new("/no/such/file.json")).unwrap_err().contains("/no/such/file.json"));
    }
}
