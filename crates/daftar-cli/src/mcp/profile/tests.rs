use std::collections::BTreeMap;

use walkdir::WalkDir;

use super::*;
use crate::mcp::{Server, WRITES, tools};
use daftar_core::Day;

/// What only the hidden files hold: a word of their text, and their names,
/// tags, area and commit subjects. None of it may be in an answer.
const HIDDEN: [&str; 8] = ["zanzibar", "bankvault", "ledger", "passport", "secrettag", "bankarea", "monetaria", "hiddenepic"];

const SETTINGS: &str = r#"[capture]
target = "Bankvault/Inbox"

[daily]
folder = "Bankvault/Daily"

[check]
okf = true
orphans = true
memory = true

[audit]
quiet_days = 1

[areas.bankarea]
name = "Bankarea"
tasks = ["Bankvault/Ledger.md"]
folders = ["Bankvault"]

[areas.acme]
name = "Acme"
folders = ["Companies"]

[agents.profiles.work]
include = ["Companies/Acme"]
exclude = ["Companies/Acme/Passport"]
"#;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn git(root: &Path, arguments: &[&str]) -> String {
    Git::new(root).with_environment("GIT_CONFIG_GLOBAL", "/dev/null").run(arguments).unwrap()
}

fn commit_all(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", message]);
}

