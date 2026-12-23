# A part of the vault for an agent: `daftar-cli mcp --profile`

Kept by `daftar-cli` (`daftar-linux`). Daftar for macOS runs `daftar-cli`; an app that starts an MCP server of its own must keep these rules.

`daftar-cli mcp` serves the whole vault: an agent asked about one company can also read the folders of identity papers and bank records. A **profile** serves a part of it. The vault names its profiles, the server is started with one, and for every tool the rest of the vault is not there.

## 1. The profile

In the vault's `.daftar.toml`:

```toml
[agents.profiles.work]
include = ["Companies/Acme", "Tasks/Acme.md"]
exclude = ["Companies/Acme/Contracts"]
read_only = true
```

```bash
daftar-cli mcp --profile work
daftar-cli mcp --profile work --http 0.0.0.0:8080
```

| Key | Value |
| --- | --- |
| `include` | The folders and files served, by vault path. Needed, and not empty: a profile never means the whole vault. |
| `exclude` | Folders and files under them that are kept back. It wins over `include`. |
| `read_only` | `true` leaves out the tools that write, as `--read-only` does. Not set is `false`. |

- **Paths, not patterns.** A path is compared by whole names: `Companies/Acme` holds `Companies/Acme/Notes.md`, not `Companies/Acme2`. There is no wildcard. A path that is absolute, or has `..`, `.`, an empty name, a `\` or a name that starts with `.`, is refused. One `/` at the end is dropped.
- **Case.** On a disk that ignores case, two spellings name one file. So `include` is compared with case and `exclude` without: each errs towards serving less. Unicode forms (NFC, NFD) are one.
- **Symbolic links** are not followed, as the index follows none, and a path that a link leads out of the profile is refused.
- **`.daftar.toml` is never served or written**, nor is any other file or folder whose name starts with `.`, so an agent cannot change its own limits.
- `--read-only`, a read-only clone and `[agents] read_only_clones` ([a read-only vault](read-only-vault.md), section 5) hold as before. The narrowest wins.
- Without `--profile` nothing changes: the server serves the whole vault. The profile is the choice of whoever starts the server.

## 2. It fails closed

The server does not start, prints why on stderr and exits 1, when:

- there is no `.daftar.toml`, it is not valid TOML, or it has no such profile;
- `include` is missing, empty or not a list of paths, or another key has a value of the wrong kind;
- the table has a key that is none of the three: a mistyped `exclude` must not open what it was to keep back;
- a path in `include` or `exclude` names nothing in the vault, for the same reason.

The file is read again at each message, as a pull or a person may change it. A changed profile is put **on top of** the one the server has: what both give is served. So a narrower profile holds at once, and a wider one only after the server is started again. While the profile is gone or malformed, every request is answered with a JSON-RPC error (`-32000`) that does not quote the file.

## 3. One place, not one check a tool

- **The scope is on the vault, for the whole process.** `AgentScope::confine(root)` (`daftar-core`, `agent_scope.rs`) puts it there, and it cannot be taken off. `Vault::scan`, `read`, `read_all`, `update_in_place` and `empty_folders`, and `VaultEdits::within`, which every write of a listed tool goes through, ask it by the vault's folder. A function that builds an index of its own, as the audit and the day's plan do, is held to it without knowing of it. A parameter would have to be passed through all of them, and the one that forgot it would leak.
- **So the index has only the profile's files**, and what is made from it has too: search and its snippets, the vectors, links, backlinks, tags and counts, tasks, queries, epics, the job pipeline, drills and the audit. A link to a note outside reads as a link to a note that does not exist yet.
- **The vectors of search by meaning** are in a file of the profile's own, since bringing the vault's own file up to a part of the notes would drop the rest.
- **What is not made from the index** is narrowed where it is made (section 4).
- **A tool is served only when it is listed** in `SERVED` (`crates/daftar-cli/src/mcp/profile.rs`). A new tool is not served under a profile until someone decides, and the test `every_tool_is_served_or_left_out` fails until then.
- **A refusal does not tell a hidden path from one that is nowhere**: both get the same answer.

## 4. The tools that differ

| Tool | With a profile |
| --- | --- |
| `move_note` | Not served. It rewrites the links in every note, the hidden ones too; to leave those broken with no word of it would be damage, and to refuse would tell of them. |
| `doctor` | Not served. It names files of the whole repository. |
| `commit` | Commits the changed files of the profile, or those of them that are named. What else is changed or staged stays as it is. It neither pulls nor pushes: a sync is the whole vault's, and the person's. What git or a hook says is not passed on. |
| `recent_changes`, `note_history`, and the commits in `vault_brief` and `note_context` | The commits that changed a file of the profile, with those files alone. The subject is shown only when the commit changed no other file, since it speaks of all of them. Renames are off, as they name the old path, so a note's history starts at its present path. |
| `areas`, and each tool's `area` | The areas that have a note or folder in the profile, or a folder above it, and of their paths only those. |
| `daily_note`, `capture`, `append_to_note` to `daily` | Refused, without the note's path, when the settings put that note outside. A new daily note takes nothing from a template outside. |
| `plan_day` | Plans around the meetings of the week notes only when `Calendar/` is in the profile. |
| `check_vault` | `profile` may only be `audit`: another name would tell which sections `.daftar.toml` has. |

`initialize` tells the agent its `include` list, and not that anything is excluded.

## 5. What it does not do

**It limits this server, not the agent.** An agent that can also read files or run commands on the computer reads the vault's folder without Daftar, `daftar-cli` with no profile included. A profile is worth something for an agent that has only the MCP server: one on another computer (`--http`), in a container, or with its file and shell tools off or kept away from the vault's folder. A vault that must not be read on a computer must not be cloned there.

What still tells of the rest of the vault:

- **The text of the served notes.** `[[Bank/Card]]`, an ID in a `⛔`, or a sentence about a hidden note is part of the note that says it. The subject of a commit that changed only served files is told as it is written.
- **The settings.** The task statuses, and the name of an area that has a folder both in and out of the profile.
- **That a commit changed something else**, by its subject not being shown, and the author and time of such a commit.
- **The audit is of the part**: a picture only a hidden note shows is reported as unused, and a link to a hidden note as a link to none.
- **A new task ID** is unique among the served notes. A hidden task may have it by chance, one in 900,000 for each with its prefix.
- **Time**: the walk still passes over every file, so an answer takes as long as the whole vault's.

## 6. Tests

1. `every_listed_tool_keeps_to_the_profile`: a vault whose hidden notes link to the served ones and share their words, tags, IDs, stages and commits, and hold words of their own. Every tool of the server's own `tools/list` is called through the protocol, those that write too. No answer has a hidden word or name; a hidden path is answered as one that is nowhere; and no hidden file changes. A tool with no call in the test's table fails it.
2. `the_same_calls_tell_everything_with_no_profile`: the same calls do tell the hidden words without the profile, so the test above tries something.
3. `every_tool_is_served_or_left_out`.
4. `a_profile_that_is_not_right_stops_the_server` and `a_running_profile_only_gets_narrower` (section 2), and `a_read_only_profile_has_no_writing_tool`.
5. `a_link_or_a_path_out_of_the_profile_is_not_followed`: symbolic links to a file and a folder, `..`, absolute paths and `\`, for every listed tool that takes a path.
6. `a_commits_subject_is_told_only_when_all_it_changed_is_in_the_profile`, `a_vault_inside_a_repository_is_committed_by_its_own_paths` and `a_new_daily_note_takes_no_text_from_a_hidden_template`.
7. `a_profile_holds_over_http`: the same over `--http`, and a wider profile written while it serves opens nothing.
8. In `daftar-core`: `a_scope_holds_whole_parts_of_a_path`, `a_rule_that_is_no_path_is_refused`, `a_rule_that_names_nothing_is_found` and `a_confined_vault_is_walked_read_and_written_only_in_its_scope`.
