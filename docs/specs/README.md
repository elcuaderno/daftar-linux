# Specs shared by the three apps

Daftar for Linux (this repository), Daftar for macOS (`daftar-mac`) and Daftar for Android (`daftar-android`) share no code, but they share rules. A rule that more than one app keeps is written down here first, then built in each app against the same text and the same test cases, so the three can be compared line by line.

A spec says what the Markdown looks like, how each app reads and writes it, what changes it on each platform, how it is shown, and which tests every app must have. Everything stays plain Markdown that Obsidian and its Tasks plugin still read.

## Which app has what

A version is the first release that has the spec. "In part" is a release that has some of it, and the note says what is not there yet. "Next release" is built and in no release. "Not yet" is not built. A dash is not planned for that column. "Not declared" is an app that has not said.

<!-- features: made by `just features`, never by hand -->

| Spec | macOS | Linux | Android | `daftar-cli` | Notes |
| --- | --- | --- | --- | --- | --- |
| [Task reasons and custom statuses](task-reasons-and-statuses.md) | 0.7.0 | 0.6.0 | 0.57.0 | 0.6.0 | |
| [Outline: closing headings and sorting the headings under one](outline-closing-and-heading-sort.md) | 0.8.0 | 0.7.4 | 0.58.0 | 0.7.4 | `daftar-cli`: `sort-headings`, and the outline of `tui`. |
| [Properties: the front matter as a form](properties.md) | 0.5.0 | 0.8.1 | 0.61.0 | – | `daftar-cli`: `set-property` writes one property. |
| [Export: a note as a PDF, by `daftar-cli export`](export.md) | 0.14.0 | 0.9.0 | 0.61.0 | 0.9.0 | Android: its own PDF writer, without logos, math, Mermaid or footnotes. |
| [Repeating by the Jalali calendar](jalali-recurrence.md) | 0.15.0 | 0.13.0 | 0.60.0 | 0.13.0 | |
| [A Jalali task's days in the Jalali calendar](jalali-dates-on-tasks.md) | 0.38.1 | 0.39.0 | 0.74.0 | – | |
| [The holidays of a place, and the day picker](calendar-events.md) | 0.16.0 | 0.14.0 | not yet | 0.14.0 | `daftar-cli`: `events`. |
| [Pictures from the web, only when asked](remote-images.md) | 0.16.0 | 0.18.0 | 0.61.0 | – | |
| [New Task, and the created date in the task form](new-task.md) | 0.19.0 | 0.22.0 | 0.62.0 | – | |
| [Quick add: a new task typed as one line](quick-add.md) | 0.46.0 | not yet | 0.78.0 | – | macOS: New Task and quick capture; Today's field adds a task for today and reads no words. |
| [daftar-cli for a program: `--json` and `fmt --stdin`](cli-json.md) | 0.20.0 | 0.25.0 | – | 0.23.0 | macOS: runs it. Linux: runs it for Problems and the formatter. Android: `daftar-cli` cannot run there. |
| [The Problems panel, and formatting a note on leaving the editor](problems-and-format.md) | 0.20.0 | 0.25.0 | – | – | Android: `daftar-cli` cannot run there. |
| [Review Cards: the drills in the app](drill-review.md) | 0.20.0 | not yet | not yet | 0.20.0 | `daftar-cli`: `drill`, and the MCP tools. |
| [The job search's board](job-board.md) | 0.20.0 | not yet | 0.78.0 | – | Android: a list grouped by stage. `daftar-cli`: `jobs` and the MCP `job_pipeline` give the same data since 0.20.0. |
| [Search by meaning and related notes](meaning-search.md) | 0.20.0 | 0.20.0, in part | – | 0.20.0 | Linux: related notes in the inspector; not yet: the search by meaning. Android: `daftar-cli` cannot run there. |
| [The weekly review page](weekly-review.md) | 0.20.0 | not yet | 0.71.0, in part | 0.8.0 | Android: Today opens the newest review; not yet: the command, and the preview of a review not written yet. `daftar-cli`: `review` writes the note. |
| [Send to Daftar from other apps](send-to-daftar.md) | 0.20.0 | not yet | 0.24.0, in part | not yet | Android: shared or selected text goes to the scratchpad by the capture dialog; not yet: a target of its own for a new task. `daftar-cli`: `capture --scratchpad` is not there. |
| [Today's timeline: meetings and timed tasks on one axis](today-timeline.md) | 0.22.0 | 0.24.0 | 0.63.0 | – | `daftar-cli`: `agenda` lists the day since 0.25.0. |
| [Notes that open folded](folded-sections.md) | 0.24.0 | 0.27.0 | 0.64.0 | – | Android: the hint under the heading, its counts in the phone's language, folds kept by position. |
| [The language server: `daftar-cli lsp`](language-server.md) | – | – | – | 0.25.0 | Android: `daftar-cli` cannot run there. `daftar-cli`: for any editor, on the Mac too. |
| [A read-only vault, and the clone's own git identity](read-only-vault.md) | 0.25.0 | 0.28.0 | 0.65.0 | 0.28.0 | Android: its own key, so not the ssh command rule; the address for GitHub hosts only. |
| [Whether git may run in a vault](git-trust.md) | 0.39.0 | 0.41.0 | – | – | Android: makes its own clones. `daftar-cli`: runs git as a terminal does. |
| [The app's settings from the vault](vault-config.md) | 0.25.0 | 0.28.0 | 0.65.0 | 0.28.0 | macOS: a setting changed in the app goes to the vault since 0.26.0. Linux: a setting changed in the app goes to the vault since 0.29.0. Android: the keys it has a setting for; a setting changed in the app goes to the vault since 0.66.0. |
| [The Open Knowledge Format: concepts in the vault, and the vault as a bundle](open-knowledge-format.md) | 0.25.0 | 0.28.0 | 0.65.0 | 0.28.0 | macOS: sections 1 to 3. Android: sections 1 to 3. `daftar-cli`: the audit, the MCP tools and `okf export`. |
| [Several vaults on the desktop: a list, and a change without a restart](several-vaults.md) | 0.26.0 | 0.29.0 | – | 0.29.0 | Android: has several vaults of its own. `daftar-cli`: `vaults`. |
| [Notification rules: an alert when a note lacks today's heading](notification-rules.md) | 0.29.0 | 0.32.0, in part | 0.69.0, in part | 0.32.0, in part | macOS: an alert with no Markdown marks since 0.40.0. Linux: not yet: an alert with no Markdown marks. Android: not yet: an alert with no Markdown marks. `daftar-cli`: `agenda --notify`; not yet: an alert with no Markdown marks. |
| [Wide blocks: tables, code and pictures wider than the prose](wide-blocks.md) | 0.30.0 | 0.33.0 | 0.70.0 | – | macOS: the reader, and a wide picture in the editor. Linux: the reader, and a wide table in the editor. Android: the reader on a wide screen. |
| [Daftar's own settings in place of `.obsidian/`](no-obsidian-folder.md) | 0.30.0 | 0.33.0 | 0.70.0 | 0.33.0 | `daftar-cli`: `migrate-obsidian`. |
| [More of a vault's own settings: the working day, tasks, the digest, the job search, rules and folders](more-vault-settings.md) | 0.30.0 | 0.33.0 | 0.70.0 | 0.33.0 | Android: the folder direction in its reader only. |
| [The MCP server over HTTP: `daftar-cli mcp --http`](mcp-http.md) | – | – | – | 0.36.0 | `daftar-cli`: with the image `ghcr.io/elcuaderno/daftar-cli`. |
| [Work items: epics, IDs, dependencies, waiting, and the archive](work-items.md) | 0.33.1 | 0.37.0 | 0.71.0 | 0.37.0 | |
| [The redesign, waves 1 and 2: places, areas and the focus, a shorter Today, one command table](redesign.md) | 0.33.1 | 0.37.0 | 0.71.0 | 0.37.0 | Linux: `commands.json` version 2 first, version 3 with day planning, in each app. `daftar-cli`: section 16: `areas`, `--area`, `tasks --upcoming`. |
| [The look of a note: reader, editor and cursors](look.md) | 0.27.0 | 0.30.0 | 0.67.0, in part | – | macOS: part 2 since 0.28.0; the calm look since 0.39.0; code in the editor in the reader's colours since 0.41.0; four more themes since 0.42.0. Linux: part 2 since 0.31.0; the calm look since 0.42.0. Android: not yet: what the spec's last table lists; part 2 since 0.68.0; the calm look since 0.80.0; code in the editor in the reader's colours since 0.83.0; four more themes since 0.84.0. |
| [Planning the day across calendars: meetings by area, hours per area, a day plan, time blocked in the calendars](day-planning.md) | 0.38.1 | 0.39.0 | 0.74.0 | 0.39.0 | Android: with the blocked time of section 4. `daftar-cli`: `plan`, and the MCP `plan_day`. |
| [Nesting limits: what a note may nest](nesting-limits.md) | 0.39.0 | 0.41.0 | 0.79.0 | 0.41.0 | macOS: an expression of a base; the limits for filter lines, YAML and JSON since 0.40.0. Linux: an expression of a base; the limits for filter lines, YAML and JSON since 0.43.0. Android: an expression of a base; the limits for filter lines and YAML since 0.81.0. `daftar-cli`: an expression of a base; the limits for filter lines, YAML and JSON since 0.43.0. |
| [A part of the vault for an agent: `daftar-cli mcp --profile`](agent-scope.md) | – | – | – | 0.43.0 | |
| [Long notes: the archive of a note's history, and a limit on its words](long-notes.md) | – | – | – | 0.43.0 | `daftar-cli`: `archive-history`, and `note_words` in `[check]`. |
| [Old versions: a current state that names a version before the last](old-versions.md) | – | – | – | 0.43.0 | `daftar-cli`: `check --versions`. |
| [Tonight's read: one note to read each night](tonights-read.md) | 0.43.0 | not yet | 0.86.0 | 0.44.0 | macOS: the card and its chip on the Today page since 0.47.1. `daftar-cli`: `tonight`, and the rule in `agenda --notify`. |
| [The guided review: the late tasks one at a time, then the week ahead](guided-review.md) | 0.44.0 | not yet | 0.87.0 | 0.45.0 | macOS: File › Review Late Tasks…, with keys. Android: From Today's Slipped head and the drawer; the phone has no Review place. Finish's words are a toast.. `daftar-cli`: `late`, and the MCP `late_tasks`.. |
| [Trackers: one tap that writes a line in a note](trackers.md) | 0.44.0 | not yet | 0.87.0 | 0.45.0 | macOS: a card on Today, and a page. Android: The card on Home and Today, the page, the widget and the `tracker` rule.. `daftar-cli`: `track`, the MCP `trackers` and `log_tracker`, and the rule in `agenda --notify`.. |
| [Dates ahead: what expires, and what comes each year](dates-ahead.md) | 0.44.0 | not yet | 0.87.0 | 0.45.0 | macOS: a page, a line on Today and the reader's mark. Android: The page, Today's line, the reading view's mark and the `ahead` rule. A note opens at the field's heading, not at its line.. `daftar-cli`: `ahead`, the MCP `dates_ahead`, and the rule in `agenda --notify`.. |
| [The shopping list: one note as a list for the shop](shopping-list.md) | 0.44.0 | not yet | 0.87.0 | 0.45.0 | macOS: a page, with a field that adds an item or a pasted list; the rules of 2026-12-31 since 0.45.1. Android: The drawer's row and the launcher shortcut are there only when the vault sets `shopping.note`. The rules of 2026-12-31, the share target and the widget are there since 0.88.0.. `daftar-cli`: `shopping`, with `add` and `move`.; the rules of 2026-12-31 since 0.46.0. |

<!-- /features -->

A rule of a task line or of a repeat also has its cases in [`cases/`](cases/README.md), as data that the three apps run.

### Where the table comes from

The table is made by `tools/features.mjs`; an edit by hand fails CI. Each repository has a `features.json` at its root that says what its own app has, in the same change as the code: `daftar-mac`, `daftar-android`, and this one for the Linux app (`linux`) and `daftar-cli` (`cli`). This repository's file also lists the specs, in the table's order. `docs/specs/features/` holds a copy of the other two files.

| Field | What it is |
| --- | --- |
| `state` | `released`, `unreleased` (built, and waiting for a release), `partial`, `missing` or `not planned` |
| `version` | The first release with it, for `released` and `partial`; `null` for a `partial` that waits for its release |
| `lacks` | What is not there yet, for `partial` alone |
| `note` | A few words for the table, when they say something the state does not |
| `parts` | Parts that came in another release than the rest: `{"what": "part 2", "version": "0.31.0"}`, with `null` until the release |
| `evidence` | Files that must be in the repository, each a `path`, or `path#text` for a text the file must have |

- **`just features`** writes the table again after a change to `features.json`.
- **`just features-check`** checks this repository's file and the table, without the network. `just lint` runs it too, and CI.
- **`just features-refresh`** copies the other two files here, from the checkouts beside this one or else from GitHub, and writes the table. It takes a checkout as it is, on whichever branch.

`just release` here and `just bump` in the other two give the new version to everything that waits for it, so nobody edits a version by hand.

### What is checked, and what is not

Each repository's CI checks its own file: every spec and state is known, a version has a tag and is not newer than the app's own, the evidence is in the code, and nothing still waits for a release that has it. It warns when the tag of a version does not have the evidence. A spec with a `command` is also held to `commands.json`: an app where the command is `later` has not released the spec, and an app that offers the command does not lack it.

CI here reads the copies, so a commit in another repository never breaks it. When a copy is behind the other repository's `main`, CI only warns, and `just features-refresh` mends it.

A declaration can still be wrong. The evidence says that some code is there, not that it does all that the spec asks, and a spec with no command that an app has built and still calls `missing` is not found. The person who builds a spec is the one who changes its entry.

### Add a spec

1. Write `docs/specs/<name>.md`.
2. In `features.json` here, add `"<name>": {"title": "…"}` at the end of `specs`, with `"command"` when one row of `commands.json` is the way to it, and an entry under both `linux` and `cli`; `{"state": "missing"}` is enough until it is built.
3. Run `just features`. The other apps are "not declared" until each adds its own entry, in the change that builds it or before.