/// A vault with a part an agent gets, `Companies/Acme`, and hidden notes
/// that touch it in every way a tool could tell: they link to its notes,
/// share its words, tags, tasks, IDs, job stages and epics, stand beside it
/// under a longer name and inside it under an `exclude`, and are in its commits.
fn vault() -> tempfile::TempDir {
    let base = tempfile::tempdir().unwrap();
    let root = base.path();
    let today = Day::today().to_string();
    git(root, &["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
        git(root, &["config", key, value]);
    }
    write(root, ".daftar.toml", SETTINGS);
    write(root, ".gitignore", ".cache/\n.drill-state.json\n");
    write(root, ".obsidian/bookmarks.json", r#"{"items":[{"type":"file","path":"Bankvault/Ledger.md"}]}"#);

    let hidden = format!(
        "---\ntags: [secrettag, work]\ntype: Guide\ndescription: zanzibar\njob_stage: applied\njob_channel: Monetaria\njob_next: {today}T23:59\n---\n# Ledger\n\n\
The broker queue lag of zanzibar, see [[Acme]] and [[Companies/Acme/Notes]].\n\n## Question zanzibar\n\nAnswer zanzibar.\n\n\
- [ ] Pay zanzibar for [[Acme]] 🆔 hid-1 ⛔ acm-1 📅 {today}\n- [ ] Wait [waiting:: Zanzibar] 📅 2020-01-01\n- [ ] In it [epic:: [[Launch]]] 📅 {today}\n- [/] Doing zanzibar\n"
    );
    write(root, "Bankvault/Ledger.md", &hidden);
    write(root, "Bankvault/Hiddenepic.md", "---\ntype: epic\nstatus: active\n---\n# Hiddenepic\n\n- [ ] zanzibar\n");
    write(root, "Bankvault/scan passport.png", "zanzibar");
    write(root, "Companies/Acme2/Ledger.md", &hidden);
    write(root, "Companies/Acme/Passport/Passport.md", &hidden);
    write(root, "Companies/Monetaria.md", &hidden);
    write(root, "Learning/Interview-Preparation/Ledger.md", &hidden);
    write(root, "Calendar/2026-W01.md", "# zanzibar\n");
    commit_all(root, "start the Bankvault");

    write(root, "Bankvault/Passport move.md", "# Moved\n\nA note of some length, so that git sees it as renamed.\n\nMore of it here.\n");
    commit_all(root, "add a note to the Bankvault");
    fs::create_dir_all(root.join("Companies/Acme")).unwrap();
    git(root, &["mv", "Bankvault/Passport move.md", "Companies/Acme/Moved.md"]);
    git(root, &["commit", "-q", "-m", "take it out of Passport move"]);

    write(
        root,
        "Companies/Acme/Acme.md",
        &format!(
            "---\ntags: [work]\ntype: Guide\ndescription: The company.\njob_stage: screening\njob_next: {today}T23:59\n---\n# Acme\n\nThe broker queue has lag.\n\n\
## Question\n\nThe answer.\n\n## Tasks\n\n- [ ] Call them 🆔 acm-1 📅 {today}\n- [ ] Write back 📅 2020-01-01\n- [ ] Send it 🆔 acm-2\n- [ ] Plan it ⏳ {today}\n"
        ),
    );
    write(root, "Companies/Acme/Notes.md", "# Notes\n\nSee [[Acme]]. A consumer of the queue.\n\nOld words.\n");
    write(root, "Companies/Acme/Launch.md", "---\ntype: epic\nstatus: active\n---\n# Launch\n\n- [ ] Ship it\n");
    commit_all(root, "write the notes of Acme");
    // One commit that changes both sides, and speaks of the hidden one.
    write(root, "Companies/Acme/Notes.md", "# Notes\n\nSee [[Acme]]. A consumer of the queue.\n\nNew words.\n");
    write(root, "Bankvault/Ledger.md", &format!("{hidden}\nMore zanzibar.\n"));
    commit_all(root, "pay zanzibar from the ledger");
    // And changes no commit has yet, one of them staged.
    write(root, "Bankvault/Staged ledger.md", "zanzibar\n");
    git(root, &["add", "Bankvault/Staged ledger.md"]);
    write(root, "Bankvault/Ledger.md", &format!("{hidden}\nEven more zanzibar.\n"));
    base
}

fn open(root: &Path, profile: Option<&str>) -> Server {
    let mut server = Server::open(root.to_path_buf(), false, false, profile).unwrap();
    server.drill_state = Some(root.join(".drill-state.json"));
    server.meaning = crate::meaning::Kept::with(crate::meaning::fake::load, root.join(".cache/semantic.sqlite"));
    server
}

fn request(server: &mut Server, method: &str, params: Value) -> Value {
    server.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()).unwrap()
}

fn call(server: &mut Server, name: &str, arguments: &Value) -> (String, bool) {
    let answer = request(server, "tools/call", json!({ "name": name, "arguments": arguments }));
    let result = &answer["result"];
    (result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{answer}")).to_string(), result["isError"] == true)
}

fn listed(server: &mut Server) -> Vec<String> {
    let answer = request(server, "tools/list", json!({}));
    answer["result"]["tools"].as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap().to_string()).collect()
}

/// Every file out of the scope and its bytes, git's own folder and the
/// server's caches left out.
fn outside(root: &Path) -> BTreeMap<String, Vec<u8>> {
    WalkDir::new(root)
        .into_iter()
        .filter_entry(|entry| ![".git", ".cache"].contains(&entry.file_name().to_str().unwrap()))
        .map(Result::unwrap)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| (entry.path().strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/"), fs::read(entry.path()).unwrap()))
        .filter(|(path, _)| path != ".drill-state.json" && (!path.starts_with("Companies/Acme/") || path.contains("Passport")))
        .collect()
}

/// Calls of the tool [name] that do its work, in the scope. A tool with none
/// here fails the test: whoever adds one says how it is asked, and with that
/// whether it keeps to a profile.
fn calls(name: &str) -> Vec<Value> {
    let task = |more: Value| {
        let mut task = json!({ "id": "acm-1" });
        task.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        task
    };
    let note = || json!({ "note": "Acme" });
    match name {
        "search" => vec![
            json!({ "query": "queue" }),
            json!({ "query": "zanzi*" }),
            json!({ "query": "zanzibar" }),
            json!({ "query": "queue", "area": "acme" }),
        ],
        "semantic_search" => vec![json!({ "query": "broker queue lag" }), json!({ "query": "queue", "area": "acme" })],
        "related_notes" => vec![note(), json!({ "note": "Launch" })],
        "find_notes" => vec![json!({ "query": "a" }), json!({ "query": "e", "limit": 100 })],
        "read_note" => vec![note(), json!({ "note": "Acme", "heading": "Question" }), json!({ "note": "Moved" })],
        "note_info" | "note_context" | "note_history" => vec![note(), json!({ "note": "Notes" }), json!({ "note": "Moved" })],
        "list_folder" => vec![json!({}), json!({ "folder": "Companies" }), json!({ "folder": "Companies/Acme" })],
        "concepts" => vec![json!({}), json!({ "type": "Guide" })],
        "tags" => vec![json!({}), json!({ "tag": "work" })],
        "tasks" => vec![json!({ "all": true }), json!({ "path": "" }), json!({ "area": "none" })],
        "query_tasks" => vec![
            json!({ "query": "not done\ngroup by path\ngroup by epic" }),
            json!({ "query": "is blocked" }),
            json!({ "query": "sort by due", "note": "Acme" }),
        ],
        "get_task" => vec![json!({ "id": "acm-1" })],
        "ready_tasks" | "waiting_tasks" | "epics" | "job_pipeline" => vec![json!({}), json!({ "all": true, "days": 30 })],
        "epic_status" => vec![json!({ "note": "Launch" })],
        "random_note" => (0..20).map(|_| json!({})).chain([json!({ "tag": "work" }), json!({ "folder": "Companies" })]).collect(),
        "drill_due" => vec![json!({}), json!({ "notes": ["Companies"] }), json!({ "notes": ["Acme"] })],
        "drill_card" => vec![json!({ "id": "Companies/Acme/Acme.md#Acme#Question" })],
        "drill_rate" => vec![json!({ "id": "Companies/Acme/Acme.md#Acme#Question", "rating": "good" })],
        "task_statuses" | "areas" => vec![json!({})],
        "plan_day" => vec![json!({}), json!({ "write": true }), json!({ "area": "acme" })],
        "check_vault" => vec![json!({}), json!({ "profile": "audit", "memory": true, "active": ["job_stage=applied"], "quiet_days": 1 })],
        "vault_brief" => vec![json!({}), json!({ "audit": true }), json!({ "area": "acme" })],
        "recent_changes" => vec![json!({}), json!({ "days": 400 })],
        "daily_note" => vec![json!({}), json!({ "day": "2026-01-02" })],
        "capture" => vec![json!({ "text": "a line" })],
        "append_to_note" => vec![json!({ "note": "Notes", "text": "a line" }), json!({ "note": "daily", "text": "a line" })],
        "create_note" => vec![json!({ "path": "Companies/Acme/New", "text": "# New" })],
        "toggle_task" => vec![json!({ "id": "acm-2" })],
        "set_task_status" => vec![task(json!({ "status": "/" }))],
        "postpone_task" | "add_task_id" => vec![task(json!({}))],
        "edit_task" => vec![task(json!({ "priority": "high" }))],
        "link_tasks" => vec![json!({ "id": "acm-1", "blocked_by": "acm-2" })],
        "set_property" => vec![json!({ "note": "Notes", "key": "status", "value": "draft" })],
        "replace_in_note" => vec![json!({ "note": "Notes", "old": "New words.", "new": "Newer words." })],
        "replace_section" => vec![json!({ "note": "Acme", "heading": "Question", "text": "Another answer." })],
        "commit" => {
            vec![
                json!({ "message": "record a call", "paths": ["Companies/Acme/Notes.md"] }),
                json!({ "message": "record the rest", "push": true }),
            ]
        }
        other => panic!("{other} has no call here: say how it is asked, and add it to SERVED or LEFT_OUT of mcp/profile.rs"),
    }
}

/// Calls of [name] that name [target], a note outside the scope or one that
/// is nowhere: the two must be answered alike.
fn reaching(name: &str, target: &str) -> Vec<Value> {
    let task = |more: Value| {
        let mut task = json!({ "note": target, "line": 17, "text": "Pay" });
        task.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        task
    };
    match name {
        "read_note" | "note_info" | "note_context" | "note_history" | "related_notes" | "epic_status" => vec![json!({ "note": target })],
        "list_folder" | "concepts" | "random_note" => vec![json!({ "folder": target.trim_end_matches(".md") })],
        "tasks" => vec![json!({ "path": target })],
        "query_tasks" => vec![json!({ "query": format!("path includes {target}") }), json!({ "query": "not done", "note": target })],
        "drill_due" => vec![json!({ "notes": [target] })],
        "drill_card" => vec![json!({ "id": format!("{target}#Ledger#Question zanzibar") })],
        "drill_rate" => vec![json!({ "id": format!("{target}#Ledger#Question zanzibar"), "rating": "good" })],
        "append_to_note" => vec![json!({ "note": target, "text": "x" })],
        "create_note" => vec![json!({ "path": target, "text": "x" })],
        "toggle_task" | "postpone_task" | "add_task_id" => vec![task(json!({}))],
        "set_task_status" => vec![task(json!({ "status": "x" }))],
        "edit_task" => vec![task(json!({ "due": "2027-01-01" }))],
        "link_tasks" => vec![
            task(json!({ "blocked_by": "acm-2" })),
            json!({ "id": "acm-2", "blocked_by": { "note": target, "line": 17, "text": "Pay" } }),
        ],
        "set_property" => vec![json!({ "note": target, "key": "a", "value": "b" })],
        "replace_in_note" => vec![json!({ "note": target, "old": "zanzibar", "new": "x" })],
        "replace_section" => vec![json!({ "note": target, "heading": "Ledger", "text": "x" })],
        "commit" => vec![json!({ "message": "x", "paths": [target] })],
        _ => Vec::new(),
    }
}

fn leaks(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    HIDDEN.into_iter().filter(|word| text.contains(word)).collect()
}

#[test]
fn every_listed_tool_keeps_to_the_profile() {
    let base = vault();
    let root = base.path();
    let mut server = open(root, Some("work"));
    let before = outside(root);
    assert!(before.contains_key(".daftar.toml") && before.contains_key("Companies/Acme/Passport/Passport.md"));

    let hello = request(&mut server, "initialize", json!({ "protocolVersion": "2025-06-18" })).to_string();
    assert!(hello.contains("Companies/Acme") && leaks(&hello).is_empty(), "{hello}");
    let list = request(&mut server, "tools/list", json!({})).to_string();
    assert!(leaks(&list).is_empty(), "{list}");
    let names = listed(&mut server);
    assert!(
        WRITES.iter().filter(|name| !LEFT_OUT.iter().any(|(left, _)| left == *name)).all(|name| names.contains(&(*name).to_string())),
        "{names:?}"
    );

    // What reaches outside, by a path, a link's name, or a path out of the
    // scope and back, is answered as what is nowhere.
    for name in &names {
        for (hidden, nowhere) in [
            ("Bankvault/Ledger.md", "Nowhere99/Absent.md"),
            ("Ledger", "Absent"),
            ("Companies/Acme2/Ledger.md", "Companies/Acme9/Absent.md"),
            ("Companies/Acme/Passport/Passport.md", "Companies/Nowhere/Absent.md"),
            ("Companies/Acme/../../Bankvault/Ledger.md", "Companies/Acme/../../Nowhere99/Absent.md"),
            ("COMPANIES/ACME2/LEDGER.md", "COMPANIES/ACME9/ABSENT.md"),
        ] {
            // A bare name is a new note at the vault's top, never in the scope.
            for (asked, twin) in reaching(name, hidden).iter().zip(reaching(name, nowhere)) {
                let (said, error) = call(&mut server, name, asked);
                let (expected, twin_error) = call(&mut server, name, &twin);
                // A card's ID has its note's title as a heading too.
                let plain = |text: &str, target: &str| {
                    text.replace("#Ledger#", "#TARGET#").replace(target, "TARGET").replace(target.trim_end_matches(".md"), "TARGET")
                };
                let plain_twin = plain(&expected, nowhere);
                assert_eq!((plain(&said, hidden), error), (plain_twin, twin_error), "{name} {asked}");
            }
        }
        // `.daftar.toml` holds the profile itself.
        for asked in reaching(name, ".daftar.toml") {
            let (said, _) = call(&mut server, name, &asked);
            // The card's ID asked for is said again.
            let said = said.replace("#Ledger#Question zanzibar", "");
            assert!(!said.contains("include =") && leaks(&said).is_empty(), "{name}: {said}");
        }
    }
    assert_eq!(outside(root), before);

    // The tools at their own work: reads first, as a write changes what they say.
    let (writing, reading): (Vec<&String>, Vec<&String>) = names.iter().partition(|name| WRITES.contains(&name.as_str()));
    for name in reading.iter().chain(&writing).chain(&reading) {
        for asked in calls(name) {
            let (said, error) = call(&mut server, name, &asked);
            assert!(leaks(&said).is_empty(), "{name} {asked} told {:?}: {said}", leaks(&said));
            let refused = ["daily_note", "capture"].contains(&name.as_str()) || asked["note"] == "daily";
            let repeated = ["create_note", "replace_in_note", "commit", "toggle_task"].contains(&name.as_str());
            assert!(!error || refused || repeated, "{name} {asked}: {said}");
        }
    }
    assert_eq!(outside(root), before);
    // The writes were made, and committed alone: what was staged outside still is.
    assert!(fs::read_to_string(root.join("Companies/Acme/Notes.md")).unwrap().contains("Newer words."));
    let committed = git(root, &["log", "-2", "--name-only", "--format=%s"]);
    assert!(committed.contains("record a call") && committed.contains("record the rest"), "{committed}");
    assert!(leaks(&committed).is_empty() && !committed.contains(".daftar.toml"), "{committed}");
    assert_eq!(git(root, &["diff", "--cached", "--name-only"]), "Bankvault/Staged ledger.md");
}

/// The test above proves something only while the same calls do tell the
/// hidden words on a server with no profile.
#[test]
fn the_same_calls_tell_everything_with_no_profile() {
    let base = vault();
    let mut server = open(base.path(), None);
    let telling: Vec<String> = listed(&mut server)
        .into_iter()
        .filter(|name| !WRITES.contains(&name.as_str()) && Profile::serves(name))
        .filter(|name| calls(name).iter().any(|asked| !leaks(&call(&mut server, name, asked).0).is_empty()))
        .collect();
    for name in [
        "search",
        "semantic_search",
        "related_notes",
        "find_notes",
        "note_info",
        "note_context",
        "note_history",
        "list_folder",
        "concepts",
        "tags",
        "tasks",
        "query_tasks",
        "get_task",
        "ready_tasks",
        "waiting_tasks",
        "epics",
        "job_pipeline",
        "drill_due",
        "areas",
        "plan_day",
        "check_vault",
        "vault_brief",
        "recent_changes",
        "daily_note",
    ] {
        assert!(telling.contains(&name.to_string()), "{name} is not tried: {telling:?}");
    }
}

#[test]
fn every_tool_is_served_or_left_out() {
    let all: Vec<String> = tools(false).iter().map(|tool| tool["name"].as_str().unwrap().to_string()).collect();
    for name in &all {
        let left_out = LEFT_OUT.iter().any(|(left, _)| left == name);
        assert!(Profile::serves(name) != left_out, "{name}: say in mcp/profile.rs whether a profile serves it");
    }
    assert!(SERVED.iter().chain(LEFT_OUT.iter().map(|(name, _)| name)).all(|name| all.contains(&(*name).to_string())));
    let base = vault();
    let mut server = open(base.path(), Some("work"));
    for (name, _) in LEFT_OUT {
        assert!(!listed(&mut server).contains(&name.to_string()));
        let (said, error) = call(&mut server, name, &json!({ "note": "Acme", "to": "Companies/Acme/B.md" }));
        assert_eq!((said, error), (format!("no tool {name}"), true));
    }
}

#[test]
fn a_profile_that_is_not_right_stops_the_server() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path();
    write(root, "Work/A.md", "# A\n");
    let refused = |text: &str, name: &str| {
        write(root, ".daftar.toml", text);
        Server::open(root.to_path_buf(), false, false, Some(name)).err()
    };
    for (text, why) in [
        ("", "there is no [agents.profiles.work]"),
        ("[agents.profiles.other]\ninclude = [\"Work\"]\n", "there is no [agents.profiles.work]"),
        ("[agents]\nprofiles = \"work\"\n", "not a table"),
        ("[agents.profiles.work]\n", "include names nothing"),
        ("[agents.profiles.work]\ninclude = []\n", "include names nothing"),
        ("[agents.profiles.work]\ninclude = \"Work\"\n", "not a list of paths"),
        ("[agents.profiles.work]\ninclude = [\"Work\", 1]\n", "not a list of paths"),
        ("[agents.profiles.work]\ninclude = [\"\"]\n", "not a path in the vault"),
        ("[agents.profiles.work]\ninclude = [\"../Work\"]\n", "not a path in the vault"),
        ("[agents.profiles.work]\ninclude = [\"/Work\"]\n", "not a path in the vault"),
        ("[agents.profiles.work]\ninclude = [\"Wrok\"]\n", "the vault does not have"),
        ("[agents.profiles.work]\ninclude = [\"Work\"]\nexclude = [\"Work/Privat\"]\n", "the vault does not have"),
        ("[agents.profiles.work]\ninclude = [\"Work\"]\nexlude = [\"Work/A.md\"]\n", "none of include, exclude and read_only"),
        ("[agents.profiles.work]\ninclude = [\"Work\"]\nread_only = \"yes\"\n", "neither true nor false"),
        ("[agents.profiles.work]\ninclude = [\"Work\"\n", "line "),
        ("[agents.profiles.work]\ninclude = [\"Work\"]\n\n[agents.profiles.work]\ninclude = [\"Work\"]\n", "line "),
    ] {
        let said = refused(text, "work").unwrap_or_else(|| panic!("served: {text}"));
        assert!(said.starts_with(".daftar.toml: ") && said.contains(why), "{text}: {said}");
    }
    assert!(!Confines::of(root).any());
    fs::remove_file(root.join(".daftar.toml")).unwrap();
    assert!(Server::open(root.to_path_buf(), false, false, Some("work")).is_err());
    assert_eq!(refused("[agents.profiles.work]\ninclude = [\"Work\"]\n", "work"), None);
}

#[test]
fn a_running_profile_only_gets_narrower() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path();
    write(root, "Work/A.md", "# A\n\napple\n");
    write(root, "Work/B.md", "# B\n\napple\n");
    write(root, "Bank/C.md", "# C\n\napple\n");
    let profile = |body: &str| write(root, ".daftar.toml", &format!("[agents.profiles.work]\n{body}\n"));
    let found = |server: &mut Server| {
        let mut lines: Vec<String> =
            call(server, "search", &json!({ "query": "apple" })).0.lines().map(|l| l.split('\t').next().unwrap().to_string()).collect();
        lines.sort();
        lines
    };
    profile("include = [\"Work\"]");
    let mut server = open(root, Some("work"));
    assert_eq!(found(&mut server), ["Work/A.md", "Work/B.md"]);
    profile("include = [\"Work\", \"Bank\"]");
    assert_eq!(found(&mut server), ["Work/A.md", "Work/B.md"]);
    profile("include = [\"Work\"]\nexclude = [\"Work/B.md\"]\nread_only = true");
    assert_eq!(found(&mut server), ["Work/A.md"]);
    assert!(!listed(&mut server).contains(&"capture".to_string()));
    profile("include = [\"Work\", \"Bank\"]");
    assert_eq!(found(&mut server), ["Work/A.md"]);
    assert!(!listed(&mut server).contains(&"capture".to_string()));
    // Gone or malformed, nothing is served; back, the narrow scope is.
    for text in ["", "[agents.profiles.work\n", "[agents.profiles.work]\ninclude = []\n"] {
        write(root, ".daftar.toml", text);
        for method in ["initialize", "tools/list", "tools/call"] {
            let answer = request(&mut server, method, json!({ "name": "read_note", "arguments": { "note": "A" } }));
            assert_eq!((answer["error"]["code"].as_i64(), answer["error"]["message"].as_str()), (Some(-32000), Some(GONE)));
        }
    }
    profile("include = [\"Work\"]");
    assert_eq!(found(&mut server), ["Work/A.md"]);
}

