//! The part of a vault an agent is served (`docs/specs/agent-scope.md`):
//! the folders and files it is given, less the ones kept from it.
//!
//! A scope is put on a vault for the whole process (`AgentScope::confine`),
//! not passed to each caller: the walk of the files, the reading of the
//! notes and `VaultEdits::within`, which every write goes through, ask it by
//! the vault's folder. So a function that builds an index of its own, or a
//! tool added later, is held to it without knowing of it. It is never taken
//! off: a second scope on the same vault only narrows the first.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

use crate::Vault;
use crate::text::slugs;

/// What a profile gives an agent: a path is in it when an `include` is the
/// path or a folder above it, and no `exclude` is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentScope {
    include: Vec<String>,
    /// Folded, as `exclude` is compared without case.
    exclude: Vec<String>,
}

/// The scopes on the vaults this process has confined, by their folder.
static CONFINED: RwLock<BTreeMap<PathBuf, Vec<AgentScope>>> = RwLock::new(BTreeMap::new());

impl AgentScope {
    /// The scope of these vault paths, each a folder or a file; what is
    /// wrong with the first that is no such path. With no `include` there is
    /// no scope: it never means the whole vault.
    pub fn new(include: &[String], exclude: &[String]) -> Result<AgentScope, String> {
        if include.is_empty() {
            return Err("include names nothing: give the folders the agent may use".into());
        }
        let paths = |key: &str, list: &[String]| -> Result<Vec<String>, String> {
            list.iter().map(|path| rule(path).ok_or_else(|| format!("{key} has {path:?}, which is not a path in the vault"))).collect()
        };
        Ok(AgentScope {
            include: paths("include", include)?,
            exclude: paths("exclude", exclude)?.iter().map(|path| folded(path)).collect(),
        })
    }

    /// The folders and files given, as they are written.
    pub fn include(&self) -> &[String] {
        &self.include
    }

    /// Whether [path], a vault path, is in the scope. Whole parts are
    /// compared, so `Companies/Acme` does not hold `Companies/Acme2`. On a
    /// disk that ignores case, a path in another case names the same file,
    /// so each list is compared the way that gives less: `include` with
    /// case, `exclude` without. A path with `..`, a hidden folder or
    /// `.daftar.toml` is never in it.
    pub fn holds(&self, path: &str) -> bool {
        let path = slugs::normalize(path);
        if !is_plain(&path) {
            return false;
        }
        let without_case = folded(&path);
        self.include.iter().any(|given| is_under(&path, given)) && !self.exclude.iter().any(|kept| is_under(&without_case, kept))
    }

    /// The first rule that names nothing in the vault at [root], which is a
    /// mistake in the profile: a mistyped `exclude` would keep nothing back.
    /// A symbolic link is no folder of the vault, as the index follows none.
    pub fn names_nothing(&self, root: &Path) -> Option<String> {
        let missing = |list: &[String], key: &str, same: fn(&str) -> String| {
            list.iter().find(|path| !exists(root, path, same)).map(|path| format!("{key} has {path:?}, which the vault does not have"))
        };
        missing(&self.include, "include", slugs::normalize).or_else(|| missing(&self.exclude, "exclude", folded))
    }

    /// Holds this process to the scope in the vault at [root], from now to
    /// its end, on top of any scope the vault has already.
    pub fn confine(&self, root: &Path) {
        let mut confined = CONFINED.write().unwrap_or_else(PoisonError::into_inner);
        let scopes = confined.entry(canonical(root)).or_default();
        if !scopes.contains(self) {
            scopes.push(self.clone());
        }
    }
}

/// The scopes on one vault, as they are now: what the walk and the writes ask.
#[derive(Debug, Clone)]
pub struct Confines(Option<Vec<AgentScope>>);

impl Confines {
    /// The scopes on the vault at [root]; a folder inside a confined vault,
    /// taken for a vault of its own, has nothing in it.
    pub fn of(root: &Path) -> Confines {
        let confined = CONFINED.read().unwrap_or_else(PoisonError::into_inner);
        if confined.is_empty() {
            return Confines(None);
        }
        let root = canonical(root);
        if let Some(scopes) = confined.get(&root) {
            return Confines(Some(scopes.clone()));
        }
        let nothing = || vec![AgentScope { include: Vec::new(), exclude: Vec::new() }];
        Confines(root.ancestors().any(|above| confined.contains_key(above)).then(nothing))
    }

