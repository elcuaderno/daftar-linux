# Work items: epics, IDs, dependencies, waiting, and the archive

Shared by Daftar for Linux (Rust, `daftar-linux`), macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`). Everything stays plain Markdown that the Obsidian Tasks plugin (emoji format) still reads: the task line keeps its shape, an epic is an ordinary note with front matter, and the settings are TOML in `.daftar.toml`. This spec builds on [Task reasons and custom statuses](task-reasons-and-statuses.md) and [More vault settings](more-vault-settings.md); where it changes them, it says so.

The model has four levels:

| Level | What it is in the vault |
| --- | --- |
| Context | A note of tasks, one per client or area of life (`Tasks/HatchUp.md`) |
| Epic | A note whose front matter has `type: epic` |
| Story | A task line with sub-tasks, or a task line that links to a note of its own |
| Task | A task line |

Only the epic is new as data. A story stays a task line; it is a word for the reader, not a type the apps check.

## 1. Settings

A new `[work]` table in `.daftar.toml`. Every key is optional; the defaults are written here.

```toml
[work]
archive_folder = "Tasks/Archive"     # where `tasks archive` moves closed work
archive_after_days = 90              # a closed tree older than this is archived
tasks_folder = "Tasks"               # the notes `tasks archive` reads (this folder, not its subfolders)
epic_statuses = ["backlog", "planned", "active", "done", "dropped"]
epic_closed = ["done", "dropped"]    # an epic with one of these is closed
reason_max = 120                     # the audit warns about a longer reason or waiting field
```

- An unknown key is ignored, and a value of the wrong type is the default, as the other tables do. `epic_closed` values that are not in `epic_statuses` are ignored.
- The settings are read when the vault opens and again when `.daftar.toml` changes, with the other vault settings. A setting changed in an app's settings screen is written back to `[work]`, as [The app's settings from the vault](vault-config.md) says, where an app has a screen for it (none is required).
- `ConfigFile::TEMPLATE` (Linux) and the Mac's template get the table with its defaults, commented out.

## 2. Statuses: the `ON_HOLD` type and the category

### 2.1 `ON_HOLD`

`ON_HOLD` is a sixth status type, as in the Obsidian Tasks plugin. An `ON_HOLD` status is open (not closed), it is not "in progress" for the In Progress column, and the board shows it in a column of its own, **Waiting**, between In Progress and Done, present only when the vault has an `ON_HOLD` status. Dropping a card on Waiting sets the vault's first `ON_HOLD` status and asks "Waiting for" (§4.3).

`status.type is on_hold` works in queries, and `task.status.type` is `"ON_HOLD"` in expressions.

### 2.2 The category

Each status has a category, one of `backlog`, `unstarted`, `started`, `completed`, `canceled`, as Linear and Plane have. Views and counts that need "how far along" read the category, never the symbol.

```toml
[tasks.statuses.waiting]
symbol = "w"
name = "Waiting"
next = "x"
type = "ON_HOLD"
category = "started"
```

- `category` is optional. Without it: `TODO` is `unstarted`, `IN_PROGRESS` and `ON_HOLD` are `started`, `DONE` is `completed`, `CANCELLED` is `canceled`, `NON_TASK` has none.
- A `category` that does not fit the type is the type's default: an open type (`TODO`, `IN_PROGRESS`, `ON_HOLD`) takes only `backlog`, `unstarted` or `started`; `DONE` only `completed`; `CANCELLED` only `canceled`. Closed stays the type's rule (§2 of the reasons spec), never the category's.
- Queries: `status.category is <c>`, `status.category is not <c>`, `group by status.category`; `task.status.category` in expressions (`""` for `NON_TASK`).

## 3. Fields on a task line

### 3.1 Inline fields: `reason`, `waiting`, `epic`

The `[reason:: …]` rules of the reasons spec (§1) become the rules of an **inline field** with any of three keys: `reason`, `waiting`, `epic`. Each key is read on its own: the first field with that key (case-insensitive) is its value, and a later one with the same key stays text. A write of a field, set or cleared, removes every later field with its key, so the value written is the one read back and a cleared key leaves no later copy to be read as its value. The value ends at the balancing `]`, so `[[links]]` work. The task's text, as the apps show and match it, is the description without all three fields, the spaces around each folded into one.

Writing puts the fields one space after the text, before the signifiers, always in the order `reason`, `waiting`, `epic`, whatever order they were read in:

```markdown
- [w] Release Bayat to production [reason:: staging checks first] [waiting:: Alireza] [epic:: [[Bayat Staff Panel]]] ⏳ 2026-12-02
```

The value rules of `reason` (trim, newlines to spaces, brackets that do not balance become parentheses, an empty value removes the field) hold for all three. Any other `[key:: value]` stays part of the text, as today.

- **`waiting`** names who owes the next step: a person, a team or a company, as plain text or a wikilink. It belongs to the status it was given with, as a reason does: whenever an app changes the task's status (tick, picker, board drop, CLI, MCP), the `waiting` field is removed, unless the change itself gives a new one.
- **`epic`** puts the task in an epic (§5) when its place does not. A status change never removes it, and the next occurrence of a repeating task keeps it.

### 3.2 The ID, `🆔`

`🆔 <id>` is the Tasks plugin's signifier, already read and kept by every app. An ID is one or more of `A–Z a–z 0–9 - _`; anything else after `🆔` is no ID.

- **A new ID** is `<prefix>-<4 characters>`, the characters drawn at random from `23456789abcdefghjkmnpqrstuvwxyz` (no `0 1 i l o`). The prefix is the `prefix` property in the front matter of the note that holds the task, lower-cased, with every character outside `a–z 0–9` removed, and cut to its first 24 characters, so the whole ID stays within the 32 characters a signifier's value is read up to; with no usable prefix, the ID is 6 random characters with no hyphen. A new ID is drawn again until no task in the vault has it.
- **An app or a command adds an ID** only when asked (the "Add ID" action, `daftar-cli tasks id`, the MCP's `add_task_id`) or when a task becomes a blocker (§3.3). Ticking, editing and moving a task never adds one.
- **Repeating tasks:** when a repeating task is completed, the new open occurrence keeps the `🆔` and the completed copy loses it (and its `⛔` stays only on the open occurrence too). The Tasks plugin does the opposite; Daftar's way keeps links pointing at the work still to do, and keeps IDs unique.
- **Where it is written:** among the signifiers after the rule, as now (`🏁`, `⛔`, `🆔` in that order, before the dates).

### 3.3 Dependencies, `⛔`

`⛔ <id>,<id>` lists the tasks that must be closed before this one can start (finish-to-start). Commas separate IDs, spaces around them are ignored, and an empty entry is skipped.

- **Blocked:** an open task is blocked when one of its `⛔` IDs is the ID of an open task in the vault. An ID that no task has blocks nothing (the audit reports it, §7). A closed task is never blocked.
- **Blocking:** an open task is blocking when an open task lists its ID in `⛔`.
- **Adding a dependency** ("Blocked by…" in an app, `daftar-cli tasks block`, the MCP's `link_tasks`): if the blocker has no ID, it gets a new one (§3.2) in the same write; the blocked task gets the ID appended to its `⛔` list (a new `⛔` signifier when it had none); an ID already in the list is not added twice; a task cannot block itself. Both lines are written in one pass of the vault edits, each refused when its line moved, as the other task writes are.
- **Removing a dependency** takes the ID out of the list, and the `⛔` signifier when the list becomes empty. The blocker keeps its ID.

## 4. How a task is shown

### 4.1 The marks on a task row

Wherever a task row is shown outside the raw editor (Today, task lists, query results, board cards, the reader), after the reason's `💬` mark:

- **Waiting:** `👤 Alireza` in the same muted style as the reason (SF Symbol `person`, Material `Icons.Outlined.Person`, a symbolic person icon in GTK).
- **Blocked:** `🔒 <text of the first open blocker>`, and `+N` when more open blockers block it, in the warning colour. Activating the mark (click, tap, Return on it) opens the blocker's note at its line. When the text of the blocker is longer than 40 characters it is cut at 40 with `…`.
- **The epic:** the epic note's name as a small muted chip, shown only in views that mix epics (Today, Ready, Waiting, queries without `group by epic`), never in the epic's own panel.
- **The ID** is not shown on the row. It is shown in the task form and the task's menu ("Copy ID").

In the raw Markdown editor the fields stay as written; `[waiting:: …]` and `[epic:: …]` may be styled muted as `[reason:: …]` is.

### 4.2 The task form and menu

The task edit form, where an app has one, gets:

- **Waiting for**: a text field for the `waiting` field, shown for every status.
- **Epic**: a text field (a note picker where the app has one) for the `epic` field.
- **ID**: the task's ID, read-only, with **Add ID** when it has none and **Copy** when it has one.
- **Blocked by**: the IDs of `⛔`, each with the blocker's text and a remove button, and **Add…**, which picks a task (search by text over open tasks) and adds the dependency (§3.3).

The task's context menu (or long press) gets **Copy ID** / **Add ID**, and **Blocked by…** for the same picker.

### 4.3 Asking who

Choosing an `ON_HOLD` status (in a picker, a menu, a drop on the Waiting column) asks "Waiting for" first, as cancelling asks for a reason (§4 of the reasons spec): one text field, prefilled with the current `waiting` value, focused, with **Set** (Return) and **Back** (Escape: nothing changes). An empty field sets the status with no `waiting` field.

## 5. Epics

### 5.1 The epic note

An epic is a note, not hidden, whose front matter has `type: epic` (key and value case-insensitive, the value trimmed and its quotes taken off). From its front matter:

| Property | Use |
| --- | --- |
| `status` | A value of `epic_statuses`; anything else (or none) is the first of `epic_statuses`. |
| `target` | A day, `YYYY-MM-DD`; anything else is no target. |
| `id` | Shown on the card; not checked. |

An epic is **closed** when its status is in `epic_closed`.

### 5.2 Which tasks belong to an epic

A task's epic is found in this order, and the first that gives a note wins:

1. **Its own `[epic:: …]` field**: the note its first wikilink resolves to (as every wikilink resolves), or, with no wikilink, the note whose name or alias is the text (case-insensitive). The note must be an epic; when it is not, the field is ignored here (the audit reports it).
2. **Its parent task's epic**, by these same rules, up the tree of sub-tasks.
3. **The heading it sits under**: the nearest heading above the task (any level, up through the heading chain) whose text, trimmed, is exactly one wikilink (`## [[Pathinnova]]`, `## [[Companies/Hatchup/Pathinnova|Pathinnova]]`) to an epic note. A heading with other words beside the link does not count.
4. **The note it is in**: a task inside an epic note belongs to that epic.