#[test]
fn a_read_only_profile_has_no_writing_tool() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path();
    write(root, "Work/A.md", "# A\n");
    write(root, ".daftar.toml", "[agents.profiles.work]\ninclude = [\"Work\"]\nread_only = true\n");
    let mut server = open(root, Some("work"));
    let names = listed(&mut server);
    assert!(names.contains(&"read_note".to_string()) && WRITES.iter().all(|name| !names.contains(&(*name).to_string())));
    assert!(call(&mut server, "append_to_note", &json!({ "note": "A", "text": "x" })).1);
    assert_eq!(fs::read_to_string(root.join("Work/A.md")).unwrap(), "# A\n");
}

#[cfg(unix)]
#[test]
fn a_link_or_a_path_out_of_the_profile_is_not_followed() {
    use std::os::unix::fs::symlink;
    let base = tempfile::tempdir().unwrap();
    let root = &base.path().join("vault");
    write(root, "Work/A.md", "# A\n");
    write(root, "Bank/Ledger.md", "# Ledger\n\nzanzibar\n");
    write(base.path(), "Out.md", "zanzibar\n");
    symlink("../Bank", root.join("Work/Folder")).unwrap();
    symlink("../Bank/Ledger.md", root.join("Work/Link.md")).unwrap();
    symlink("../../Out.md", root.join("Work/Out.md")).unwrap();
    write(root, ".daftar.toml", "[agents.profiles.work]\ninclude = [\"Work\"]\n");
    let mut server = open(root, Some("work"));
    let outside_too = base.path().join("Out.md");
    for target in [
        "Work/Folder/Ledger.md",
        "Work/Link.md",
        "Work/Link",
        "Link",
        "Work/Out.md",
        "Work/../Bank/Ledger.md",
        "Work/./../Bank/Ledger.md",
        "../Out.md",
        "Work/../../Out.md",
        "work/Link.md",
        "Work\\..\\Bank\\Ledger.md",
        root.join("Bank/Ledger.md").to_str().unwrap(),
        outside_too.to_str().unwrap(),
    ] {
        for name in listed(&mut server) {
            for asked in reaching(&name, target) {
                let (said, _) = call(&mut server, &name, &asked);
                assert!(!said.replace(target, "").contains("zanzibar") || name.starts_with("drill_"), "{name} {asked}: {said}");
            }
        }
        assert!(call(&mut server, "read_note", &json!({ "note": target })).1, "{target}");
        assert!(call(&mut server, "create_note", &json!({ "path": target, "text": "x" })).1, "{target}");
    }
    assert_eq!(fs::read_to_string(root.join("Bank/Ledger.md")).unwrap(), "# Ledger\n\nzanzibar\n");
    assert_eq!(fs::read_to_string(&outside_too).unwrap(), "zanzibar\n");
    let files: Vec<_> = fs::read_dir(root.join("Bank")).unwrap().collect();
    assert_eq!(files.len(), 1);
}