    /// Whether the vault has a scope at all.
    pub fn any(&self) -> bool {
        self.0.is_some()
    }

    /// Whether every scope holds [path]; any path when there is none.
    pub fn hold(&self, path: &str) -> bool {
        self.0.as_ref().is_none_or(|scopes| scopes.iter().all(|scope| scope.holds(path)))
    }

    /// Whether [folder] is in every scope or above a part of it, so that its
    /// name says nothing the paths in the scope do not.
    pub fn show_folder(&self, folder: &str) -> bool {
        let above = |scope: &AgentScope| scope.include.iter().any(|given| is_under(given, folder));
        self.0.as_ref().is_none_or(|scopes| scopes.iter().all(|scope| scope.holds(folder) || above(scope)))
    }
}

/// [path] as a rule keeps it: with no `/` at its end; none when it is no
/// plain path in the vault.
fn rule(path: &str) -> Option<String> {
    let path = slugs::normalize(path);
    let path = path.strip_suffix('/').unwrap_or(&path);
    (path.trim() == path && is_plain(path)).then(|| path.to_string())
}

/// A relative path of whole names, none of them hidden, `.`, `..` or empty.
/// A `\` parts names on Windows, so no name in a scope has one.
fn is_plain(path: &str) -> bool {
    !path.contains(['\\', '\0']) && path.split('/').all(|part| !part.is_empty()) && Vault::counts(path)
}

