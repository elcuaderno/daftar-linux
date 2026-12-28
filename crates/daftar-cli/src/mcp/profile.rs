//! `daftar-cli mcp --profile <name>`: the server held to a part of the vault
//! (`docs/specs/agent-scope.md`). The profile is `[agents.profiles.<name>]`
//! of the vault's `.daftar.toml`; its paths become the vault's `AgentScope`,
//! which the index and every write ask, so a tool sees no other file. This
//! module is what an index cannot narrow: the profile's reading, which only
//! ever gets narrower while the server runs, the tools a profile serves,
//! and what git says and commits.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use daftar_core::{AgentScope, Confines, Git, GitFailure, VaultSettings};

/// The tools a server with a profile lists. A tool that is not here is not
/// served there: a new one is added once it is known to keep to the scope,
/// here or to [LEFT_OUT], and to the test that calls each of them.
const SERVED: [&str; 43] = [
    // From the index, which has only the scope's files.
    "search",
    "semantic_search",
    "related_notes",
    "find_notes",
    "read_note",
    "note_info",
    "list_folder",
    "concepts",
    "tags",
    "tasks",
    "query_tasks",
    "get_task",
    "ready_tasks",
    "waiting_tasks",
    "epics",
    "epic_status",
    "job_pipeline",
    "random_note",
    "drill_due",
    "drill_card",
    "drill_rate",
    // The settings' statuses, which name no note.
    "task_statuses",
    // `Areas::in_vault` leaves out the areas outside the scope.
    "areas",
    "plan_day",
    // The audit reads an index of its own, under the same scope.
    "check_vault",
    // With the commits of [commits].
    "vault_brief",
    "note_context",
    "recent_changes",
    "note_history",
    // A note the settings name: refused without its name when it is outside.
    "daily_note",
    "capture",
    // Through `VaultEdits::within`.
    "append_to_note",
    "create_note",
    "toggle_task",
    "set_task_status",
    "postpone_task",
    "edit_task",
    "add_task_id",
    "link_tasks",
    "set_property",
    "replace_in_note",
    "replace_section",
    // [commit], not the whole server's.
    "commit",
];

/// The tools a profile never serves, and why.
#[cfg(test)]
pub(super) const LEFT_OUT: [(&str, &str); 6] = [
    ("move_note", "it rewrites the links in notes outside the scope, or would leave them broken with no word of it"),
    ("doctor", "it names the files of the whole repository"),
    ("late_tasks", "it is for the person's own review of every late task"),
    ("trackers", "the settings name the logs, which may be outside the scope"),
    ("log_tracker", "it writes a log of the person's own life"),
    ("dates_ahead", "it is for the person's documents and birthdays"),
];

/// What a request gets while `.daftar.toml` no longer has the profile.
pub const GONE: &str = "the profile this server was started with is not in the vault's .daftar.toml any more, or is malformed there";

/// A commit git or a hook refused, with none of its own words.
const REFUSED: &str = "git did not commit: the repository needs the person (`daftar-cli doctor` says why)";

/// One reading of `[agents.profiles.<name>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rules {
    scope: AgentScope,
    read_only: bool,
}

impl Rules {
    /// The profile [name] of [text], a `.daftar.toml`. Everything that is
    /// not as the spec writes it is an error, a key it does not know too: a
    /// mistyped `exclude` must not open what it was to keep back. So the
    /// file is read as TOML whole, not by the lenient `ConfigFile`.
    fn of(text: &str, name: &str) -> Result<Rules, String> {
        let at = format!("[agents.profiles.{name}]");
        let file: toml::Table = toml::from_str(text).map_err(|error| {
            let line = error.span().map_or(1, |span| text[..span.start.min(text.len())].matches('\n').count() + 1);
            format!("line {line}: {}", error.message())
        })?;
        let mut table = &file;
        for key in ["agents", "profiles", name] {
            table = match table.get(key) {
                Some(toml::Value::Table(inner)) => inner,
                Some(_) => return Err(format!("{at} is not a table")),
                None => return Err(format!("there is no {at}")),
            };
        }
        if let Some(key) = table.keys().find(|key| !["include", "exclude", "read_only"].contains(&key.as_str())) {
            return Err(format!("{at} has {key}, which is none of include, exclude and read_only"));
        }
        let paths = |key: &str| -> Result<Vec<String>, String> {
            let Some(value) = table.get(key) else { return Ok(Vec::new()) };
            let list = value.as_array().and_then(|list| list.iter().map(|path| path.as_str().map(String::from)).collect());
            list.ok_or_else(|| format!("{at} {key} is not a list of paths"))
        };
        let read_only = match table.get("read_only") {
            None => false,
            Some(value) => value.as_bool().ok_or_else(|| format!("{at} read_only is neither true nor false"))?,
        };
        let scope = AgentScope::new(&paths("include")?, &paths("exclude")?).map_err(|why| format!("{at} {why}"))?;
        Ok(Rules { scope, read_only })
    }