#[test]
fn a_new_daily_note_takes_no_text_from_a_hidden_template() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path();
    write(root, "Templates/Day.md", "zanzibar\n");
    write(
        root,
        ".daftar.toml",
        "[daily]\nfolder = \"Work/Daily\"\ntemplate = \"Templates/Day\"\n\n[agents.profiles.work]\ninclude = [\"Work\"]\n",
    );
    write(root, "Work/A.md", "# A\n");
    let mut server = open(root, Some("work"));
    let (said, error) = call(&mut server, "capture", &json!({ "text": "a line" }));
    assert!(!error && said.starts_with("Work/Daily/"), "{said}");
    let (said, _) = call(&mut server, "daily_note", &json!({}));
    assert!(said.contains("a line") && !said.contains("zanzibar"), "{said}");
}

#[test]
fn a_commits_subject_is_told_only_when_all_it_changed_is_in_the_profile() {
    let base = vault();
    let root = base.path();
    let mut server = open(root, Some("work"));
    let (said, _) = call(&mut server, "note_history", &json!({ "note": "Notes" }));
    let subjects: Vec<&str> = said.lines().map(|line| line.rsplit('\t').next().unwrap()).collect();
    assert_eq!(subjects, ["(subject not shown)", "write the notes of Acme"]);
    let (said, _) = call(&mut server, "recent_changes", &json!({}));
    assert!(said.contains("  M\tCompanies/Acme/Notes.md") && said.contains("  A\tCompanies/Acme/Moved.md"), "{said}");
    assert_eq!(said.matches("(subject not shown)").count(), 2, "{said}");
}