A task with none of these has no epic.

### 5.3 An epic's progress

Over the tasks that belong to an epic, top-level and sub-tasks alike:

- `done` counts the `completed` category, `canceled` the `canceled` category, `open` the open tasks, `blocked` the open blocked ones, `waiting` the open `ON_HOLD` ones.
- `total` is `done + open`; canceled tasks are out of the total. `progress` is `done / total`, and nothing (not 0%) when `total` is 0.

### 5.4 The Epics board

A new view, **Epics**: the epics as cards in columns by `status`, one column for each of `epic_statuses` in order, the closed ones folded into one **Closed** column at the end as the Job Board folds its closed stages (§2 of [the job board spec](job-board.md)), with the same unfold toggle.

- **A card** shows the epic's name, the context it lives in (its folder's name), the target day (red when it has passed and the epic is open), a progress bar with `done/total`, and the counts of `blocked` and `waiting` when they are above 0. A folder's logo, as the Job Board draws it, leads the card when the epic's folder (or a parent folder) has one.
- **Order in a column:** the soonest target first, epics without a target after them, then by name, then by path.
- **A click** opens the epic note. **Dropping a card** on another column (or **Move to**) sets the note's `status` property by the properties writer, with the same rules as a Job Board move (§3 of the job board spec): one line changes, nothing else is written, the editors save first, and the write is refused when the status on disk is no longer the one the card showed. A note with no `status` line gets one added at the end of its front matter.
- Opening: macOS Go › Show Epics (⌘9, was ⇧⌘E), Linux Ctrl+9 (was Ctrl+7) and, from wave 2 of [the redesign](redesign.md), the sidebar's Tasks › Epics row, Android the navigation drawer "Epics" and, from wave 2, the Tasks segments; the command palette entry "Show Epics" where there is a palette ([the command table](redesign.md#8-the-command-table-wave-1), `go.epics`), and `daftar://open?path=epics`.