/// [path] is [folder] or in it, by whole parts.
fn is_under(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Without case as a disk compares: through upper case too, so `ſ` is `s`.
fn folded(path: &str) -> String {
    slugs::normalize(path).to_uppercase().to_lowercase()
}

/// Whether [path] is in the folder [at], each name compared by [same], with
/// no symbolic link on the way.
fn exists(at: &Path, path: &str, same: fn(&str) -> String) -> bool {
    let (name, rest) = path.split_once('/').map_or((path, None), |(name, rest)| (name, Some(rest)));
    let Ok(entries) = std::fs::read_dir(at) else { return false };
    entries.filter_map(Result::ok).any(|entry| {
        entry.file_name().to_str().is_some_and(|found| same(found) == same(name))
            && entry.file_type().is_ok_and(|kind| !kind.is_symlink())
            && rest.is_none_or(|rest| exists(&entry.path(), rest, same))
    })
}

fn canonical(root: &Path) -> PathBuf {
    root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{QuickCapture, VaultEdits};
    use std::fs;

    fn scope(include: &[&str], exclude: &[&str]) -> Result<AgentScope, String> {
        let list = |paths: &[&str]| paths.iter().map(ToString::to_string).collect::<Vec<_>>();
        AgentScope::new(&list(include), &list(exclude))
    }

    #[test]
    fn a_scope_holds_whole_parts_of_a_path() {
        let work = scope(&["Companies/Acme", "Tasks/Acme.md"], &["Companies/Acme/Private"]).unwrap();
        for path in ["Companies/Acme", "Companies/Acme/Acme.md", "Companies/Acme/a/b.md", "Companies/Acme/Private.md", "Tasks/Acme.md"] {
            assert!(work.holds(path), "{path}");
        }
        for path in [
            "",
            "Companies",
            "Companies/Acme2/x.md",
            "Companies/Acme.md",
            "Tasks/Acme.md2",
            "Bank/x.md",
            // `exclude` wins, in any case; `include` keeps its case.
            "Companies/Acme/Private/x.md",
            "Companies/Acme/PRIVATE/x.md",
            "Companies/Acme/private",
            "companies/acme/x.md",
            // No path that leaves the scope by its words.
            "/Companies/Acme/x.md",
            "Companies/Acme/../../Bank/x.md",
            "Companies/Acme/./x.md",
            "Companies/Acme//x.md",
            "Companies/Acme/..\\..\\Bank\\x.md",
            // Never the settings, nor a hidden folder.
            ".daftar.toml",
            "Companies/Acme/.daftar.toml",
            "Companies/Acme/.git/config",
        ] {
            assert!(!work.holds(path), "{path}");
        }
        // A name written with combining marks is the same name.
        assert!(scope(&["Caf\u{e9}"], &[]).unwrap().holds("Cafe\u{301}/x.md"));
        assert!(!scope(&["A"], &["A/Caf\u{e9}"]).unwrap().holds("A/CAFE\u{301}/x.md"));
        assert!(!scope(&["A"], &["A/Secrets"]).unwrap().holds("A/\u{17f}ecrets/x.md"));
    }

    #[test]
    fn a_rule_that_is_no_path_is_refused() {
        assert!(scope(&[], &[]).is_err());
        for bad in ["", "/", ".", "..", "/Bank", "A/../B", "A//B", " A", ".git", "A/.hidden", "A\\B", "./A"] {
            assert!(scope(&[bad], &[]).is_err(), "{bad:?}");
            assert!(scope(&["A"], &[bad]).is_err(), "{bad:?}");
        }
        assert_eq!(scope(&["A/B/"], &[]).unwrap().include(), ["A/B"]);
    }

    #[test]
    fn a_rule_that_names_nothing_is_found() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("Work/Private")).unwrap();
        let nothing = |include: &str, exclude: &[&str]| scope(&[include], exclude).unwrap().names_nothing(root.path());
        assert_eq!(nothing("Work", &["Work/private"]), None);
        assert!(nothing("work", &[]).unwrap().contains("include"));
        assert!(nothing("Work", &["Work/Privat"]).unwrap().contains("exclude"));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("Work", root.path().join("Link")).unwrap();
            assert!(nothing("Link", &[]).is_some());
        }
    }

    #[test]
    fn a_confined_vault_is_walked_read_and_written_only_in_its_scope() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        for (path, text) in [("Work/A.md", "See [[B]]."), ("Work/Private/P.md", "p"), ("Bank/B.md", "[[A]]"), (".daftar.toml", "")] {
            fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            fs::write(root.join(path), text).unwrap();
        }
        fs::create_dir_all(root.join("Bank/Empty")).unwrap();
        assert!(!Confines::of(root).any() && VaultEdits::within(root, "Bank/B.md").is_some());
        let whole = Vault::index(root, None);
        scope(&["Work"], &["Work/Private"]).unwrap().confine(root);

        let index = Vault::index(root, None);
        assert_eq!(index.files.iter().collect::<Vec<_>>(), ["Work/A.md"]);
        assert!(index.empty_folders.is_empty() || index.empty_folders.iter().all(|f| f.starts_with("Work")));
        assert!(index.backlinks("Work/A.md").is_empty() && index.resolve("B", "Work/A.md").is_none());
        // An index from before drops what is out of the scope, and an update never brings it back.
        let updated = Vault::update(&whole, &whole.files, root, None);
        assert_eq!(updated.files, index.files);
        assert!(Vault::read("Bank/B.md", root).is_none() && Vault::scan(&root.join("Bank")).is_empty());

        assert!(VaultEdits::text_within(root, "Bank/B.md").is_none());
        for path in ["Bank/B.md", "Bank/New.md", "Work/Private/P.md", "Work/../Bank/B.md", ".daftar.toml", "bank/B.md"] {
            assert!(VaultEdits::within(root, path).is_none(), "{path}");
            assert!(VaultEdits::create(path, root, "x").is_err(), "{path}");
            assert!(VaultEdits::apply(path, root, |_| Ok("x".into())).is_err(), "{path}");
            assert!(VaultEdits::delete(path, root).is_err(), "{path}");
        }
        assert!(!root.join("Bank/New.md").exists());
        assert_eq!(fs::read_to_string(root.join("Bank/B.md")).unwrap(), "[[A]]");
        let (day, clock) = (crate::Day::today(), crate::Clock::now());
        let refused = QuickCapture::capture(root, "Bank/B", "", "x", day, clock).unwrap_err();
        assert!(!refused.contains("Bank"), "{refused}");
        assert!(QuickCapture::capture(root, "Work/A", "", "x", day, clock).is_ok());

        // A link in the scope that leads out of it is not followed.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("../Bank", root.join("Work/Out")).unwrap();
            std::os::unix::fs::symlink("../Bank/B.md", root.join("Work/Out.md")).unwrap();
            for path in ["Work/Out/B.md", "Work/Out/New.md", "Work/Out.md"] {
                assert!(VaultEdits::within(root, path).is_none(), "{path}");
            }
            assert_eq!(Vault::scan(root), index.files);
        }

        // A second scope narrows the first, and never widens it.
        scope(&["Work", "Bank"], &[]).unwrap().confine(root);
        assert_eq!(Vault::scan(root), index.files);
        scope(&["Bank"], &[]).unwrap().confine(root);
        assert!(Vault::scan(root).is_empty());
    }
}