    fn read(root: &Path, name: &str) -> Result<Rules, String> {
        let text = fs::read_to_string(root.join(VaultSettings::FILE)).map_err(|e| e.to_string())?;
        Rules::of(&text, name)
    }
}

/// The profile a server was started with.
pub struct Profile {
    name: String,
    /// The last reading, already on the vault.
    rules: Rules,
    /// The profile is gone from the file, or malformed in it: nothing is served.
    pub gone: bool,
}

/// What a reading of the file again found.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    None,
    /// The profile says something else: the scope is what both readings give.
    Narrowed,
}

impl Profile {
    /// Reads the profile [name] and holds the process to it.
    pub fn open(root: &Path, name: &str) -> Result<Profile, String> {
        let failed = |why: String| format!("{}: {why}", VaultSettings::FILE);
        let rules = Rules::read(root, name).map_err(failed)?;
        if let Some(why) = rules.scope.names_nothing(root) {
            return Err(failed(format!("[agents.profiles.{name}] {why}")));
        }
        rules.scope.confine(root);
        Ok(Profile { name: name.to_string(), rules, gone: false })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn read_only(&self) -> bool {
        self.rules.read_only
    }

    /// Reads the file again, which a pull or the person may have changed. A
    /// profile that changed is put on top of what is there, so the server
    /// follows a narrower one at once and a wider one only when it is
    /// started again; one that is gone closes the server until it is back.
    pub fn follow(&mut self, root: &Path) -> Change {
        let read = Rules::read(root, &self.name);
        self.gone = read.is_err();
        match read {
            Ok(rules) if rules != self.rules => {
                rules.scope.confine(root);
                self.rules = Rules { read_only: self.rules.read_only || rules.read_only, ..rules };
                Change::Narrowed
            }
            _ => Change::None,
        }
    }

    /// Whether the tool [name] is served.
    pub fn serves(name: &str) -> bool {
        SERVED.contains(&name)
    }

    /// [tools] without the ones a profile does not serve, and with what the
    /// others do differently.
    pub fn narrowed(mut tools: Vec<Value>) -> Vec<Value> {
        tools.retain(|tool| tool["name"].as_str().is_some_and(Profile::serves));
        for tool in &mut tools {
            match tool["name"].as_str().unwrap_or_default() {
                "commit" => {
                    tool["description"] = json!(
                        "Commits the changed files named (every change this server can see when none is named) with the message, and nothing else that is staged. It does not pull or push: the person's own sync does. One logical change per commit, its subject naming the subject and the event."
                    );
                    if let Some(properties) = tool["inputSchema"]["properties"].as_object_mut() {
                        properties.shift_remove("push");
                    }
                    tool["annotations"]["openWorldHint"] = json!(false);
                }
                "recent_changes" => {
                    tool["description"] = json!(
                        "The git commits of the last days that changed files this server can see, newest first, each with those files (A added, M changed, D deleted). A commit's subject is shown when it changed no other file."
                    );
                }
                "note_history" => {
                    tool["description"] = json!(
                        "The commits that changed a note under its present path, newest first. A commit's subject is shown when it changed only files this server can see."
                    );
                }
                _ => {}
            }
        }
        tools
    }

    /// What `initialize` tells the agent. The include list is its own; that
    /// something is excluded is not said.
    pub fn instructions(&self) -> String {
        format!(
            "Daftar's tools on a part of the person's notes, an Obsidian vault in a Git repository. This server was started \
with a profile and serves these folders and notes only: {}. For the tools nothing else is there: a link to a note elsewhere \
reads as one with no note yet, and a path elsewhere is refused, so do not try to reach it. Start with `vault_brief`, then \
`search`, `find_notes` and `semantic_search` to find notes, `read_note` and `note_context` to read one, `tasks` and \
`query_tasks` for the tasks. Before writing, read the `CLAUDE.md` of the folder you write in, if there is one (`read_note` \
with its path). A task is changed by its note, line and text as `tasks` printed them; a line that moved is refused, so list \
the tasks again. `set_property`, `replace_in_note` and `replace_section` change what a note says, and `commit` commits the \
files named; it does not pull or push.",
            self.rules.scope.include().join(", ")
        )
    }
}

/// A commit as a server with a profile tells it.
pub struct Commit {
    pub hash: String,
    pub when: String,
    pub author: String,
    /// `status\tpath` of the files in the scope.
    pub files: Vec<String>,
    subject: Option<String>,
}

impl Commit {
    /// The subject, which speaks of every file the commit changed, so it is
    /// told only when all of them are in the scope.
    pub fn subject(&self) -> &str {
        self.subject.as_deref().unwrap_or("(subject not shown)")
    }
}

/// The commits `git log` lists with [arguments] that changed a file in the
/// scope of the vault at [root]. Git's own renames are off, as one names the
/// file's old path, which may be outside.
pub fn commits(git: &Git, root: &Path, arguments: &[&str]) -> Result<Vec<Commit>, String> {
    let mut command = vec![
        "-c",
        "core.quotePath=false",
        "-c",
        "log.follow=false",
        "log",
        "--no-renames",
        "--no-relative",
        "--full-diff",
        "--name-status",
        "--date=format:%Y-%m-%d %H:%M",
        "--format=%x1e%H%x1f%ad%x1f%an%x1f%s",
    ];
    command.extend(arguments);
    // Git's own words may name any file.
    let log = git.run_raw(&command).map_err(|_| "the history could not be read".to_string())?;
    let (confines, prefix) = (Confines::of(root), prefix(git)?);
    let mut found = Vec::new();
    for record in log.split('\u{1e}') {
        let mut lines = record.lines().filter(|line| !line.is_empty());
        let Some(head) = lines.next() else { continue };
        let fields: Vec<&str> = head.splitn(4, '\u{1f}').collect();
        let [hash, when, author, subject] = fields[..] else { continue };
        // A path git quotes, or a line that is no file, is not known to be in the scope.
        let (mut files, mut all) = (Vec::new(), true);
        for line in lines {
            match line.split_once('\t').and_then(|(status, path)| Some((status, path.strip_prefix(prefix.as_str())?))) {
                Some((status, path)) if confines.hold(path) => files.push(format!("{status}\t{path}")),
                _ => all = false,
            }
        }
        if !files.is_empty() {
            let subject = all.then(|| subject.to_string());
            found.push(Commit { hash: hash.into(), when: when.into(), author: author.into(), files, subject });
        }
    }
    Ok(found)
}

/// The commits that changed the note at [path], the newest [limit].
pub fn history(git: &Git, root: &Path, path: &str, limit: usize) -> Result<Vec<Commit>, String> {
    commits(git, root, &["-n", &limit.to_string(), "--", &literal(path)])
}

/// Commits the changed files of [paths], or every changed file of the scope
/// with none, and no other: a file outside that is changed or staged stays
/// as it is. There is no pull and no push, which are the whole vault's, and
/// what git or a hook says is not passed on, as it may name any file.
pub fn commit(git: &Git, root: &Path, message: &str, paths: &[String]) -> Result<Vec<String>, String> {
    let confines = Confines::of(root);
    let asked: Vec<&str> = paths.iter().map(|path| path.strip_suffix('/').unwrap_or(path)).collect();
    if let Some(path) = asked.iter().find(|path| !confines.hold(path)) {
        return Err(format!("{path} is not in the vault"));
    }
    let refused = |_: GitFailure| REFUSED.to_string();
    if git.doctor(u64::MAX).map_err(refused)?.iter().any(|found| found.level == "error") {
        return Err(REFUSED.into());
    }
    let status = git.run_raw(&["status", "--porcelain", "-z", "--no-renames", "--untracked-files=all"]).map_err(refused)?;
    let prefix = prefix(git)?;
    let (mut unstaged, mut changed) = (Vec::new(), Vec::new());
    for entry in status.split('\0') {
        let (Some(state), Some(path)) = (entry.get(..2), entry.get(3..).and_then(|path| path.strip_prefix(prefix.as_str()))) else {
            continue;
        };
        let wanted = asked.is_empty() || asked.iter().any(|a| path.strip_prefix(a).is_some_and(|r| r.is_empty() || r.starts_with('/')));
        if wanted && confines.hold(path) {
            changed.push(literal(path));
            if !state.ends_with(' ') {
                unstaged.push(literal(path));
            }
        }
    }
    if changed.is_empty() {
        return Err("nothing to commit in the files named".into());
    }
    let run = |start: &[&str], paths: &[String]| {
        git.run_raw(&start.iter().copied().chain(paths.iter().map(String::as_str)).collect::<Vec<_>>()).map_err(refused)
    };
    if !unstaged.is_empty() {
        run(&["add", "-A", "--"], &unstaged)?;
    }
    run(&["commit", "--only", "-m", message, "--"], &changed)?;
    let hash = run(&["log", "-1", "--format=%h"], &[])?;
    Ok(vec![format!("committed\t{}", hash.trim()), "not pushed: the person's own sync does that".into()])
}

/// [path] as git takes it with no wildcard or magic.
fn literal(path: &str) -> String {
    format!(":(literal){path}")
}

/// Where the vault is in its repository, `notes/`, or nothing at its top:
/// git names files from the repository's top.
fn prefix(git: &Git) -> Result<String, String> {
    let shown = git.run_raw(&["rev-parse", "--show-prefix"]).map_err(|_| "the history could not be read".to_string())?;
    Ok(shown.trim_end_matches('\n').to_string())
}

#[cfg(test)]
mod tests;