### 5.5 The epic's panel in the reader

When the open note is an epic, the reader shows a panel above the note's first line: `Epic · <status> · <done>/<total> done · <blocked> blocked · <waiting> waiting · target <day>` (parts that are 0 or absent left out), and under it the epic's open tasks as task rows (§4.1), grouped by the note that holds them, each ticking and opening as a task row does. The panel is folded to its first line by a disclosure control, and remembers that per note for the session. The editor shows nothing new.

## 6. The Ready and Waiting views

Two task lists beside Today:

- **Ready**: the open tasks that are not `ON_HOLD`, not blocked, and whose start (`🛫`) and scheduled (`⏳`) days, where they have them, are today or earlier. A task with neither date is ready. Grouped by note, then heading; inside a group, by due day (none last), then priority, then position.
- **Waiting**: the open tasks that are `ON_HOLD` or have a `waiting` field. Grouped by the `waiting` value (case-insensitive, its wikilink's display text when it is one), those with none under **Someone**; inside a group, the oldest `⏳` first, then position.

The tasks of the shopping list's note are in neither ([shopping-list.md](shopping-list.md) §1).

The apps compute both lists directly by these rules, and the CLI (§8) and the MCP server (§9) give the same lists.

## 7. Queries

Added to each app's TasksQuery, case-insensitive like the rest:

| Line | Matches |
| --- | --- |
| `is blocked` / `is not blocked` | §3.3 |
| `is blocking` / `is not blocking` | §3.3 |
| `has id` / `no id` | a `🆔` |
| `id is <id>` / `id includes <text>` | the ID, exact or substring |
| `has waiting` / `no waiting` | a `waiting` field |
| `waiting includes <text>` / `waiting does not include <text>` | substring of the `waiting` value |
| `has epic` / `no epic` | an epic by §5.2 |
| `epic includes <text>` / `epic does not include <text>` | substring of the epic note's name |
| `status.category is <c>` / `is not <c>` | §2.2 |
| `group by epic` | the epic note's name, `No epic` for none |
| `group by waiting` | the `waiting` value, `Someone` for none |
| `group by status.category` | the category |

Expressions: `task.id` (string or null), `task.dependsOn` (array of strings), `task.isBlocked`, `task.isBlocking` (booleans), `task.waiting` (string or null), `task.epic` (the epic note's name, or null), `task.status.category`. `description includes` sees neither field.

## 8. `daftar-cli`

- `daftar-cli tasks` gets `--ready`, `--waiting`, `--blocked`, `--epic <note>` and `--id <id>`, each a filter by the rules above; `--json` adds `id`, `depends_on`, `blocked`, `waiting`, `epic` to each record.
- `daftar-cli tasks id <note>:<line>` adds an ID to that task (or prints the one it has) and prints it.
- `daftar-cli tasks block <note>:<line> --by <id or note:line>` adds the dependency (§3.3); `--remove` takes it away.
- `daftar-cli epics` lists the epics: status, target, `done/total`, blocked, waiting, path; `--all` includes the closed ones; `--json` one record each.
- `daftar-cli tasks archive [--days N] [--dry-run] [<note>…]` (§10).
- `daftar-cli check` gets the warnings of §11.

## 9. The MCP server

New tools, read-only unless marked:

- `get_task {id}`: the task with that ID: note, line, raw line, text, status (symbol, name, type, category), dates, reason, waiting, epic, depends_on with each blocker's text and status, and the tasks it blocks.
- `ready_tasks {limit?}`, `waiting_tasks {}`: the views of §6.
- `epic_status {note}`: the epic's properties, progress (§5.3), its open tasks with IDs, and the blocked ones with their blockers.
- `epics {all?}`: as `daftar-cli epics`.
- `add_task_id {note, line, text}` (writes): adds an ID, returns it.
- `link_tasks {note, line, text, blocked_by}` (writes): `blocked_by` is an ID or `{note, line, text}`; adds the dependency.
- `set_task_status`, `toggle_task`, `edit_task` and `postpone_task` accept `id` in place of `note`, `line` and `text`. The task is found by its ID at the time of the write; an ID that two tasks have is refused, naming both.
- `set_task_status` and `edit_task` accept `waiting` and `epic`, as they accept `reason`.

## 10. The archive

`daftar-cli tasks archive` moves closed work out of the task notes, so the open plan stays short. Only the CLI does it; the apps show the archive notes as ordinary notes.

- **Which notes:** the given notes, else every note directly in `tasks_folder` (not in its subfolders, and never in `archive_folder`).
- **A tree** is a top-level task line (no indentation) with every following line that is indented more than it or blank, up to the next line that is neither; blank lines at the end of the tree are not part of it. So a loose list, with a blank line between a task and its sub-task, keeps the sub-task in the tree. A tree is archived when every task line in it is closed, and the newest `✅` or `❌` day in it is more than `archive_after_days` (or `--days`) days before today. A tree with no `✅` or `❌` day is never archived.
- **Where it goes:** `<archive_folder>/<note's name> <year>.md`, the year of the tree's newest close day. Inside it, the tree goes under the same heading chain it had in its note (each heading created, at its level, when the archive note lacks it, after the existing content of its parent heading), appended after the last line of that section, with one blank line before a heading and none between task lines. Lines before the first heading go at the top of the archive note, after its front matter.
- **The archive note** is created with this front matter when it does not exist, and nothing else: `archived_from: "[[<note's name>]]"`.
- **The source note** loses the tree's lines, and blank lines that would then stand two in a row become one. A heading left with no lines under it stays.
- `--dry-run` prints, for each note, the trees it would move and where, and writes nothing. Without it, the command prints the same and writes. It never commits.
- **Safety:** the command reads each note, computes its result, and writes the archive notes first and the source note last; when a source note changed on disk between the read and the write, that note is skipped with a message and its archive lines are not written. When an archive note cannot be written, the archive notes already written for that source note are put back as they were, the source note is not changed, and the command stops with an error.
- IDs move with their lines, so a `⛔` to an archived task still resolves (to a closed task, which blocks nothing).

## 11. The audit

`daftar-cli check` gets these warnings (warnings, never errors, so a vault does not fail CI by growing):

| Rule | When |
| --- | --- |
| `task-id-duplicate` | Two task lines have the same `🆔`; reported on each. |
| `task-depends-unknown` | A `⛔` ID that no task has. |
| `task-depends-cycle` | A task depends on itself through a chain of `⛔`; reported once per cycle, on its first task in vault order. |
| `task-closed-parent` | A closed task has an open sub-task. |
| `task-epic-not-epic` | An `[epic:: …]` field that does not resolve to an epic note. |
| `task-field-long` | A `reason` or `waiting` value longer than `reason_max` characters. |
| `epic-active-empty` | An open epic whose status is not the first of `epic_statuses` has no open task. |

A vault turns one of them off for some notes with `[check.skip]` in its `.daftar.toml`, the rule's id to a list of notes or folders (`task-closed-parent = ["Tasks/Interviews.md"]`): a record where a closed parent with an open sub-task, or a long reason, is how it is kept on purpose. It is the audit's, not the apps': Daftar for macOS and Android run `daftar-cli check`, so they need nothing of their own.

## 12. Tests every app must have

Ported by name in each app, with these inputs and results (today is 2026-12-01 unless said):

1. `inlineFieldsAreReadByKey`: `- [w] Ship [reason:: staging first] [waiting:: [[Alireza]]] [epic:: [[Bayat]]] ⏳ 2026-12-02` → text `Ship`, reason `staging first`, waiting `[[Alireza]]`, epic `[[Bayat]]`; `- [ ] A [waiting:: x] B [waiting:: y]` → text `A B [waiting:: y]`, waiting `x`.
2. `inlineFieldsAreWrittenInOrder`: setting waiting `Arian` and epic `[[E]]` on `- [ ] T [epic:: [[Old]]] 📅 2026-12-05` → `- [ ] T [waiting:: Arian] [epic:: [[E]]] 📅 2026-12-05`.
3. `aStatusChangeDropsWaitingButKeepsTheEpic`: `- [w] T [waiting:: Arian] [epic:: [[E]]] ⏳ 2026-11-20` set to `/` → `- [/] T [epic:: [[E]]] ⏳ 2026-11-20`; ticked → `- [x] T [epic:: [[E]]] ⏳ 2026-11-20 ✅ 2026-12-01`.
4. `onHoldIsOpenAndStarted`: statuses with `[tasks.statuses.waiting]` as in §2.2 → `w` is `ON_HOLD`, open, category `started`; a `DONE` status with `category = "backlog"` is `completed`; a `TODO` status with `category = "backlog"` is `backlog`.
5. `aNewIdTakesTheNotesPrefix`: front matter `prefix: "HU!"` → an ID matching `^hu-[23456789abcdefghjkmnpqrstuvwxyz]{4}$`; no prefix → `^[23456789abcdefghjkmnpqrstuvwxyz]{6}$`; with a random source that first returns an ID already in the vault, the second draw is used.
6. `aRepeatingTaskKeepsItsIdOnTheOpenOccurrence`: `- [ ] Pay 🔁 every month ⛔ a1 🆔 hu-k3f9 ⏳ 2026-12-01` ticked → `- [ ] Pay 🔁 every month ⛔ a1 🆔 hu-k3f9 ⏳ 2027-01-01` and `- [x] Pay 🔁 every month ⏳ 2026-12-01 ✅ 2026-12-01`.
7. `blockedAndBlocking`: tasks `- [ ] A 🆔 a1`, `- [ ] B ⛔ a1, zz`, `- [x] C 🆔 c1`, `- [ ] D ⛔ c1` → B blocked (by A), A blocking, D not blocked, C not blocking; ticking A makes B not blocked.
8. `addingADependencyGivesTheBlockerAnId`: blocker `- [ ] A ⏳ 2026-12-02` in a note with `prefix: hu`, blocked `- [ ] B ⛔ x9 📅 2026-12-05` → A becomes `- [ ] A 🆔 hu-XXXX ⏳ 2026-12-02` and B `- [ ] B ⛔ x9,hu-XXXX 📅 2026-12-05` (the same ID); adding it again changes nothing; a task blocking itself is refused.
9. `theEpicComesFromFieldParentHeadingOrNote`: epic notes `E1.md` and `E2.md` with `type: epic`, and `Tasks/T.md`:

    ```markdown
    ## [[E1]]

    - [ ] a
        - [ ] b
    - [ ] c [epic:: [[E2]]]
        - [ ] d

    ## [[E1]] and more

    - [ ] e
    ```

    → a, b in E1; c, d in E2; e has none. A task inside `E2.md` is in E2. A heading `## [[NotAnEpic]]` gives nothing.
10. `anEpicsProgressLeavesCanceledOut`: an epic with tasks `[x]`, `[x]`, `[-]`, `[ ]`, `[w]` and a blocked `[ ]` → done 2, canceled 1, open 3, total 5, waiting 1, blocked 1; with only a `[-]`, total 0 and no progress.
11. `theEpicsBoardHasAColumnPerStatus`: `epic_statuses` default; epics with `status: active` (target 2026-12-20), `status: active` (no target), `status: Shipped` (unknown → `backlog`), `status: done` → `active` holds the one with the target first; `backlog` holds the unknown; `done` is in Closed.
12. `aMoveWritesOnlyTheStatusLine`: `---\ntype: epic\nstatus: "active"\n---\n# E\nstatus: active\n` moved to `done` → only the front matter line, now `status: "done"`; moving it again from `active` is refused; `---\ntype: epic\n---\n` moved to `planned` → `---\ntype: epic\nstatus: planned\n---\n`.
13. `readyAndWaiting`: `- [ ] a`, `- [ ] b ⏳ 2026-12-02`, `- [ ] c 🛫 2026-11-30`, `- [w] d`, `- [ ] e [waiting:: Arian]`, `- [ ] f ⛔ g1`, `- [ ] g 🆔 g1` → Ready: a, c, e, g (e is ready: waiting alone does not hold a task; f is blocked; b is not due; d is on hold); Waiting: `Arian` → e, `Someone` → d.
14. `queriesForTheNewFields`: on the tasks of 7, 9 and 13, `is blocked` → B, f; `has id` → A, C, g; `waiting includes arian` → e; `epic includes E1` → a, b; `group by epic` names `E1`, `E2`, `No epic`; `status.category is started` → d (and any `/`).
15. `theArchiveMovesOldClosedTrees` (today 2026-12-01, 90 days):

    ```markdown
    # Ctx

    ## A

    - [x] old ✅ 2026-01-10
        - [x] sub ✅ 2026-01-09
    - [x] recent ✅ 2026-11-20
    - [x] mixed ✅ 2026-01-10
        - [ ] open sub

    ## B

    - [-] dropped ❌ 2025-12-30
    ```

    → `Tasks/Archive/Ctx 2026.md` gets `## A` with `old` and its sub; `Tasks/Archive/Ctx 2025.md` gets `## B` with `dropped`; the source keeps `# Ctx`, `## A` with `recent` and `mixed`, and an empty `## B`; both archive notes start with `archived_from: "[[Ctx]]"` front matter. `--dry-run` writes nothing. A tree with no close day stays.
16. `theAuditFindsTheNewProblems`: duplicate `🆔 x1` on two lines → two `task-id-duplicate`; `⛔ nope` → `task-depends-unknown`; `A 🆔 a ⛔ b` and `B 🆔 b ⛔ a` → one `task-depends-cycle`; `[x]` parent with `[ ]` child → `task-closed-parent`; a 121-character reason → `task-field-long`; an `active` epic with only done tasks → `epic-active-empty`.
17. The robustness line: for made-up task lines, parsing the fields, finding the epic, computing blocked, and writing a field or a dependency never fail, and a write changes only the lines it names.
18. `aWriteOfAFieldRoundTripsPastASecondFieldWithItsKey`: setting waiting `Arian` on `- [ ] A [waiting:: x] B [waiting:: y]` → `- [ ] A B [waiting:: Arian]`, read back as waiting `Arian`; clearing the epic of `- [ ] T [epic:: [[Old]]] U [epic:: [[Other]]]` → `- [ ] T U`, with no epic.