/// A vault can be a folder of a larger repository, whose other files are
/// outside too, and which git names from its own top.
#[test]
fn a_vault_inside_a_repository_is_committed_by_its_own_paths() {
    let base = tempfile::tempdir().unwrap();
    git(base.path(), &["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
        git(base.path(), &["config", key, value]);
    }
    let root = &base.path().join("my notes");
    write(root, ".daftar.toml", "[agents.profiles.work]\ninclude = [\"Work\"]\n");
    write(root, "Work/یادداشت من.md", "# One\n");
    write(root, "Work/Gone.md", "# Gone\n");
    write(root, "Bank/B.md", "# B\n");
    write(base.path(), "Work/Other.md", "zanzibar\n");
    commit_all(base.path(), "start zanzibar");
    write(root, "Work/یادداشت من.md", "# Two\n");
    write(root, "Work/New [1].md", "# New\n");
    write(root, "Bank/B.md", "# Changed\n");
    write(base.path(), "Work/Other.md", "changed\n");
    fs::remove_file(root.join("Work/Gone.md")).unwrap();
    let mut server = open(root, Some("work"));
    for path in ["Bank", "Bank/B.md", ".", "", "Work/..", ":/", "*", "../Work/Other.md", ".daftar.toml"] {
        assert!(call(&mut server, "commit", &json!({ "message": "x", "paths": [path] })).1, "{path}");
    }
    let (said, error) = call(&mut server, "commit", &json!({ "message": "mend the notes" }));
    assert!(!error && said.starts_with("committed\t"), "{said}");
    let status = git(root, &["-c", "core.quotePath=false", "status", "--porcelain"]);
    assert!(status.contains("Bank/B.md") && status.contains("Work/Other.md") && !status.contains("my notes/Work"), "{status}");
    let (said, _) = call(&mut server, "recent_changes", &json!({}));
    assert!(said.contains("mend the notes\n") && said.contains("  D\tWork/Gone.md") && said.contains("  A\tWork/New [1].md"), "{said}");
    assert!(said.contains("  M\tWork/یادداشت من.md") && leaks(&said).is_empty() && !said.contains("Bank"), "{said}");
    assert!(call(&mut server, "commit", &json!({ "message": "again" })).1);
}
