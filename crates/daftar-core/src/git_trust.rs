//! Whether git may run in a folder opened as a vault
//! (`docs/specs/git-trust.md`; `GitTrust.swift` on the Mac). `git clone`
//! never brings a `.git/config` or a hook, but a folder that came as an
//! archive, on a disk or over a file sync brings its whole `.git`, and there
//! `core.fsmonitor`, `core.sshCommand`, a filter or a hook runs a program at
//! the first `git status`. The app asks the person before it runs git in
//! such a folder: `untrusted_local_config` says what to show, and `trust`
//! keeps the answer in Daftar's state folder, never in the vault, as a hash
//! of each thing found, so what is new or changed asks again.
//!
//! The list is of what is harmless, not of what is dangerous: git gets new
//! keys that name a program, and a key not known here is asked about.
//! `daftar-cli` does not ask: it runs git as a terminal does.

use std::collections::{BTreeSet, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

/// The keys that run nothing, whatever their value: the Mac's list.
const PLAIN: [&str; 59] = [
    "core.repositoryformatversion",
    "core.filemode",
    "core.bare",
    "core.logallrefupdates",
    "core.ignorecase",
    "core.precomposeunicode",
    "core.symlinks",
    "core.autocrlf",
    "core.eol",
    "core.safecrlf",
    "core.quotepath",
    "core.untrackedcache",
    "core.trustctime",
    "core.checkstat",
    "core.compression",
    "core.loosecompression",
    "core.bigfilethreshold",
    "core.excludesfile",
    "core.attributesfile",
    "core.sparsecheckout",
    "core.sparsecheckoutcone",
    "core.longpaths",
    "core.abbrev",
    "core.whitespace",
    "core.commentchar",
    "core.preloadindex",
    "core.splitindex",
    "core.commitgraph",
    "core.multipackindex",
    "core.sharedrepository",
    "extensions.objectformat",
    "extensions.refstorage",
    "user.name",
    "user.email",
    "user.signingkey",
    "user.useconfigonly",
    "commit.gpgsign",
    "tag.gpgsign",
    "gpg.format",
    "pull.rebase",
    "pull.ff",
    "push.default",
    "push.autosetupremote",
    "push.followtags",
    "fetch.prune",
    "fetch.prunetags",
    "rebase.autostash",
    "rebase.autosquash",
    "merge.conflictstyle",
    "rerere.enabled",
    "rerere.autoupdate",
    "init.defaultbranch",
    "gc.auto",
    "maintenance.auto",
    "maintenance.strategy",
    "index.version",
    "feature.manyfiles",
    "status.showuntrackedfiles",
    "lfs.repositoryformatversion",
];
/// The keys of a branch and of a remote that run nothing.
const BRANCH: [&str; 6] = ["merge", "rebase", "description", "vscode-merge-base", "gh-merge-base", "github-pr-owner-number"];
const REMOTE: [&str; 8] = ["fetch", "push", "tagopt", "prune", "prunetags", "skipfetchall", "skipdefaultupdate", "gh-resolved"];

/// The keys of the local git config of the vault at [root] that are not
/// known to be harmless, each once, its own hooks as `hooks/<name>` and the
/// repositories inside it as `repository <folder>`: empty for a plain clone,
/// and for a folder that is no repository. Nothing the config names is run
/// to read it.
pub fn untrusted_local_config(root: &Path) -> Vec<String> {
    let mut keys: Vec<String> = found(root).into_iter().map(|(key, _)| key).collect();
    keys.dedup();
    keys
}

/// Whether git may run in the vault at [root]: nothing was found there, or
/// the person trusted all of it as it is now.
pub fn is_trusted(root: &Path) -> bool {
    is_trusted_in(root, &state_file(root))
}

/// Keeps that the person trusts what is found in the vault at [root] now,
/// beside what they trusted there before.
pub fn trust(root: &Path) -> io::Result<()> {
    trust_in(root, &state_file(root))
}

fn is_trusted_in(root: &Path, state: &Path) -> bool {
    let found = found(root);
    found.is_empty() || {
        let kept = kept(state);
        found.iter().all(|item| kept.contains(&digest(root, item)))
    }
}

fn trust_in(root: &Path, state: &Path) -> io::Result<()> {
    let mut kept = kept(state);
    kept.extend(found(root).iter().map(|item| digest(root, item)));
    if let Some(folder) = state.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(state, serde_json::json!({ "accepted": kept }).to_string())
}

/// The hashes in the file [state]; a file that cannot be read trusts nothing.
fn kept(state: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(state).unwrap_or_default();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    json["accepted"].as_array().into_iter().flatten().filter_map(|hash| hash.as_str().map(String::from)).collect()
}

/// One file for each vault, by its real path, in Daftar's state folder.
fn state_file(root: &Path) -> PathBuf {
    crate::reading_places::state_file(&real(root), "git-trust")
}

fn real(root: &Path) -> PathBuf {
    root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
}

/// SHA-256 of the vault's path and of one thing found there, the parts told
/// apart by their lengths. A hash, since a value may hold a password.
fn digest(root: &Path, (key, value): &(String, Vec<u8>)) -> String {
    let mut hasher = Sha256::new();
    for part in [real(root).to_string_lossy().as_bytes(), key.as_bytes(), value] {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What is not known to be harmless, in order: a config key with its value,
/// a hook with its text, a repository inside this one.
fn found(root: &Path) -> Vec<(String, Vec<u8>)> {
    // A work tree may have a config of its own, and either may include files.
    let lists = ["--local", "--worktree"].map(|scope| ask(root, &["config", scope, "--includes", "--list", "-z"]).unwrap_or_default());
    // A key written with no `=` has no value, which git reads as true.
    let entries: Vec<(&str, &str)> = lists
        .iter()
        .flat_map(|list| list.split('\0'))
        .filter(|entry| !entry.is_empty())
        .map(|entry| entry.split_once('\n').unwrap_or((entry, "true")))
        .collect();
    let keys: HashSet<&str> = entries.iter().map(|(key, _)| *key).collect();
    let mut found: Vec<(String, Vec<u8>)> = entries
        .iter()
        .filter(|(key, value)| !is_harmless(key, value, &keys))
        .map(|(key, value)| (key.to_string(), value.as_bytes().to_vec()))
        .collect();
    found.extend(hooks(root));
    found.extend(repositories(root));
    found.sort();
    found.dedup();
    found
}

/// Whether [key], as git prints it (its section and its name in small
/// letters), runs nothing with [value], in a config of [keys].
fn is_harmless(key: &str, value: &str, keys: &HashSet<&str>) -> bool {
    // A remote with no address of its own is a folder of that name.
    let is_remote = |name: &str| name == "." || keys.contains(format!("remote.{name}.url").as_str());
    if PLAIN.contains(&key) || key.starts_with("daftar.") {
        return true;
    }
    match key {
        // Git's own watcher; any other value is a program.
        "core.fsmonitor" => return ["true", "false"].contains(&value),
        "remote.pushdefault" => return is_remote(value),
        _ => {}
    }
    let Some((section, name)) = key.split_once('.').and_then(|(section, rest)| Some((section, rest.rsplit_once('.')?.1))) else {
        return false;
    };
    match section {
        "branch" => BRANCH.contains(&name) || (["remote", "pushremote"].contains(&name) && is_remote(value)),
        "remote" => REMOTE.contains(&name) || (["url", "pushurl"].contains(&name) && is_address(value)),
        _ => false,
    }
}

/// `git@github.com:you/notes.git`, and neither `<helper>::…`, which runs a
/// program, nor the address of a protocol not named here.
static SCP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._][A-Za-z0-9._@-]*:(?:[^:/]|/(?:[^/]|$))").unwrap());

/// Whether [url] is the address of another computer, by a protocol git
/// speaks itself. A folder's path is not: a push to it runs that folder's
/// hooks here.
fn is_address(url: &str) -> bool {
    let lowered = url.to_lowercase();
    ["https://", "http://", "ssh://", "git://"].iter().any(|protocol| lowered.starts_with(protocol)) || SCP.is_match(url)
}

/// The repositories inside the work tree, submodules or not: git runs a git
/// of its own in each, by that one's config.
fn repositories(root: &Path) -> Vec<(String, Vec<u8>)> {
    let Some(top) = ask(root, &["rev-parse", "--show-toplevel"]) else { return Vec::new() };
    let top = Path::new(top.trim_end_matches(['\r', '\n']));
    let mut found = Vec::new();
    let mut walk = WalkDir::new(top).min_depth(1).into_iter();
    while let Some(entry) = walk.next() {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_dir() {
            continue;
        }
        if entry.file_name().eq_ignore_ascii_case(".git") {
            walk.skip_current_dir();
        } else if entry.path().join(".git").exists() {
            let folder = entry.path().strip_prefix(top).unwrap_or_else(|_| entry.path());
            found.push((format!("repository {}", folder.to_string_lossy()), Vec::new()));
            walk.skip_current_dir();
        }
    }
    found
}

/// The hooks in the repository's own folder that git would run. A hooks
/// folder elsewhere is one the person's own config names, or the
/// repository's `core.hooksPath`, which is found as a key.
fn hooks(root: &Path) -> Vec<(String, Vec<u8>)> {
    let folder = |arguments: &[&str]| root.join(ask(root, arguments)?.trim_end_matches(['\r', '\n'])).canonicalize().ok();
    let (Some(own), Some(hooks)) = (folder(&["rev-parse", "--git-common-dir"]), folder(&["rev-parse", "--git-path", "hooks"])) else {
        return Vec::new();
    };
    if !hooks.starts_with(own) {
        return Vec::new();
    }
    let Ok(files) = std::fs::read_dir(hooks) else { return Vec::new() };
    files
        .flatten()
        .filter(|file| runs(&file.path()))
        .map(|file| (format!("hooks/{}", file.file_name().to_string_lossy()), std::fs::read(file.path()).unwrap_or_default()))
        .collect()
}

/// Whether git would run [file] as a hook: not one of its samples, and, but
/// on Windows, executable.
fn runs(file: &Path) -> bool {
    if file.extension().is_some_and(|extension| extension == "sample") {
        return false;
    }
    let Ok(metadata) = file.metadata() else { return false };
    #[cfg(unix)]
    let executable = std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let executable = true;
    metadata.is_file() && executable
}

/// What git answers in [root]. Only for `config` and `rev-parse`, which
/// read the config and the folders and start no other program.
fn ask(root: &Path, arguments: &[&str]) -> Option<String> {
    let output =
        Command::new("git").arg("-C").arg(root).args(arguments).stdin(Stdio::null()).env("GIT_TERMINAL_PROMPT", "0").output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, arguments: &[&str]) {
        let output = Command::new("git").arg("-C").arg(root).args(arguments).output().unwrap();
        assert!(output.status.success(), "git {arguments:?}: {}", String::from_utf8_lossy(&output.stderr));
    }

    /// A repository as `git clone` leaves it, and a file for its trust.
    fn repository() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("vault");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        let state = base.path().join("state/trust.json");
        (base, root, state)
    }

    #[test]
    fn a_plain_clone_has_nothing_to_ask_about() {
        let (base, root, state) = repository();
        for (key, value) in [
            ("user.email", "test@example.com"),
            ("remote.origin.url", "git@example.com:notes.git"),
            ("remote.six.url", "ssh://git@[::1]/notes.git"),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("remote.origin.pushurl", "https://example.com/notes.git"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/main"),
            ("core.fsmonitor", "true"),
            ("pull.rebase", "true"),
            ("daftar.readonly", "true"),
        ] {
            git(&root, &["config", key, value]);
        }
        assert_eq!(untrusted_local_config(&root), [] as [&str; 0]);
        assert!(is_trusted_in(&root, &state));
        // Nor a folder that is no repository.
        assert_eq!(untrusted_local_config(base.path()), [] as [&str; 0]);
    }

    #[test]
    fn every_other_key_is_named_once() {
        let (_base, root, _) = repository();
        std::fs::write(root.join(".git/more"), "[core]\n\tpager = x\n").unwrap();
        for (key, value) in [
            ("core.fsmonitor", "x"),
            ("core.sshCommand", "x"),
            ("credential.https://example.com.helper", "x"),
            ("filter.Up.clean", "x"),
            ("include.path", "more"),
            ("remote.origin.uploadpack", "x"),
            ("core.protectHFS", "false"),
            ("branch.main.remote", "../folder"),
            ("url.x.insteadOf", "y"),
        ] {
            git(&root, &["config", key, value]);
        }
        git(&root, &["config", "--add", "core.fsmonitor", "y"]);
        assert_eq!(
            untrusted_local_config(&root),
            [
                "branch.main.remote",
                "core.fsmonitor",
                "core.pager",
                "core.protecthfs",
                "core.sshcommand",
                "credential.https://example.com.helper",
                "filter.Up.clean",
                "include.path",
                "remote.origin.uploadpack",
                "url.x.insteadof",
            ]
        );
    }

    #[test]
    fn a_remote_that_is_a_folder_or_a_command_is_asked_about() {
        let (_base, root, _) = repository();
        for url in ["/tmp/x.git", "../x.git", "x.git", "file:///x.git", "ext::sh -c x", "foo://x", "-x:y"] {
            git(&root, &["config", "remote.origin.url", url]);
            assert_eq!(untrusted_local_config(&root), ["remote.origin.url"], "{url}");
        }
        git(&root, &["config", "remote.origin.url", "host:/srv/notes.git"]);
        assert_eq!(untrusted_local_config(&root), [] as [&str; 0]);
    }

    #[test]
    fn a_repository_inside_is_asked_about() {
        let (_base, root, _) = repository();
        std::fs::create_dir_all(root.join("Notes/Inner")).unwrap();
        git(&root.join("Notes/Inner"), &["init", "-q"]);
        assert_eq!(untrusted_local_config(&root).iter().map(|key| key.replace('\\', "/")).collect::<Vec<_>>(), ["repository Notes/Inner"]);
    }

    #[test]
    fn trust_is_for_what_was_found() {
        let (_base, root, state) = repository();
        git(&root, &["config", "core.fsmonitor", "x"]);
        git(&root, &["config", "core.pager", "x"]);
        assert!(!is_trusted_in(&root, &state));
        trust_in(&root, &state).unwrap();
        assert!(is_trusted_in(&root, &state));
        // Another harmless key asks nothing; another value does.
        git(&root, &["config", "user.name", "Test"]);
        assert!(is_trusted_in(&root, &state));
        git(&root, &["config", "core.fsmonitor", "y"]);
        assert!(!is_trusted_in(&root, &state));
        // What went away does not ask, and a file that cannot be read trusts nothing.
        git(&root, &["config", "--unset", "core.fsmonitor"]);
        assert!(is_trusted_in(&root, &state));
        std::fs::write(&state, "{").unwrap();
        assert!(!is_trusted_in(&root, &state));
    }

    #[cfg(unix)]
    #[test]
    fn a_hook_is_found_and_nothing_is_run() {
        use std::os::unix::fs::PermissionsExt;
        let (base, root, state) = repository();
        let marker = base.path().join("ran");
        let script = base.path().join("run.sh");
        std::fs::write(&script, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        for key in ["core.fsmonitor", "core.sshCommand", "core.pager", "core.editor", "core.askPass", "alias.config"] {
            git(&root, &["config", key, script.to_str().unwrap()]);
        }
        let hooks = root.join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        for name in ["post-merge", "pre-push.sample"] {
            std::fs::copy(&script, hooks.join(name)).unwrap();
        }
        // Not executable, so git does not run it.
        std::fs::write(hooks.join("README"), "x").unwrap();
        let named = untrusted_local_config(&root);
        assert_eq!(named.iter().filter(|key| key.starts_with("hooks/")).collect::<Vec<_>>(), ["hooks/post-merge"]);
        assert!(!is_trusted_in(&root, &state));
        trust_in(&root, &state).unwrap();
        assert!(is_trusted_in(&root, &state));
        assert!(!marker.exists());
        std::fs::write(hooks.join("post-merge"), "#!/bin/sh\nother\n").unwrap();
        assert!(!is_trusted_in(&root, &state));
    }
}
