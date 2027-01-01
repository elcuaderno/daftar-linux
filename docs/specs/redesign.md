# The redesign, waves 1 and 2: places, areas and the focus, a shorter Today, one command table, and the shared look

Shared by Daftar for Linux (Rust, `daftar-linux`, with `daftar-cli`), macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`). Everything stays plain text. The vault's Markdown does not change: a place is a view of what the vault already holds, an area is a table of `.daftar.toml` and never a property, a tag or a field on a task line, and the focus is app state that is never written to the vault. The only new data are three tables in `.daftar.toml` (`[areas.<id>]`, `[sidebar]` and `[today]`) and one file of commands beside this spec, [`commands.json`](commands.json), which Linux reads where it is and the other two apps keep a copy of.

This spec is the Daftar Redesign (`Tools/Daftar Redesign.md` in the vault) as rules. It builds on [Work items](work-items.md) (Ready, Waiting, `ON_HOLD`, the `waiting` field, epics), [Today's timeline](today-timeline.md), [The job search's board](job-board.md), [The weekly review page](weekly-review.md), [Review Cards](drill-review.md), [New Task](new-task.md), [The holidays of a place](calendar-events.md), [A read-only vault](read-only-vault.md), [The app's settings from the vault](vault-config.md) and [More vault settings](more-vault-settings.md). Where it changes one of them, it says so, and §18 lists every such change.

Parham decided on 2026-12-01, and every rule below keeps these:

1. **Wave 1 first, then wave 2**, on macOS, Linux and Android. Wave 3 (the single Tasks place, the one-line quick add, the Inbox's triage keys, Job Search on Linux and Android, the platform passes, the context-aware palette) waits until he has used the first two, and is not in this spec.
2. **Areas are one per client, the job search and personal life**: HatchUp, Avee Health, Baly, RahaCloud, Bitbarg and Snapp, Job search, Personal. Each area maps to its task file in `Tasks/` and its company folder in `Companies/` (§2.1, §2.4).
3. **The place keys are renumbered** in the sidebar's order on both desktops: ⌘1 or Ctrl+1 Inbox, 2 Today, 3 Upcoming, 4 Tasks, 5 Job Search, 6 Review. Linux gives up Ctrl+Alt+T and Ctrl+Alt+Left and Right, which GNOME uses (§8.5).
4. **Today keeps four parts**: the meetings, the overdue and due tasks, the job search's next event, and the slipped and waiting tasks. It is shortened around them (§7).

The questions Parham left open stay as the apps behave today, but one: **Calendar left Android's bottom bar** on 2026-12-13 (Android 0.78.0), as Home's Today card shows the day's meetings, and opens from a button on Home's bar (§4.3); **`Scratchpad.md` stays a note**, and the Inbox place lists its items and opens the note at an item for triage (§3.4); **"Open in Obsidian" and the Terminal button stay** (`note.open-obsidian`, `view.terminal`).

The code was read at `daftar-linux` `c00844e`, `daftar-mac` `9b1d63f` and `daftar-android` `9bc5b97`; the names of types, files and functions below are those of that code.

## 1. What lands when

Each part is built in all three apps in its wave. A part names its wave in its heading; a rule inside a part that belongs to the other wave says so.

| Part | Wave 1 | Wave 2 |
| --- | --- | --- |
| The command table (§8) | `commands.json`, every app's menus, palette and sheets built from it, the keys of §8.5 | the wave 2 rows lose `later` (§8.3) |
| Menus (§9) | the macOS menu bar with its Note menu; the Linux primary menu, About, shortcuts sheet and note menu; the Android note screen | — |
| Creation (§10) | the four creation commands, the Linux New split button, the Android FAB menu | — |
| Empty states (§11) | the component and every state of §11.2 | the states of the places wave 2 adds (Inbox page, Updates) |
| One page header (§12) | every work page | the focus chip in the summary (§6.4) |
| Linux on libadwaita 1.7 (§15) | the floor raised | — |
| Upcoming (§5) | the page, its key and its link, on all three apps | the focus narrows it |
| The places (§3, §4) | the Android bottom bar (§4.3); a place opens by its key, the palette and `daftar://` | the sidebars with every place and its count, `[sidebar]`, the Inbox, Review and Updates pages, the Android drawer's places, Home's Inbox and Today cards, Android's Today screen and Tasks segments |
| Areas and the focus (§2.1–§2.5, §6) | — | all |
| The shorter Today (§2.7, §7) | — | all |
| Undo (§13) | — | all |
| Settings by group (§14) | — | all |
| `daftar-cli` and MCP (§16) | `tasks --upcoming` | areas, `--area`, the query filters, the MCP `area` argument and the `areas` tool |

Until a wave 2 page exists, its key or link falls back as its section says: ⌘1 (Inbox) opens `Scratchpad.md` at its end, as Open Scratchpad does; ⌘6 (Review) opens Review Cards when cards are due, else this week's review; ⌘4 (Tasks) opens the task view last shown in the window, Ready the first time.

The proposal's wave 2 items 7 to 10 (the Linux editor's find bar and narrow windows, the Android editor toolbar and bottom note toolbar, the Android board gestures, the Linux inspector tabs) are still built in wave 2, but each touches one app and shares no rule with the others, so each app's own plan carries them and this spec does not. Their keys are in the table already, marked `later` until built: `view.sidebar` F9 and `edit.replace-note` Ctrl+H on Linux. Their toasts use §13 and their empty lists §11.

## 2. Settings

### 2.1 Areas: `[areas.<id>]` (wave 2)

An area is a table `[areas.<id>]`. Every key is optional, but one of `tasks`, `folders` and `jobs` must give the area something, or the area is ignored.

```toml
[areas.hatchup]
name = "HatchUp"                       # shown everywhere; the id when absent
tasks = ["Tasks/HatchUp.md"]           # task notes, by vault path with `.md`
folders = ["Companies/Hatchup"]        # folders, no `/` at either end
icon = "rocket"                        # a Lucide name
color = "orange"                       # one of the palette names below
order = 1                              # the place in lists; then by name
```

| Key | Default | Value |
| --- | --- | --- |
| `name` | the id | Text, trimmed; an empty name is the id. |
| `tasks` | `[]` | Vault paths of notes, compared as written but case-insensitive (`Tasks/Snapp!.md`). |
| `folders` | `[]` | Vault paths of folders, `/` trimmed at both ends; `""` (the root) is ignored. |
| `jobs` | `false` | `true`: the job search's notes belong to this area (§2.2, step 3). Only the first area by order with `jobs = true` gets them. |
| `icon` | none | A Lucide icon name, as `.daftar/icons.json` takes them. |
| `color` | `grey` | `red`, `orange`, `yellow`, `green`, `aqua`, `blue`, `purple`, `pink` or `grey`, each the app's own accent of that name (Linux `t-<name>`, macOS `Palette.<name>`, Android `Accents.<name>`); any other word is `grey`. |
| `order` | `0` | An integer from -1000 to 1000 (any other value is `0`); areas are listed by `order`, then by `name` (case-insensitive), then by id. |

- **The id** is the key after `areas.`: `a–z`, `0–9`, `-` and `_`, starting with a letter or a digit. Any other id (`[areas."Avee Health"]`) is ignored, and `daftar-cli doctor` names it. The id is what the CLI, the MCP server, `[sidebar] hidden` and the state file use; a person types the name or the id, matched case-insensitively.
- **The badge** of an area is the logo of its first folder that has one (`logo.svg`, `logo.png`, `logo.webp`, `logo.jpg`, `logo.jpeg`, in that order, any case, as the job board finds it), else its `icon` in its `color`, else a dot in its `color`.
- **No area** is the name of everything no area claims. It is not a table and cannot be configured. It is always offered where areas are offered, so the focus never hides a task for good.
- A path in `tasks` or a folder in `folders` that does not exist is no error; `daftar-cli doctor` names it as `area hatchup: no note Tasks/HatchUp.md`.
- An unknown key is ignored, and a value of the wrong type is the default, as the other tables do. The areas are read when the vault opens and again when `.daftar.toml` changes. `ConfigFile::TEMPLATE` (Linux) and the Mac's template get one commented-out example area.
- **An area with no task** (its notes have no open task, or its `tasks` notes do not exist yet) is an area like the others: it keeps its sidebar row, its drawer row, its chip and its focus command, its count draws nothing, and every task list it narrows shows the empty state `Nothing in <area>` (§11.2). Only an area that none of `tasks`, `folders` and `jobs` gives anything is ignored; that is what `doctor` calls `area <id>: nothing in it`.
- **Areas are shared by every device.** `[areas.*]` is read from the vault's shared section only; an `areas` table under `[linux]`, `[macos]` or `[android]` ([vault-config.md](vault-config.md) §5) is ignored, so the three apps always have the same areas.
- No app needs a form to edit areas in this spec. Settings lists them read-only with **Open .daftar.toml** (§14.1); editing them by hand is the way.

### 2.2 Which area a note belongs to

A note's area is found in this order, and the first step that gives an area wins:

1. **A task note.** The note's path is in an area's `tasks`. When two areas list it, the first by order wins, and `doctor` names both.
2. **A folder.** The note is under one of an area's `folders` (the path starts with `<folder>/`, so `Companies/HatchupX/a.md` is not under `Companies/Hatchup`). Over all areas, the longest folder wins; on a tie, the first area by order.
3. **The job search.** For the area with `jobs = true`: the note is an application (it has a non-empty `job_stage`, as the job board reads it, open or closed), or it is under the folder of an application that is its folder's folder note (`Companies/Langfuse/Langfuse.md` has `job_stage`, so `Companies/Langfuse/Interview Preparation.md` is in the area too). An application that is not its folder's folder note (`Companies/Acme.md`) brings only itself, so a note never pulls a whole `Companies/` in.
4. **No area.**

The rule reads only paths and the `job_stage` property the index already has, so it costs no file read. It is one function in each app's core: `Areas.area(of:)` (Swift), `Areas::area_of` (Rust, `daftar-core`), `Areas.areaOf` (Kotlin, `core/markdown`), with the vault's index (for step 3) as an argument.

### 2.3 What else belongs to an area

- **A task** is in the area of the note that holds it. Its `[epic:: …]` field, its heading and its links do not change that.
- **An epic** ([work-items.md](work-items.md) §5) is in the area of its epic note.
- **A search result**, a file in the tree, a recent or updated note: the area of its path. A file that is not a note (a picture, a `.base`) takes steps 2 and 4 only.
- **A meeting** has the area its title, organiser or calendar gives it ([day-planning.md](day-planning.md) §1), else No area (§6.3).

### 2.4 The vault's areas

What `~/org/.daftar.toml` gets for Parham's decision 2. The task files and the folders do not share spelling (`HatchUp.md` and `Hatchup`, `RahaCloud.md` and `Raha Cloud`, `Snapp!.md` and `Snapp`), which is why an area names both and never derives one from the other.

```toml
[areas.hatchup]
name = "HatchUp"
tasks = ["Tasks/HatchUp.md"]
folders = ["Companies/Hatchup"]
order = 1

[areas.avee]
name = "Avee Health"
tasks = ["Tasks/Avee Health.md"]
folders = ["Companies/Avee Health"]
order = 2

[areas.baly]
name = "Baly"
tasks = ["Tasks/Baly.md"]
folders = ["Companies/Baly"]
order = 3

[areas.rahacloud]
name = "RahaCloud"
tasks = ["Tasks/RahaCloud.md"]
folders = ["Companies/Raha Cloud"]
order = 4

[areas.bitbarg]
name = "Bitbarg"
tasks = ["Tasks/Bitbarg.md"]
folders = ["Companies/Bitbarg"]
order = 5

[areas.snapp]
name = "Snapp"
tasks = ["Tasks/Snapp!.md"]
folders = ["Companies/Snapp"]
order = 6

[areas.jobs]
name = "Job search"
tasks = ["Tasks/Interviews.md"]
jobs = true
icon = "briefcase"
color = "green"
order = 7

[areas.personal]
name = "Personal"
tasks = ["Tasks/Personal.md", "Tasks/Loans.md", "Tasks/Shopping.md"]
icon = "house"
color = "pink"
order = 8
```

The six clients take their badge from the logo each company folder has. On 2026-12-01 the vault has 108 notes with `job_stage`, all under `Companies/` and none in a client's folder, so step 3 takes no client's note. 107 are their folder's folder note; `Companies/Q-Tech/STACKIT.md` is not, so it brings only itself and the rest of `Companies/Q-Tech/` stays in No area. `Tasks/AUT CIC.md`, `Tasks/Teaching.md`, `Tasks/Tasks.md` and `Tasks/Elaheh Interviews.md` stay in No area.

### 2.5 With no areas

When `.daftar.toml` has no valid area, there is no focus anywhere: no switcher in the toolbar, no Areas section in the sidebar or the drawer, no chips on Android, no focus command in the palette or the menus, and a focus remembered from before is dropped. `daftar-cli tasks --area` fails with `the vault has no [areas]` (exit 2), and the MCP tools refuse an `area` argument with the same text. Every page is as it would be with the focus cleared.

### 2.6 The sidebar: `[sidebar]` (wave 2)

A row of the sidebar (or the Android drawer) can be hidden, never moved. The sections and their order are fixed, so the sidebar keeps one shape whatever the vault holds: a row is never added or taken away because of data (Review Cards no longer appears only while cards are due).

```toml
[sidebar]
hidden = ["upcoming", "review"]   # place ids (§3.1), and areas as "area:<id>" ("area:bitbarg")
tags_folded = true                # Tags starts folded
```

- Both keys are optional; `hidden` defaults to `[]`, `tags_folded` to `true`. An id the list does not know is ignored. A section whose rows are all hidden is not drawn.
- A hidden area keeps its focus command in the palette and its place in the focus switcher.
- **macOS and Linux:** a row's context menu has **Hide from Sidebar**; the section header's context menu has **Show Hidden Places** (the hidden rows of that section come back). Settings › This Vault › Home › Sidebar lists every place with a switch (§14.1). Each writes `hidden` as [vault-config.md](vault-config.md) says.
- **Android:** the same list hides rows of the drawer (§4.3). The bottom bar has fixed tabs and hides nothing.
- `ConfigFile::TEMPLATE` (Linux) and the Mac's template get the table with its defaults, commented out.
- `[sidebar]` and `[today]` follow [vault-config.md](vault-config.md) §5 as any other key: read from the platform's table when it has the key, else from the shared section, and a change is written where that section says (the shared section unless the platform's table has the key already).

### 2.7 Today's layout: `[today]` (wave 2)

| Key | Default | Value |
| --- | --- | --- |
| `today.layout` | `"short"` | `"short"` (§7) or `"full"`; any other value is `"short"`. |

`"full"` keeps the page as `TodayLayout.sections` lays it out in macOS 0.32.2: timeline, Overdue, Due today and In progress (or the calm card), Meetings, Slipped, Waiting, Next 7 days, the job search, the weekly review and the holidays, each its own card. Linux and Android draw the same full order, so the opt-in means the same page on the three apps; Linux keeps its Review card at the end in the full layout only. Settings shows it as the switch `Today: Show every section` (§14.1), written back to `[today]`.

## 3. The places

### 3.1 The map

A **place** is a page the window shows instead of a note. Every app shows the same places in the same order, in four groups. The id is the place's name in links, settings and tests.

| Group | Id | Title | What it shows | Count on its row |
| --- | --- | --- | --- | --- |
| Now | `inbox` | Inbox | The items of the inbox note (§3.4) | Its items |
| Now | `today` | Today | The day (§7) | Overdue + due |
| Now | `upcoming` | Upcoming | The next 7 days (§5) | None |
| Work | `tasks` | Tasks | The task views Ready, Waiting, Board and Epics, one at a time | Ready |
| Work | `job-search` | Job Search | The job search's board ([job-board.md](job-board.md)) | Going applications |
| Work | `review` | Review | This week's review and the Review Cards that are due (§3.5) | Cards due, and a dot |
| Areas | `area:<id>` | The area's name | Choosing the row sets the focus to that area (§6.1) and shows Tasks; a last row `No area` (`area:none`) | The area's open tasks |
| Notes | `bookmarks` | Bookmarks | The bookmarked notes and folders, as now | None |
| Notes | `updates` | Updates | One row that opens the list of the notes changed since they were last read (§3.6) | Notes changed |
| Notes | `files` | Files | The vault's tree, as now | None |
| Notes | `tags` | Tags | The tag list, folded at first | None |

- **The Tasks views** are `ready`, `waiting`, `board` and `epics`, in that order. Until the single Tasks page of wave 3, each view is the page it is today (`WorkListView`, `BoardView`, `EpicsBoardView` on macOS; `work_lists.rs`, `board.rs`, `epics.rs` on Linux; the Tasks tab's screens on Android). The Tasks row and ⌘4 open the view last shown in that window, Ready the first time, and the window remembers it for the session.
- **Home** (the picture and the quotes, ⇧⌘D) is not a place in the list: it stays the window's start page and its own button in the header. On Android it is the Home tab (§4.3).
- **Linux** has no Job Search and no Review page yet (the table's `later`, §8.3). Until it has them, these two are not rows, which is the only case where a row is missing, and their keys are reserved.

### 3.2 The counts (wave 2)

A count is a whole number drawn at the row's end; 0 draws nothing. Every count is read off the main thread from the vault's index, and again whenever the index changes, as the sidebar's counts are now (`SidebarFacts.counts` on macOS). The day is today in Europe/Madrid, as everywhere.

- **Inbox:** the items of the inbox note, by `daftar-core`'s `Inbox::items` (`inbox.rs`): a list item with the lines indented under it, a paragraph, or a fenced block, under any heading; headings, rules, blank lines and the front matter are not items. The inbox note is `Inbox::path(scratchpad.note)`: the note the setting names, else `Scratchpad.md`. No inbox note is 0. macOS and Android port `Inbox::items` with its tests.
- **Today:** `overdue + today` of `DueTasks` (`due_tasks.rs`): the open tasks with 📅 before today, plus those with 📅 today or, with no 📅, ⏳ today. A task in both lists is counted once. This is the Dock badge's number on macOS (`groups.today.count + groups.overdue.count`), so the badge and the row always agree. In-progress tasks are on the page (§7.2) but not in the count, as the proposal's map says.
- **Tasks:** the Ready list of [work-items.md](work-items.md) §6, counted by task (sub-tasks too). The Waiting view's count is on its child row (§4.1).
- **Job Search:** the applications whose stage is **going** ([job-board.md](job-board.md) §1), so neither a waiting stage (`jobs.waiting`, `applied` by default) nor a closed one (`jobs.closed`), as [more-vault-settings.md](more-vault-settings.md) §4 sets them. Waiting ones are left out because they need nothing from Parham.
- **Review:** the Review Cards due now ([drill-review.md](drill-review.md) §2). This week's review adds no number; when it is not in the vault yet, the row has a dot (a small accent circle, its accessible value "weekly review not written").
- **An area:** its open tasks: every task that is open (not of a closed type) and not `NON_TASK`, in a note whose area is this one by §2.2, so a note two areas name counts for one. `No area` counts the open tasks of the notes no area claims. `daftar-cli areas` gives the same number as `open` (§16.1).
- **Updates:** the notes changed on disk since they were last read (macOS `facts.updated`, Linux's updated list), all of them, not the first 12.

**The focus narrows the work counts.** While an area is focused (§6), Today, Upcoming and Tasks count only the tasks of that area; Inbox, Job Search, Review, the area rows and Updates do not change. The row of the focused area is marked as selected; a second click on it clears the focus. With no valid area there is no Areas section (§2.5).

### 3.3 Hiding a row

The `[sidebar]` table of §2.6.

### 3.4 Inbox (wave 2)

`Scratchpad.md` stays a note (the open question stays as today). The Inbox place lists its items, by `Inbox::items`, newest heading first and in the note's order under each heading. A row shows the item's text on one line (`InboxItem`'s joined text) and its heading as a muted label. Activating a row (click, Return, tap) opens the inbox note at the item's first line in the editor, where the person moves, rewrites or deletes it by hand: that is the triage. The header has **Open Scratchpad** at its right. The keys that move an item to a note, make it a task or delete it in place are wave 3 (the proposal's wave 3, item 2), and nothing on this page writes the vault.

Until the page exists (wave 1), ⌘1 and Ctrl+1 open the inbox note at its end, as Open Scratchpad does.

### 3.5 Review (wave 2)

One page with two parts: a card for this week's review (it opens the note, or the preview when the note is not in the vault yet, as Go › Weekly Review does) and the Review Cards that are due, with **Start**. "This week's review" is the review of the last full week, `Reviews/<from> to <to>.md` with `<to>` the last Friday before today ([weekly-review.md](weekly-review.md)). Until the page exists, the Review row and ⌘6 open the Review Cards page when cards are due, else this week's review. `Open Weekly Review` and `Show Review Cards` stay commands of their own (§8.6).

### 3.6 Updates (wave 2)

One row, **Updates · N**, in the Notes section; the 12-row block of `SidebarView.swift` and its Linux counterpart go. Its page lists every changed note with its time, the newest first, **Mark as Read** on each row and **Mark All as Read** in the header (§12.2).

### 3.7 Links

`daftar://open?path=<id>` opens a place on every app, with the ids of §3.1 and the Tasks views: `inbox`, `today`, `upcoming`, `tasks`, `ready`, `waiting`, `board`, `epics`, `job-search`, `review`, `weekly-review`, `review-cards`, `updates`. The old names keep working: `jobs` is `job-search`, `drill` is `review-cards`. An id the app has not built yet opens Today with a notice naming the app, "Job Search is not in Daftar for Linux yet". An id no app knows opens nothing and says `No place is called “nope”.`

### 3.8 Accessibility

- A row is one element, named in words with its count: "Today, 5 tasks: 2 overdue, 3 due"; "Inbox, 4 items"; "HatchUp, 7 open tasks, focused".
- The section headers are headings (`.isHeader`, `gtk::AccessibleRole::Heading`, `semantics { heading() }`).
- Hiding a row is announced ("Upcoming hidden from the sidebar"), and so is a change of focus ("Focus: HatchUp").

## 4. How each app shows the places

### 4.1 macOS (wave 2)

- The sidebar is one `List(selection:)` with four `Section`s, **Now**, **Work**, **Areas** and **Notes**, always in that order, and a footer row **Settings** that opens the Settings window. Now and Work cannot be folded; Areas and the Notes sub-sections can (`Section(isExpanded:)`), and the folding is kept per vault as it is now.
- A place is a real selection: `SidebarItem` gets `case place(Place)` and `case area(String)` next to `file`, `bookmark` and `tag`, and choosing one sets `WindowModel.page`. So history (Back and Forward), VoiceOver's "selected" and the window's title follow it. `Page` gains `inbox`, `upcoming`, `review` and `updates` (`upcoming` already in wave 1); `Page(named:)` reads every id of §3.7, the old names included.
- Each row is a `Label` with the place's SF Symbol from the icon table (§11.3) and `.badge(count)`; an area row shows the area's badge (§2.1).
- **Tasks has its views as child rows** under it, indented (`Ready`, `Waiting`, `Board`, `Epics`), each with its key in the context menu; the child of the view on screen is selected. The Ready count is on the Tasks row, the Waiting count on its child.
- **Tags** is folded at first (`tags_folded`).

### 4.2 Linux (wave 2)

- The sidebar becomes four sections under the vault's name: a `gtk::ListBox` with the `navigation-sidebar` style class for each of Now, Work and Areas, each with its header label as Bookmarks has now (`caption-heading`, `dim-label`), then Bookmarks, an **Updates · N** row, the tree, and Tags folded. One row is selected across all the lists; selecting a place unselects any row of the others.
- Rows show the symbolic icon of §11.3, the title, and the count as a label with the `dim-label` and `numeric` classes at the end; an area row its badge.
- Tasks has its four views as child rows, as on macOS.
- A place opens in the current tab, as Today and the board do now, and goes into the tab's history.
- Settings stays in the primary menu (§9.2) and gets no sidebar row: GNOME apps keep it there.
- When libadwaita 1.9 is the floor (wave 3), the lists become one `AdwSidebar` with sections; the rules here do not change.

### 4.3 Android

- **The bottom bar** (wave 1; the rail at 600dp and wider) has four tabs, in this order: **Home** (`house`), **Tasks** (`list-todo`), **Notes** (`folder-tree`, the Browse screen renamed) and **Search** (`search`). Calendar had a fifth tab until Android 0.78.0; it is now `CalendarRoute`, pushed above Home from a `calendar-days` button at the end of Home's top bar, before Settings' gear. Settings leaves the bar for that gear, and in wave 2 also a footer row of the drawer. Home has the drawer button at the start of its top bar. The Home tab shows the Today count (§3.2) as a badge; no other tab has one. `StartScreen` keeps its four values (`HOME` is the default).
- **Home**, from the top: the clock, then the cards, then the lists Home has today. Wave 1 adds the **Upcoming** card (its summary, `9 tasks in 7 days`; a tap opens Upcoming). Wave 2 adds above it the **Inbox** card (its count and its first three items; a tap opens the Inbox screen) and the **Today** card (§7.8). The creation FAB menu is at the bottom end (§10.3).
- **Today** (wave 2) becomes a screen of its own, `TodayRoute`, opened from the Today card, `daftar://open?path=today` and the drawer. Until then (wave 1) it stays the Tasks tab's Today tab.
- **Tasks** (wave 2) shows its views as one segmented control, `Ready · Waiting · Board · Epics` (`SingleChoiceSegmentedButtonRow`, under the top bar as §12.1 places it); Board and Epics leave the top bar's icon buttons, and the `TaskView.TODAY` tab goes, as Today is its own screen. The view is remembered across launches (`KEY_VIEW`). The focus's FilterChips stand under the segments (§6.1).
- **The drawer** (wave 2; the existing `FileDrawer`, opened from the note screen as now and from the drawer button of Home, Tasks and Notes) gains the places above its notes part: Now (Inbox, Today, Upcoming), Work (Tasks, Epics, Job Search and Review when built), Areas (tapping one sets the focus, as the chips do), then its present parts (Open, Bookmarks, Recent, the folder) and a footer row **Settings**. `[sidebar] hidden` hides its rows.
- Inbox, Upcoming and Today are screens of their own (`InboxRoute`, `UpcomingRoute`, `TodayRoute`), pushed above the tab that opened them, as Board and Epics are.

## 5. Upcoming (wave 1)

A new page: what comes in the next seven days. The slipped tasks are not here: they are on Today (decision 4, §7.3), so a task is never on both pages.

- **The days:** the open tasks whose day is from tomorrow to the seventh day after today, both included, the day being 📅, else ⏳ (`task.day()`, as `DueTasks` reads it, `AHEAD_DAYS = 7`). One group for each day that has a task, in date order, titled `Tomorrow` for the first and the weekday and date in the app's style after it (`Thursday, 3 December`). A day's group names that day's holidays ([calendar-events.md](calendar-events.md)) in its title line, where the app has them. Inside a day: tasks with 📅 that day before those with only ⏳, then priority, then the note's path, then the line.
- **Job search events** booked in the same seven days (`job_next`, [job-board.md](job-board.md) §1) are rows of their day, with the company's logo and the next step, where the app reads the job search (macOS and Linux; Android from wave 2, §7.8).
- **Holidays ahead:** the holidays and feasts of `calendar.place` in the next 45 days, under their own heading after the days. In wave 2 they leave Today for here (§7.6), and Today's links row opens this heading. Android shows them once it has `calendar-events.md`.
- A repeating task shows only the occurrence written in the note; nothing is computed ahead.
- **A row** is the task row of every list (tick, postpone with `p`, open with Return, the marks of [work-items.md](work-items.md) §4.1), and keeps the moved-line guard.
- **Header:** the one header (§12), title `Upcoming`, summary `9 tasks in 7 days`.
- **Empty**, no task in the next seven days: the empty state of §11.2.
- **Focus** (wave 2) narrows its tasks to the focused area; the holidays and the job search's events stay (§6.2).
- **Opening it:** ⌘3 / Ctrl+3, the Go menu, the palette, `daftar://open?path=upcoming`, Android's Upcoming card on Home; in wave 2 the sidebar row and the drawer.

Today's "Next 7 days" card (macOS `upcoming`, Linux "Next 7 days", Android's Tomorrow and This week groups) stays on Today in wave 1, beside the new page, and leaves it with the shorter Today in wave 2 (§7.6).

## 6. The focus (wave 2)

The focus is one area, or No area, or nothing. While it is set, the places that list tasks or notes show only those of that area.

### 6.1 Setting it

- **macOS:** a toolbar menu button, after the navigation group: the badge and the name of the focus, or `All Areas`. Its menu lists `All Areas`, a divider, every area by order with its badge and its count, a divider, and `No Area`. A click on an area row of the sidebar sets the focus too.
- **Linux:** a `gtk::MenuButton` in the header bar's start, after the sidebar toggle, with the same label and the same menu; the Areas rows of the sidebar set it too.
- **Android:** a row of `FilterChip`s under the Tasks segments (§4.3), one per area by order and `No area` last, scrolling sideways; the selected chip carries a check, and a tap on it clears it. The row replaces the `SourceFilter` dropdown of `TasksScreen.kt`; the file filter remains, inside the focus, as a dropdown that lists only the focused area's notes. Today, Upcoming, Search and the Home cards show the focus as one chip, not the row. The drawer's Areas rows set it too.
- **Commands** (§8.6): `Focus on Area…` (`go.focus`, ⇧⌘A / Ctrl+Shift+A) opens the switcher's menu; `Clear Focus` (`go.clear-focus`) clears it. The palette (macOS and Linux) also has one command per area, `Focus on <name>`, and `Focus on No Area`, built from the areas, so a new area is in the palette without a release; they carry no key. The macOS Go menu has a **Focus** submenu with the same items (§9.1).

### 6.2 What it narrows

| Place | With a focus |
| --- | --- |
| Today | Do today, Slipped and waiting, and the timeline's tasks are the area's only. The job search's next event is shown only with no focus or with the area that has `jobs = true`. Meetings, holidays, and the meetings and free time of the summary stay whole (§6.3). |
| Upcoming | The area's tasks; the holidays and the job search's events stay. |
| Tasks: Ready, Waiting, Board | The area's tasks; the Board's note menu lists only the area's notes. |
| Epics | The epics whose note is in the area. |
| Search (full text, by meaning) | The area's notes; under the results one line `N more in other areas`, which shows them. |
| The file tree | Only the area's notes, the folders on the way to them, and the area's folders whole; a `Show All Files` toggle at the tree's head lifts it for the window until the focus changes. |
| Sidebar counts | Today, Upcoming and Tasks count the focused area (§3.2); each Areas row always counts its own area. |

Not narrowed: the quick switcher and links (a note asked for by name always opens), bookmarks, tags, the graph, backlinks, the Inbox, the Job Board, Review Cards, the weekly review, Updates, notifications, the morning digest, the menu-bar, Dock and widget counts, and everything a CLI or MCP call does without `--area` or `area`. A note opened from outside the area opens; the focus does not change.

### 6.3 Meetings

A meeting's area comes from its title, organiser or calendar ([day-planning.md](day-planning.md) §1.2). The timeline shows the day's meetings whatever the focus, because a meeting with another client still takes the day's time, and free time counted without it would lie; it dims the other areas' meetings, and the meetings list keeps the area's and No area's ([day-planning.md](day-planning.md) §1.3).

### 6.4 Showing that it is on

- The switcher shows the area's badge and name in its colour; with no focus it reads `All Areas` in the plain label colour.
- Every narrowed page's header (§12) ends its summary line with a chip: the badge, the name and a clear button (×). VoiceOver, Orca and TalkBack read `Focus: HatchUp, button, clears the focus`.
- The window's subtitle is the area's name (macOS `navigationSubtitle`, Linux the `adw::WindowTitle` subtitle); on Android the narrowed screen's top bar shows it in its subtitle after the summary.
- An empty narrowed list is the empty state `Nothing in <area>`, line `The focus shows <area> only.`, action **Clear Focus** (§11.2).

### 6.5 Clearing it

The chip's ×, `All Areas` in the switcher, `Clear Focus`, a second click on the focused area's sidebar row, or a tap on the selected chip. Escape does not clear it. A focus on an area that a change of `.daftar.toml` removed is cleared at that change, with no notice.

### 6.6 Remembering it

- **macOS and Linux:** each window has its own focus. A new window takes the focus of the window it was opened from. The focus of each window is kept with the window's other state, per vault, in the state folder and never in the vault or in `config.toml`: on macOS in `focus-<hash>.json` beside `today-<hash>.json` (the `TodayFoldBook` pattern: written a second after a change and when the app quits), on Linux in `$XDG_STATE_HOME/daftar/` beside the reading places (`places.rs`). A restart restores each restored window's focus; a window that is not restored is forgotten.
- **Android:** one focus for the app, per vault id, kept in the app's `SettingsStore` (the device's DataStore), so it survives a restart and the process being killed. The Tasks screen reads it, as it reads `KEY_VIEW` today.
- A focus names the area by id. An id the vault no longer has is dropped when read.

## 7. Today (wave 2)

### 7.1 The parts, in order

Today keeps the four parts Parham reads every day (decision 4) and gives the rest to Upcoming, Tasks and the other places:

1. **The header:** the one header of §12, title `Today`, its summary line (§7.4), and under it the chips of §7.4.
2. **Now: meetings and the timeline.** The timeline card ([today-timeline.md](today-timeline.md) §5) with the day's meetings on its axis. The meetings list is folded into the same card, under the axis: the meetings that can still be joined, each with Join and its Prep button (the meeting matched to an application, as now), and the line `Tomorrow starts at 09:30: Standup`. When the day has no timeline and the vault has a `Calendar/` folder, the card is the meetings list alone, as now; with no week note for today it is the empty state `Calendar not synced today` (§11.2). With no `Calendar/` folder and no timed task, the part is absent.
3. **Do today:** one list (§7.2). Quick add stands right above it, as `TodayQuickAdd` stands above the first list on macOS now. When the list is empty, it is the empty state `Nothing due today` in its compact style (§11.1), with **Show Upcoming**.
4. **Next in the job search:** the next booked event from now on, with its Preparation link and `N more booked · Job Search`, as [job-board.md](job-board.md) §2 says. When the vault has applications and none is booked, one muted line `Nothing booked` and a **Job Search** link, so the part keeps its place; with no application in the vault, the part is absent.
5. **Slipped and waiting:** one card with two groups (§7.3). It is absent when both are empty.
6. **Tonight's read:** the card of [tonights-read.md](tonights-read.md) §4.1, on an app that shows it here. It is absent with no note for tonight and under a focus.
7. **The links:** one row of chips at the bottom (§7.5): the weekly review, and the holidays ahead.

Each task is shown once on the page: a task in Do today is never in Slipped and waiting.

### 7.2 Do today

The open tasks (by their status's type) that are any of:

- **Overdue:** a `📅` due day before today.
- **Due today:** a day (the due day, else the scheduled day, as `DueTasks.today` reads it) that is today.
- **In progress:** an `IN_PROGRESS` status, dated or not. An `ON_HOLD` status is not in progress ([work-items.md](work-items.md) §2.1).

The checklist rule stays: when `tasks.folders` is set, a task with no day in a note outside those folders is left out, as `TaskLists.isChecklist` does now. Only macOS reads `tasks.folders` today and the vault does not set it; Linux and Android, which do not read it, leave nothing out, and the checklist states of the Board (§11.2) do not occur there. Porting the key is not part of this spec.

Order: the overdue first, then due today, then in progress; inside each, the board's order (`TaskBoard.sortedOpen`: by day, then priority, then where the task is). A task that is in two of them takes the first.

Each row is the ordinary task row ([work-items.md](work-items.md) §4.1) with one mark in front of its text: an overdue row a red `3d late` (`RelativeDay`'s words, `1d late` to `Nd late`), an in-progress row the purple half circle, a due row nothing. The list keeps the folding of `TodayFolds` (headings by project above 6 rows, folded above 20), under the card id `doToday`. The keys of the page (`TodayKeys`) go through Do today and then Slipped and waiting.

On Android the day is at the end of the row's title line instead of a mark in front of its text, in words up to seven days ahead and thirty behind (`3 days late`, `Today`, `In 2 days`) and a short date beyond. Only a `📅` that passed is late and red; a `⏳` that passed says `4 days ago` in the muted colour. A task written in Persian says its day in Persian, and a far one as a Jalali day; a Jalali rule always shows its Jalali day ([jalali-dates-on-tasks.md](jalali-dates-on-tasks.md)). When the day would take more than 30% of the line, as at a large text size, it goes under the title. The exact day stays in the row's words for a screen reader and in the sheet or menu a held task opens.

### 7.3 Slipped and waiting

- **Slipped:** open, not in progress, not on hold, with no `waiting` field and no reason, whose `⏳` scheduled day (with no `📅` due day) is before today. The same as Slipped now (`DueTasks.slipped` less the on-hold and waiting ones).
- **Waiting:** open and not in Do today, and either on hold or with a `waiting` field (the Waiting view's set, [work-items.md](work-items.md) §6), or with a `[reason:: …]`, in each case with no day after today. A task waiting on a day ahead is not here; it is in Upcoming. This merges the Waiting view's set with the rule of Waiting on Today now, so an on-hold task with a passed `⏳` moves from Slipped to Waiting.
- Slipped is listed first, in the board's order. Waiting is grouped by its `waiting` value as the Waiting view groups it, `Someone` for none, the oldest `⏳` first.
- Each group shows its first 5 rows and `Show all N`, which opens the rest in place. The two group heads fold, and the fold is kept by `TodayFolds` under the card id `slippedWaiting`.
- A slipped row offers, in its menu and with the key `T`, **Move to Today** (sets `⏳` to today), as Today's keys do now.

### 7.4 The summary and the chips

- **The summary** (§12.3): `<date>` · `<n> meetings` · `<n> overdue` · `<n> due` · `free <length>`, each part but the date left out at 0. The date is the weekday, day and month (`Tuesday 1 December`), with the Jalali date after it in parentheses when `appearance.persian_calendar` is on; the free time is the day's free time left from now, written as `Timeline.duration` writes it (`free 3h 30m`).
- **The chips**, one row under the summary, each left out at 0, in this order: `N in progress`, `N slipped`, `N waiting`, `N cards due`, `Tonight's read · N min` ([tonights-read.md](tonights-read.md) §4.1), then today's own holidays and feasts. A chip that names a part of the page scrolls to it; `cards due` opens Review Cards. On Linux the row is an `adw::WrapBox` (§15), in place of the `gtk::FlowBox` of today.
- What leaves the header: macOS's `done this week` goes to the Review page's header; Linux's `N this week`, `N ready` and `N waiting` buttons (`win.ready`, `win.waiting`) go to the sidebar's counts (§3.2).

### 7.5 The links

- **Weekly review:** the newest review in `Reviews/` (`WeeklyReview.newest`, the latest `to` day of a `<from> to <to>.md` name), as `Weekly review · 21 to 27 Nov`; a click opens it. Absent when there is none.
- **Holidays:** the next holiday or feast of `calendar.place` after today and within 45 days, as `Next holiday: Constitution Day, Sun 6 Dec`, with `+N` for the others in the window; a click opens Upcoming at its holidays. Absent when there are none, and on Android until it has `calendar-events.md`.

### 7.6 What moves out

| On Today until wave 2 | Goes to |
| --- | --- |
| Next 7 days (`upcoming`; Linux "Next 7 days"; Android's Tomorrow and This week groups) | Upcoming (§5) |
| Holidays and feasts, the next 45 days | Upcoming, under its own heading; Today keeps the chip of §7.5 |
| Android's Later group | Tasks: Board's Day view, and Ready when it is ready |
| Android's No date group | Tasks: Ready (a task with no day is ready) |
| The separate Overdue, Due today and In progress cards | Do today |
| The separate Slipped and Waiting cards | Slipped and waiting |
| The separate Meetings card | Inside the timeline card (§7.1, part 2) |
| Weekly review card (macOS) | The links row |
| Linux Review card: today's scratchpad | The Inbox place (§3.4) |
| Linux Review card: changed since you read them | The Updates row (§3.6) |
| `done this week` chip | The Review page's header |

### 7.7 What changes in each app

**macOS.**

- `TodayLayout.Section` gets `doToday` and `slippedWaiting`; `sections(_:layout:)` takes the layout and returns `[.timeline, .doToday or .calm, .jobs, .slippedWaiting, .links]` for `short` (`.timeline` when there is one, `.meetings` in its place otherwise) and today's order for `full`. `taskSections` becomes `[.doToday, .slippedWaiting]` for `short`.
- `TaskLists.Groups.waiting` takes the `ON_HOLD` and `waiting` tasks of §7.3. `Counts` gets `waiting` from the new set.
- `TodayView.part` draws `DoTodayCard` (one `TaskListCard` over the three groups, with the marks) and `SlippedWaitingCard`; `TimelineCard` takes the joinable meetings and the tomorrow line; `NextJobEventCard` gets the `Nothing booked` line; `ReviewCard` and `HolidaysCard` become chips of `TodayLinks`.
- `TodayCards` gets `doToday` and `slippedWaiting` for their titles and folds.

**Linux** (`crates/daftar/src/today.rs`).

- `TaskGroups` becomes a port of `TaskLists.groups`: `overdue` (a due day passed), `slipped`, `today`, `in_progress` (not `ON_HOLD`), `waiting`, `upcoming`. Now every task with a past day is overdue, so slipped tasks are shown as overdue; that ends.
- `show` draws the header and chips of §7.4, the timeline card with the meetings folded in (the separate `Meetings` card goes in the short layout), Do today with `SHOWN` replaced by the `TodayFolds` rule, a new job search card from `JobSearch::upcoming(now, None)` (Linux has none on Today now), the Slipped and waiting card, and the links row. The `holidays` card moves to Upcoming; `review` is drawn only in the full layout.
- Quick add above Do today: until wave 3's one-line quick add, a **New Task** button in Do today's header that opens the New Task dialog.

**Android** (`feature/tasks/TasksScreen.kt`, `TodayCard.kt`, `TodayTimeline.kt`, `feature/home/HomeScreen.kt`).

- `TodayRoute` (§4.3) draws, under `TodayCard` and `TodayTimeline`, the groups Do today, Next in the job search, and Slipped and waiting, in place of the `TaskBucket` groups `OVERDUE`, `TODAY`, `TOMORROW`, `THIS_WEEK`, `LATER` and `UNDATED`. `TaskBuckets.of` reads one date (`actionableOn`), so the groups are built by a port of `TaskLists.groups` from the row's due, scheduled and status, not by the bucket.
- `TodayCounts` gets `slipped` and `waiting`; its `coming` leaves Today for the Upcoming card.
- The job search is read on the phone for the first time: a port of `job_search.rs`'s reading of `job_stage`, `job_next`, `job_next_step` and the preparation note, enough for the next event and Upcoming's rows. The Job Board itself stays on the desktop (wave 3).

### 7.8 Android: the Today card on Home

`HomePage` gets a compact Today card under the Inbox card: the counts line (`2 overdue · 3 due · 1 in progress`, the overdue in red), the meeting on now or next with its time and Join, the first three Do today rows with their boxes (a tick is the ordinary toggle, with Undo, §13), and the next job event in one line. A tap on the card opens `TodayRoute`. With nothing due and no meeting, the card is one line, `Nothing due today`, and the next task. It follows the focus and shows its chip. Since Android 0.78.0 the calendar's agenda opens from the button on Home's bar, not a tab.

## 8. The command table (wave 1)

### 8.1 The file

[`commands.json`](commands.json), beside this spec in `daftar-linux/docs/specs/`, is the one list of the apps' commands. JSON, because every app reads it with what it has: `serde_json` on Linux, `Codable` on macOS, `kotlinx-serialization-json` on Android. Its shape:

```json
{
  "version": 1,
  "groups": ["Go", "File", "Note", "Edit", "Format", "Structure", "View", "Window", "Help", "App"],
  "android_places": ["bar", "home", "drawer", "tasks", "notes", "note", "note.write", "note.note", "note.share", "note.home-screen", "outline", "editor", "settings", "system"],
  "reserved": { "mac": [{"key": "⌥⌘T", "why": "Show or Hide Toolbar"}], "linux": [{"key": "<Ctrl><Alt>t", "why": "GNOME and Ubuntu open a terminal"}] },
  "commands": [
    {"id": "file.sync", "title": "Sync Now", "group": "File", "mac": ["⌥⌘S"], "linux": ["<Ctrl><Alt>s"], "android": ["notes"], "aliases": ["git", "push", "commit", "pull"]}
  ]
}
```

A command's fields:

| Field | Rule |
| --- | --- |
| `id` | `<group in lower case>.<name>`, `[a-z]+\.[a-z0-9-]+`, unique. It never changes: palettes keep their recent commands by it. |
| `title` | Unique, verb first, Title Case, `…` when the command asks something before it acts. It never changes with state. The Format group names a style (`Bold`, `Heading 2`), as Format menus do. |
| `titles` | Only where a platform names its own app: `{"mac": "Show in Finder"}` for `note.reveal`. Nothing else may differ. |
| `titles_by_period` | Only for `go.periodic-note`: the title for the vault's period when it is not a day (`Open This Week's Note`). It follows a vault setting, never the app's state. |
| `toggle` | `true` when the command turns something on and off. A menu shows it with a check mark while on; the palette shows "On" or "Off" at the row's end; the title stays. |
| `group` | One of `groups`: the menu it lives in on macOS, the section of the shortcuts sheets, the palette's group. |
| `mac`, `linux` | The keys, the first one shown. `[]` is a command with no key; `null` is a command the platform does not have. macOS keys are written as its menus write them (`⌥⇧⌘N`); Linux keys as GTK accelerators (`<Ctrl><Alt><Shift>n`). |
| `android` | Where the phone has it, from `android_places`; `null` when it does not. The phone has no keys. |
| `later` | The platforms that will have it but do not yet. Their keys are reserved already; the wiring test skips them. |
| `builtin` | The platforms where the system or a widget gives the command (AppKit's Show Sidebar and Paste and Match Style, AdwTabView's tab keys, GTK's F10): listed so the sheets show them and the key tests see them, wired by nobody. |
| `aliases` | Words the palette also matches, in place of a second title: `pull` finds Sync Now, `bigger text` finds Zoom In. |
| `note` | A remark for the people who read the file; no app reads it. |

`reserved` lists, per platform, the keys no command may take, each with why: the system's and the desktop's keys (⌥⌘T, Ctrl+Alt+T, Ctrl+Alt+Left and Right), the text field's keys, and the keys a widget owns.

Commands made from the vault are not rows: one per vault ("Switch to Vault: Work"), one per area ("Focus on HatchUp", and "Focus on No Area"), one per Format style the Mac builds from `FormatCommand.all`. The app makes them from the row that names their pattern, and they carry no key.

### 8.2 Keeping the copies in step

- **Linux** reads the file where it is: `include_str!("../../../docs/specs/commands.json")` in `crates/daftar`, parsed once into a `CommandTable`.
- **macOS** keeps a copy at `Sources/DaftarUI/Resources/commands.json` (a `.copy` resource beside `Reader`), and **Android** at `core/src/main/resources/commands.json`, read through the class loader so the JVM tests read it too.
- `just commands` in `daftar-mac` and `daftar-android` copies the file from the sibling checkout, `../daftar-linux/docs/specs/commands.json`, and fails when there is none.
- The parity test `theCopyIsTheSpecs` (§17, test 30) compares the copy byte for byte with the sibling checkout when it is there, and on CI with the file `COMMANDS_JSON` names, which the workflow fetches from `daftar-linux`'s `main`. A change to the table is one commit in `daftar-linux` and one `just commands` commit in each other app, as a spec change is now.
- `version` goes up by one at every change, and this spec's note in `features.json` names the version the releases ship.

### 8.3 The table in wave 1 and wave 2

The file beside this spec is the table at the end of wave 2. The wave 1 releases ship it with `later` added, for every platform that has the row, to the rows that wave 2 builds: `go.focus`, `go.clear-focus` and `go.updates`. The `android` places name where a command is at the end of wave 2; for the one command Android cannot reach at all in wave 1, `go.inbox` (no Inbox card, screen or drawer before wave 2), the wave 1 releases also add `"later": ["android"]`. Wave 2 takes those `later` away and raises `version`. A row's `later` that names a page wave 3 builds (Linux's `go.job-search`, `go.review`, `go.weekly-review`, `go.review-cards`; Android's `go.job-search` and `go.review` in the drawer) stays through both waves. Linux's `edit.replace-note` and `view.sidebar` lose their `later` in version 2 with the editor's search bar and F9 (§1).

### 8.4 What each app builds from it

Every place a command is named reads the table: the menus, the palette, the shortcuts sheet, tooltips (`Edit (Ctrl+E)`) and the accessibility labels. Nothing types a title or a key by hand any more.

- **macOS:** a `TableCommand(id:)` helper makes the `Button` of a menu with the table's title, `systemImage` and `.keyboardShortcut` (from `KeyCombo.parse`); `PaletteCommands.all` maps ids to actions; `ShortcutList` lists the table, so `ShortcutList.contextual` and `extra` go. The duplicate "Pull" goes: a read-only vault shows `file.pull` and hides `file.sync`; a writable one shows both. The state-dependent titles (Show or Hide Inspector, Read or Edit, Bookmark or Remove Bookmark) become the table's fixed titles with a check mark.
- **Linux:** `main.rs` loops over the table: `app.set_accels_for_action(action_of(id), keys)` for each row it wires, so the accelerators are the table's. The palette (`window.rs` `commands`, `vault_tools.rs`, `extras.rs`) takes titles from the table and labels its keys from `accels_for_action` turned into `Ctrl+Shift+N`, never from a typed string. `win.replace-key` and `win.replace-in-vault` become one action.
- **Android:** each title is a string resource `command_<id with . and - as _>` (`command_note_export_pdf`), in sentence case as Material writes it. A test checks it against the table, ignoring case, so the names cannot drift.
- **Recent commands:** each palette maps the ids it kept before this table (`today`, `board`, `ready`, `drill`, …) to the new ids once, when it first reads them, and drops an id it cannot map.

### 8.5 The keys that change

The place keys are renumbered in the sidebar's order (decision 3), and every known collision is fixed. On macOS ⌘ and on Linux Ctrl are the same key wherever the platform allows it.

| Command | macOS before → after | Linux before → after | Why |
| --- | --- | --- | --- |
| Go to Inbox | ⌥⌘S (Scratchpad) → ⌘1 | Ctrl+Alt+S (Scratchpad) → Ctrl+1 | Place order; the note keeps Open Scratchpad, with no key |
| Go to Today | ⌘1 → ⌘2 | Ctrl+1 → Ctrl+2 | Place order |
| Go to Upcoming | new, ⌘3 | new, Ctrl+3 | Place order |
| Go to Tasks | ⌘5 (Ready) → ⌘4 | Ctrl+5 (Ready) → Ctrl+4 | Place order; opens the last view |
| Go to Job Search | ⇧⌘J → ⌘5 | none → Ctrl+5 (later) | Place order |
| Go to Review | ⌘4 (Weekly Review), ⇧⌘R (Review Cards) → ⌘6 | Ctrl+4 (kept for the review) → Ctrl+6 (later) | Place order |
| Show Waiting | ⌘6 → ⌘7 | Ctrl+6 → Ctrl+7 | After the places |
| Show Board | ⌘2 → ⌘8 | Ctrl+2 → Ctrl+8 | After the places |
| Show Epics | ⇧⌘E → ⌘9 | Ctrl+7 → Ctrl+9 | Epics gets its number, the same on both; [work-items.md](work-items.md) §5.4 changes with it |
| Open Today's Note | ⌘3 → ⌘L | Ctrl+3 → Ctrl+L | ⌘3 is Upcoming |
| Focus on Area… | new, ⇧⌘A | new, Ctrl+Shift+A | The focus switcher (§6.1); on Linux it takes GTK's Select None from text fields, which Daftar does not use |
| Open Previous / Next Periodic Note | ⌥⌘← / ⌥⌘→, kept | Ctrl+Alt+Left / Right → Alt+Page Up / Down | GNOME switches workspaces on Ctrl+Alt+Left and Right |
| New Task… | ⌥⌘T → ⇧⌘N | Ctrl+Alt+T → Ctrl+Shift+N | ⌥⌘T is the system's Show or Hide Toolbar; Ctrl+Alt+T opens a terminal on GNOME |
| New Folder… | ⇧⌘N → ⌥⇧⌘N | Ctrl+Shift+N → Ctrl+Alt+Shift+N | New Task takes ⇧⌘N, beside New Note's ⌘N |
| Sync Now | ⇧⌘S → ⌥⌘S | Ctrl+Shift+S → Ctrl+Alt+S | ⇧⌘S is Save As or Duplicate in every Mac app; the same key on both |
| Replace in Vault… | ⌥⌘F, kept | Ctrl+Shift+H → Ctrl+Alt+F | Ctrl+Shift+H is Highlight in the editor; the same key as macOS |
| Rename Note… | ⌘R, kept | F2 and Ctrl+R → F2 | Ctrl+R is Neovim's redo, which the editor takes first |
| Export Note as PDF… | ⌥⇧⌘E → ⇧⌘E | Ctrl+Shift+E, kept | Epics frees ⇧⌘E; the same key on both |
| Open Random Note | none → ⇧⌘R | Ctrl+Shift+R, kept | Review frees ⇧⌘R; the same key on both |
| Zoom to Fit | ⌘9 → ⌥⌘9 | — | ⌘9 is Epics |
| Move Note To… | ⌥⌘M, kept | none → Ctrl+Alt+M | Linux lacked the key |
| Focus Other Pane | none → ⌥⌘\ | Ctrl+Alt+\, kept | macOS lacked the key |
| Reopen Closed Tab | ⇧⌘T, kept | none → Ctrl+Shift+T (later) | Linux lacks the command |
| Copy Block Link | ⌥⌘B, kept | none → Ctrl+Alt+B (later) | Linux lacks the command |
| Show Keyboard Shortcuts | ⌘/, kept | none → Ctrl+? | GNOME's key for the sheet |
| Show Sidebar | ⌃⌘S (system), kept | none → F9 (wave 2) | The Linux narrow-window work, outside this spec |
| Move Section Up / Down | ⌥⌘↑ / ⌥⌘↓, kept | Ctrl+Alt+Up / Down → Ctrl+Alt+Page Up / Page Down | GNOME switches workspaces on Ctrl+Alt+Up and Down too (`switch-to-workspace-up` and `-down`), so the editor never sees them; `editor.rs` changes with it |
| Replace in Note… | — (the text view's find bar) | none → Ctrl+H (wave 2) | GNOME's key for replace; the Linux editor's search bar, outside this spec |

The release notes of both desktops list this table under "Keys that moved". A key that moved does nothing at its old place: it is not kept as a second key, so the old habit fails visibly rather than doing something else later.

### 8.6 The table

The whole table, as `commands.json` version 2 holds it (version 1 had `later` on the wave 2 rows, §8.3), generated from the file so the two cannot disagree; ✓ marks a toggle. Linux keys are shown as the shortcuts sheet shows them.

| ID | Title | macOS | Linux | Android | Aliases |
| --- | --- | --- | --- | --- | --- |
| `go.back` | Go Back | `⌘[` | `Ctrl+[`, `Alt+Left` | system | previous, history back |
| `go.forward` | Go Forward | `⌘]` | `Ctrl+]`, `Alt+Right` | — | next |
| `go.inbox` | Go to Inbox | `⌘1` | `Ctrl+1` | home, drawer | scratchpad, triage, captured |
| `go.today` | Go to Today | `⌘2` | `Ctrl+2` | home, drawer | agenda, due, overdue, meetings, slipped, waiting today |
| `go.upcoming` | Go to Upcoming | `⌘3` | `Ctrl+3` | home, drawer | next 7 days, this week, later, holidays |
| `go.tasks` | Go to Tasks | `⌘4` | `Ctrl+4` | bar, drawer | todo, work |
| `go.job-search` | Go to Job Search | `⌘5` | `Ctrl+5` (later) | drawer | jobs, applications, interviews, job board |
| `go.review` | Go to Review | `⌘6` | `Ctrl+6` (later) | drawer (later) | weekly review, cards, drill, flashcards |
| `go.ready` | Show Ready | no key | no key | tasks | ready tasks, next actions, do now |
| `go.waiting` | Show Waiting | `⌘7` | `Ctrl+7` | tasks | waiting for, on hold, delegated |
| `go.board` | Show Board | `⌘8` | `Ctrl+8` | tasks | task board, kanban, columns |
| `go.epics` | Show Epics | `⌘9` | `Ctrl+9` | tasks, drawer | epic board, projects |
| `go.weekly-review` | Open Weekly Review | no key | no key (later) | drawer (later) | review note, this week's review |
| `go.review-cards` | Show Review Cards | no key | no key (later) | drawer (later) | drill, flashcards, cards due |
| `go.focus` | Focus on Area… | `⇧⌘A` | `Ctrl+Shift+A` | tasks, drawer | area, client, focus, all areas |
| `go.clear-focus` | Clear Focus | no key | no key | tasks | all areas, unfocus |
| `go.updates` | Go to Updates | no key | no key | — | updated, changed since read, unread |
| `go.home` | Go Home | `⇧⌘D` | `Ctrl+Shift+D`, `Alt+Home` | bar | home page, start |
| `go.periodic-note` | Open Today's Note (a weekly vault: Open This Week's Note) | `⌘L` | `Ctrl+L` | home | periodic note, daily note, week note, journal, log |
| `go.previous-period` | Open Previous Periodic Note | `⌥⌘←` | `Alt+Page Up` | — | previous day, previous week, last week |
| `go.next-period` | Open Next Periodic Note | `⌥⌘→` | `Alt+Page Down` | — | next day, next week |
| `go.random-note` | Open Random Note | `⇧⌘R` | `Ctrl+Shift+R` | — | random, serendipity |
| `go.quick-open` | Open Quickly | `⌘P`, `⌘O` | `Ctrl+P`, `Ctrl+O` | — | quick open, switcher, go to file, find note |
| `go.command-palette` | Show Command Palette | `⇧⌘P` | `Ctrl+Shift+P` | — | commands, palette |
| `go.link-hints` | Show Link Hints | no key | — | — | follow link, vimium |
| `go.link-hints-tab` | Show Link Hints for New Tab | no key | — | — | follow link in tab |
| `go.notes` | Go to Notes | — | — | bar | browse, files, folders |
| `go.calendar` | Go to Calendar | — | — | home | month, meetings |
| `file.new-note` | New Note | `⌘N` | `Ctrl+N` | home, notes | create note, add note |
| `file.new-task` | New Task… | `⇧⌘N` | `Ctrl+Shift+N` | home, tasks | add task, create task, todo |
| `file.new-folder` | New Folder… | `⌥⇧⌘N` | `Ctrl+Alt+Shift+N` | notes | create folder |
| `file.capture` | Capture… | no key | no key | home | quick capture, add to inbox, jot |
| `file.open-scratchpad` | Open Scratchpad | no key | no key | — | inbox note, scratch |
| `file.new-tab` | New Tab | `⌘T` | `Ctrl+T` | — | open in new tab |
| `file.reopen-tab` | Reopen Closed Tab | `⇧⌘T` | `Ctrl+Shift+T` (later) | — | undo close tab |
| `file.close-tab` | Close Tab | `⌘W` | `Ctrl+W` | — | — |
| `file.new-window` | New Window | `⌥⌘N` | `Ctrl+Alt+N` | — | — |
| `file.clip` | Clip Web Page… | — | `Ctrl+Shift+L` | — | clipping, save page |
| `file.save` | Save Note | — | `Ctrl+S` | — | write |
| `file.open-vault` | Open Vault… | `⇧⌘O` | `Ctrl+Shift+O` | settings | add vault, switch vault |
| `file.forget-vault` | Forget Vault… | no key | no key | settings | remove vault |
| `file.sync` | Sync Now | `⌥⌘S` | `Ctrl+Alt+S` | notes | git, push, commit, pull |
| `file.pull` | Pull Now | no key | no key | notes | git pull, fetch |
| `file.conflicts` | Resolve Sync Conflicts… | no key | no key | — | merge, rebase |
| `note.edit` | Edit Note ✓ | `⌘E` | `Ctrl+E` | note | read, reader, edit mode |
| `note.bookmark` | Bookmark Note ✓ | `⌘D` | `Ctrl+D` | note.note | star, favourite, remove bookmark |
| `note.rename` | Rename Note… | `⌘R` | `F2` | notes | rename file |
| `note.move` | Move Note To… | `⌥⌘M` | `Ctrl+Alt+M` | notes | move file, file into folder |
| `note.extract` | Extract Selection to New Note… | `⌥⌘X` | `Ctrl+Alt+X` | — | refactor, split note |
| `note.set-icon` | Set Icon… | no key | no key (later) | — | emoji, lucide |
| `note.trash` | Move Note to Trash… | no key | no key | notes | delete note, remove note |
| `note.history` | Show Note History | `⌥⌘Y` | `Ctrl+Alt+Y` | note.note | git log, versions, changes |
| `note.graph` | Show Graph | `⌥⌘G` | `Ctrl+Alt+G` | note.note | connections, links graph, network |
| `note.copy-link` | Copy Note Link | no key | no key | note.share | wikilink, copy link |
| `note.copy-path` | Copy Note Path | no key | no key | — | path |
| `note.reveal` | Show in Files (macOS: Show in Finder) | no key | no key | — | reveal, finder, file manager |
| `note.open-obsidian` | Open in Obsidian | no key | — | — | obsidian |
| `note.open-neovide` | Open in Neovide | — | no key | — | neovim, vim |
| `note.export-pdf` | Export Note as PDF… | `⇧⌘E` | `Ctrl+Shift+E` | note.share | pdf, print |
| `note.share` | Share Note… | — | — | note.share | send |
| `note.mark-verified` | Mark Note as Verified | no key | no key | — | concept, verified |
| `note.add-task` | Add Task to Note… | — | — | note.write | new task here |
| `note.properties` | Edit Properties… | — | — | note.write | front matter, yaml |
| `note.places` | Show Places in Note | — | — | note.note | reading places, positions |
| `note.outline` | Show Outline | — | — | note | headings, table of contents |
| `note.links` | Show Links | — | — | note | backlinks |
| `note.pin` | Pin Note to Home Screen ✓ | — | — | note.home-screen | shortcut, launcher |
| `note.widget` | Add Note as Widget | — | — | note.home-screen | widget |
| `edit.copy-block-link` | Copy Block Link | `⌥⌘B` | `Ctrl+Alt+B` (later) | — | block id, ^block |
| `edit.find` | Find… | `⌘F` | `Ctrl+F` | note | find in note, search in note |
| `edit.find-next` | Find Next | `⌘G` | `Ctrl+G` | — | — |
| `edit.find-previous` | Find Previous | `⇧⌘G` | `Ctrl+Shift+G` | — | — |
| `edit.replace-note` | Replace in Note… | — | `Ctrl+H` | — | find and replace, replace |
| `edit.search-vault` | Search in Vault | `⇧⌘F` | `Ctrl+Shift+F` | bar | search the notes, grep, full text |
| `edit.replace-vault` | Replace in Vault… | `⌥⌘F` | `Ctrl+Alt+F` | — | find and replace, replace everywhere |
| `edit.rename-tag` | Rename Tag… | no key | no key | — | tag |
| `edit.select-next` | Select Next Occurrence | `⌥⌘E` | — | — | multiple cursors |
| `edit.select-all-occurrences` | Select All Occurrences | `⌃⌘G` | — | — | multiple cursors |
| `edit.paste-plain` | Paste as Plain Text | `⌥⇧⌘V` (built in) | `Ctrl+Shift+V` | — | paste and match style |
| `edit.format-note` | Format Note | `⌥⇧⌘F` | `Ctrl+Alt+Shift+F` | — | prettier, tidy |
| `edit.fix-vault` | Fix All Problems in Vault | no key | no key (later) | — | just fix, lint fix |
| `edit.translate` | Translate… | `⌃⌘T` | — | — | persian, spanish, english |
| `edit.read-aloud` | Read Note Aloud ✓ | `⌥⌘R` | `Ctrl+Alt+R` | note.note | speak, stop reading, text to speech |
| `edit.assistant` | Ask Apple Intelligence… | `⌥⌘A` | — | — | summarize, ai |
| `format.bold` | Bold | `⌘B` | `Ctrl+B` | editor | strong |
| `format.italic` | Italic | `⌘I` | `Ctrl+I` | editor | emphasis |
| `format.highlight` | Highlight | `⇧⌘H` | `Ctrl+Shift+H` | editor | mark, == |
| `format.strikethrough` | Strikethrough | `⇧⌘X` | `Ctrl+Shift+X` | editor | strike, ~~ |
| `format.code` | Inline Code | `⇧⌘C` | `Ctrl+Shift+C` | editor | backtick |
| `format.link` | Link to Note… | `⌘K` | `Ctrl+K` | editor | wikilink, insert link |
| `format.heading-1` | Heading 1 | `⌥⌘1` | `Ctrl+Alt+1` | — | h1 |
| `format.heading-2` | Heading 2 | `⌥⌘2` | `Ctrl+Alt+2` | — | h2 |
| `format.heading-3` | Heading 3 | `⌥⌘3` | `Ctrl+Alt+3` | — | h3 |
| `format.heading-4` | Heading 4 | `⌥⌘4` | `Ctrl+Alt+4` | — | h4 |
| `format.heading-5` | Heading 5 | `⌥⌘5` | `Ctrl+Alt+5` | — | h5 |
| `format.heading-6` | Heading 6 | `⌥⌘6` | `Ctrl+Alt+6` | — | h6 |
| `format.body` | Body | `⌥⌘0` | `Ctrl+Alt+0` | — | paragraph, plain text, no heading |
| `format.toggle-task` | Toggle Task | `⌘↩` | `Ctrl+Return` | editor | checkbox, tick |
| `format.line-up` | Move Line Up | `⌥↑` | `Alt+Up` | — | — |
| `format.line-down` | Move Line Down | `⌥↓` | `Alt+Down` | — | — |
| `format.duplicate-line` | Duplicate Line | `⌥⇧↓` | `Alt+Shift+Down` | — | copy line down |
| `format.duplicate-line-up` | Duplicate Line Above | `⌥⇧↑` | `Alt+Shift+Up` | — | copy line up |
| `format.delete-line` | Delete Line | `⇧⌘K` | `Ctrl+Shift+K` | — | — |
| `structure.rename-heading` | Rename Heading… | no key | no key (later) | outline | retitle section |
| `structure.section-up` | Move Section Up | `⌥⌘↑` | `Ctrl+Alt+Page Up` | outline | move heading up |
| `structure.section-down` | Move Section Down | `⌥⌘↓` | `Ctrl+Alt+Page Down` | outline | move heading down |
| `structure.sort-headings` | Sort Headings Under This | no key | no key | outline | alphabetize sections |
| `structure.sort-tasks` | Sort Tasks | no key | no key | note.write | done first, order tasks |
| `view.sidebar` | Show Sidebar ✓ | `⌃⌘S` (built in) | `F9` | — | hide sidebar |
| `view.inspector` | Show Inspector ✓ | `⌥⌘I` | `Ctrl+Alt+I` | — | hide inspector, info, outline |
| `view.terminal` | Show Terminal ✓ | `` ⌃` `` | `` Ctrl+` `` | — | hide terminal, shell |
| `view.problems` | Show Problems ✓ | `⇧⌘M` | `Ctrl+Shift+M` | — | hide problems, audit, lint |
| `view.split` | Split Right ✓ | `⌘\` | `Ctrl+\` | — | close split, side by side |
| `view.other-pane` | Focus Other Pane | `⌥⌘\` | `Ctrl+Alt+\` | — | switch pane |
| `view.hidden-files` | Show Hidden Files ✓ | `⇧⌘.` | `Ctrl+Shift+.`, `Ctrl+>` | settings | hide hidden files, dotfiles |
| `view.typewriter` | Use Typewriter Mode ✓ | no key | — | — | centre the line |
| `view.focus-mode` | Use Focus Mode ✓ | no key | no key | — | dim other paragraphs |
| `view.spelling` | Check Spelling While Typing ✓ | no key | — | — | spell check |
| `view.zoom-in` | Zoom In | `⌘+` | `Ctrl++`, `Ctrl+=` | — | bigger text, larger |
| `view.zoom-out` | Zoom Out | `⌘-` | `Ctrl+-` | — | smaller text |
| `view.actual-size` | Zoom to Actual Size | `⌘0` | `Ctrl+0` | — | actual size, reset zoom, 100% |
| `view.zoom-fit` | Zoom to Fit | `⌥⌘9` | — | — | fit picture |
| `window.next-tab` | Show Next Tab | `⌃⇥` | `Ctrl+Tab`, `Ctrl+Page Down` (built in) | — | — |
| `window.previous-tab` | Show Previous Tab | `⌃⇧⇥` | `Ctrl+Shift+Tab`, `Ctrl+Page Up` (built in) | — | — |
| `window.tab-number` | Show Tab by Number | — | `Alt+1`, `Alt+2`, `Alt+3`, `Alt+4`, `Alt+5`, `Alt+6`, `Alt+7`, `Alt+8`, `Alt+9` (built in) | — | — |
| `window.close-other-tabs` | Close Other Tabs | no key | no key (later) | — | — |
| `window.move-tab` | Move Tab to New Window | no key | no key (later) | — | detach tab |
| `window.merge` | Merge All Windows | no key | — | — | — |
| `help.shortcuts` | Show Keyboard Shortcuts | `⌘/` | `Ctrl+?` | — | keys, cheat sheet, hotkeys |
| `app.main-menu` | Open Main Menu | — | `F10` (built in) | — | primary menu, hamburger |
| `app.settings` | Open Settings | `⌘,` | `Ctrl+,` | home, drawer | preferences, options |
| `app.about` | About Daftar | no key (built in) | no key | settings | version |
| `help.github` | Open Daftar on GitHub | no key | no key | settings | readme, issues, website |
| `app.quit` | Quit Daftar | `⌘Q` (built in) | `Ctrl+Q` | — | exit |

## 9. Menus (wave 1)

Every menu item below is a row of the table, with the table's title and key; "—" is a separator.

### 9.1 macOS

The menu bar keeps Apple's order: Daftar, File, Edit, Format, Note, View, Go, Window, Help. Items AppKit owns (About Daftar, Settings…, Quit Daftar, Close, Enter Full Screen, Show Sidebar) keep AppKit's titles and keys; their rows give the palette and the sheets the same command. The File menu drops from about 28 items to 13; the note's own commands go to a new **Note** menu, the structure edits to **Format › Structure**, and the speech and language commands to Edit.

- **Daftar:** About Daftar, — , Settings… ⌘, , — , Services, Hide, Hide Others, Show All, — , Quit Daftar ⌘Q (all AppKit's).
- **File:** New Note ⌘N, New Task… ⇧⌘N, New Folder… ⌥⇧⌘N, Capture…, — , New Tab ⌘T, New Window ⌥⌘N, Reopen Closed Tab ⇧⌘T, Close Tab ⌘W, — , Open Scratchpad, Open Vault… ⇧⌘O, Switch Vault ▸ (the vaults, then Forget Vault…), — , Sync Now ⌥⌘S (Pull Now in a read-only vault), Resolve Sync Conflicts… (while a rebase stopped).
- **Edit:** AppKit's Undo to Select All (Undo names the edit it takes back, §13.4), Paste as Plain Text ⌥⇧⌘V, Copy Block Link ⌥⌘B, — , Find ▸ (Find… ⌘F, Find Next ⌘G, Find Previous ⇧⌘G, — , Search in Vault ⇧⌘F, Replace in Vault… ⌥⌘F, Rename Tag…), Select Next Occurrence ⌥⌘E, Select All Occurrences ⌃⌘G, — , Format Note ⌥⇧⌘F, Fix All Problems in Vault, — , Translate… ⌃⌘T, Read Note Aloud ⌥⌘R ✓, Ask Apple Intelligence… ⌥⌘A, — , AppKit's Spelling and Speech.
- **Format:** Bold ⌘B, Italic ⌘I, Highlight ⇧⌘H, Strikethrough ⇧⌘X, Inline Code ⇧⌘C, Link to Note… ⌘K, — , Heading 1 to 6 ⌥⌘1 to ⌥⌘6, Body ⌥⌘0, — , Toggle Task ⌘↩, Move Line Up ⌥↑, Move Line Down ⌥↓, Duplicate Line ⌥⇧↓, Duplicate Line Above ⌥⇧↑, Delete Line ⇧⌘K, — , **Structure ▸**: Rename Heading…, Move Section Up ⌥⌘↑, Move Section Down ⌥⌘↓, Sort Headings Under This, Sort Tasks. The Format keys stay shown, never taken (`FormatKeys`); Structure's are menu keys as before.
- **Note:** Edit Note ⌘E ✓, Bookmark Note ⌘D ✓, — , Rename Note… ⌘R, Move Note To… ⌥⌘M, Extract Selection to New Note… ⌥⌘X, Set Icon…, Move Note to Trash…, — , Show Note History ⌥⌘Y, Show Graph ⌥⌘G, — , Copy Note Link, Copy Note Path, Show in Finder, Open in Obsidian, Export Note as PDF… ⇧⌘E, — , Mark Note as Verified (only on a concept note). Every item is off when no note is on screen, as the File items are now.
- **View:** Show Sidebar ⌃⌘S ✓, Show Inspector ⌥⌘I ✓, Show Terminal ⌃\` ✓, Show Problems ⇧⌘M ✓, — , Split Right ⌘\ ✓, Focus Other Pane ⌥⌘\, — , Show Hidden Files ⇧⌘. ✓, Use Typewriter Mode ✓, Use Focus Mode ✓, Check Spelling While Typing ✓, — , Zoom In ⌘+, Zoom Out ⌘-, Zoom to Actual Size ⌘0, Zoom to Fit ⌥⌘9 (on a picture), — , Enter Full Screen (AppKit's). Zoom In, Out and Actual Size zoom a picture when one is on screen and the text otherwise, under the same title.
- **Go:** Go Back ⌘[, Go Forward ⌘], — , Inbox ⌘1, Today ⌘2, Upcoming ⌘3, Tasks ⌘4, Job Search ⌘5, Review ⌘6, — , Show Ready, Show Waiting ⌘7, Show Board ⌘8, Show Epics ⌘9, Open Weekly Review, Show Review Cards, — , Focus on Area… ⇧⌘A, Clear Focus, Focus ▸ (`Focus on <name>` for each area, then `Focus on No Area`) (wave 2), — , Go Home ⇧⌘D, Open Today's Note ⌘L, Open Previous Periodic Note ⌥⌘←, Open Next Periodic Note ⌥⌘→, Open Random Note ⇧⌘R, — , Open Quickly ⌘P, Show Command Palette ⇧⌘P, Show Link Hints, Show Link Hints for New Tab, — , Updates (wave 2). In the Go menu a title drops a leading "Go to " ("Go to Inbox" is "Inbox"), since the menu's name says it; that is the one mechanical change, and the palette, the sheets and the other menus keep the whole title.
- **Window:** AppKit's, then Show Previous Tab ⌃⇧⇥, Show Next Tab ⌃⇥, Close Other Tabs, Move Tab to New Window, Merge All Windows.
- **Help:** Show Keyboard Shortcuts ⌘/, Open Daftar on GitHub.

### 9.2 Linux: the primary menu, About and the shortcuts sheet

- **The primary menu** is a `gtk::MenuButton` with `open-menu-symbolic` at the end of the header bar, `primary` set so F10 opens it, tooltip "Main Menu (F10)". Its model: [New Window Ctrl+Alt+N] — [Open Vault… Ctrl+Shift+O, Switch Vault ▸, Forget Vault…] — [Show Hidden Files ✓, Sync Now Ctrl+Alt+S] — [Open Settings Ctrl+, , Show Keyboard Shortcuts Ctrl+?, About Daftar]. The items are `gio::MenuItem`s of the table's titles, whose accelerators GTK draws from `set_accels_for_action`; the Go menu's dropping of "Go to " does not apply here.
- **About Daftar** is an `adw::AboutDialog` with the content the three apps share: the app's name and icon and the version from `CARGO_PKG_VERSION`; the comments "A Markdown vault in Git, native everywhere." (the website's title) and "By El Cuaderno"; the developer "Parham Alvani" and the copyright "© 2026 El Cuaderno"; the website <https://elcuaderno.github.io>, then the links "Source code" to the repository, "Report an issue" to `https://github.com/elcuaderno/daftar-linux/issues/new/choose` (the organisation's issue forms; a link of its own, not `issue_url`, which libadwaita labels "Report an Issue") and "El Cuaderno on GitHub" to <https://github.com/elcuaderno>; the licence "GPL-3.0", linked to the repository's `LICENSE`; a legal section for each library the reading view bundles, with its licence (markdown-it, markdown-it-footnote, KaTeX and Mermaid MIT, highlight.js BSD-3-Clause, Lucide ISC, and the fonts Literata and Vazirmatn OFL-1.1); and the `daftar-cli` version in the debug info when `daftar-cli --version` answers. Open Daftar on GitHub opens the repository, not the website.
- **The shortcuts sheet** (Ctrl+? and the menu) is built from the table, never written by hand: a `gtk::ShortcutsWindow` with one section and a group per table group in the table's order, and a `gtk::ShortcutsShortcut` for each row whose `linux` field has a key and whose platform is not `later`, its `accelerator` the row's keys joined by a space and its `title` the row's title. When libadwaita 1.8 is the floor (wave 3), an `adw::ShortcutsDialog` takes its place from the same rows. The page keys (the board's h, j, k, l, Today's n and x) are a last group, "On a Page", from a list in the code that the duplicate test does not read.

### 9.3 Linux: the note menu

One `gio::Menu` built by one function, `note_menu(path)`, serves three places: a `view-more-symbolic` button in the header beside Edit, the note crumb (`note_crumb` in `crumbs.rs`, which builds its own today), and the tab's context menu (`adw::TabView::set_menu_model`). Its sections, matching macOS's Note menu:

- Edit Note ✓, Bookmark Note ✓
- Rename Note… F2, Move Note To… Ctrl+Alt+M, Extract Selection to New Note… Ctrl+Alt+X, Move Note to Trash…
- Show Note History Ctrl+Alt+Y, Show Graph Ctrl+Alt+G, Open in Neovide (when Neovide is installed)
- Copy Note Link, Copy Note Path, Show in Files, Export Note as PDF… Ctrl+Shift+E
- In the tab's context menu only, a first section: Close Tab, Close Other Tabs, Move Tab to New Window, Reopen Closed Tab.

The Structure commands (Move Section Up and Down, Sort Headings Under This, Sort Tasks, Rename Heading…) are in the editor's context menu under **Structure**, Linux's place for Format › Structure.

### 9.4 Android: the note screen

- **The top bar's actions**, from the start: the drawer button (or Back), the title, then **Edit** (`square-pen`, or `book-open` while editing, `contentDescription` "Edit note" / "Read note"), **Find** (`text-search`), **Outline**, the **links** count when there are backlinks, and **More**. The Graph's `waypoints` button moves into More. Edit is off in a read-only vault.
- **More** is one `DropdownMenu` in four groups, each led by a small label and parted by a `HorizontalDivider`:
    - **Write:** Add Task to Note…, Sort Tasks, Edit Properties…
    - **Note:** Bookmark Note ✓, Show Places in Note, Show Note History, Show Graph, Read Note Aloud ✓
    - **Share:** Share Note…, Copy Note Link, Export Note as PDF…
    - **Home screen:** Pin Note to Home Screen ✓, Add Note as Widget
- **Sync leaves the note's menu.** It stays on the Notes tab's menu and the pull to refresh of Notes and Home.
- A group with no item that applies (Write in a read-only vault) is not drawn, its label with it.

## 10. Creation (wave 1)

### 10.1 The commands

The same creation commands on every app, with the table's titles and keys:

| Command | What it does |
| --- | --- |
| **New Note** (`file.new-note`) | The New Note form (name, folder, template; the folder's own `template` from `[folders."<folder>"]` chosen first, [more-vault-settings.md](more-vault-settings.md) §6) in the current folder: the folder selected in the tree, else the open note's folder, else the vault's root (Android: the folder Notes shows, else the root). |
| **New Task…** (`file.new-task`) | The New Task form ([new-task.md](new-task.md)), into the current task note as today. |
| **Capture…** (`file.capture`) | The capture field (`capture.rs` on Linux, `QuickCapture` on macOS, the capture sheet on Android), writing to the scratchpad as today. Android names it "Capture" with no `…`, as Material writes a menu item. |
| **Open Today's Note** (`go.periodic-note`) | Opens the periodic note of today, made from its template when it is not there (`VaultStore::periodic_note`, the Mac's `openPeriodicNote`, Android's journal shortcut); `Open This Week's Note` in a weekly vault. In a creation menu it is shown as `Today's Note` or `This Week's Note`, the noun alone. |
| **New Folder…** (`file.new-folder`) | Desktop only, in the New menu. |

In a read-only vault, New Note, New Task, New Folder and Capture are off with the tooltip `This vault is read-only (daftar.readonly).`; Today's Note opens the note when it exists and is off when it would have to be made.

`file.new-note` and the empty states' `newNote` action (§11.4) take an optional starting text: `files::Action::NewNote` grows a `text` on Linux, `fileAction = .newNote(folder:text:)` on macOS, and the New note sheet takes one on Android.

### 10.2 Linux: the New split button

- An `adw::SplitButton` at the start of the sidebar's header bar (beside the sync button, `side_header.pack_start`), with the icon `document-new-symbolic`, the tooltip `New Note (Ctrl+N)`, and its main click `win.new-note` with the current folder.
- Its menu (`gio::Menu`), in this order, each item with its accelerator shown by GTK from the action's accels: **New Note**, **New Task…**, **New Folder…**, a separator, **Capture…** (`app.capture`), **Today's Note** (`win.periodic`; its label follows the period).
- `win.new-task` loses `<Ctrl><Alt>t`; `win.periodic-previous` and `win.periodic-next` lose `<Ctrl><Alt>Left` and `<Ctrl><Alt>Right`; `win.periodic` loses `<Ctrl>3`. Their new keys are the table's (§8.5).
- At the narrow breakpoint (600 sp, when the split view collapses) the button stays in the sidebar's header, which is then the first page.
- Accessibility: the button's accessible name is "New Note", its dropdown's "More ways to create".

### 10.3 Android: the FAB menu

- A `FloatingActionButtonMenu` with a `ToggleFloatingActionButton` (Material 3 Expressive, from the Compose BOM the app uses, `@OptIn(ExperimentalMaterial3ExpressiveApi::class)` as `Loading.kt` and `Theme.kt` opt in today) on **Home** and **Notes**, at the bottom end, above the bottom bar. The closed button shows `Icons.Filled.Add`, the open one `Icons.Filled.Close`.
- Its items, from the button upward: **Capture** (`Icons.Outlined.Edit`), **New task** (`Icons.Outlined.AddTask`), **New note** (`Icons.Outlined.NoteAdd`), **Today's note** (`Icons.Outlined.Today`; "This week's note" for a weekly period). Sentence case, as Android names things.
- **Tasks** keeps its own FAB for New task (`TasksScreen.kt` today), since that is the screen's one creation; it does not get the menu.
- **New note** opens a bottom sheet with the name field focused and the keyboard up, the folder as a chip (Notes' folder, else the root; a tap picks another), and the template chip when the folder has one; **Create** writes the note through `VaultWriteRepository.createNote` with the folder's template (`NoteTemplates.startOf`) and opens it in the editor.
- The menu closes on an item, on Back, on a tap outside, and when the list scrolls; the FAB hides while the list scrolls down and comes back when it scrolls up.
- In a read-only vault, or one whose credential cannot push (`VaultWriteRepository.writable`), the menu holds only Today's note when that note exists, and no FAB is shown when it does not.
- TalkBack: the toggle says "Create, collapsed" or "expanded"; each item is a button with its label.

## 11. Empty states (wave 1)

### 11.1 The component

Each app has **one** empty-state component, and every place and view that can be empty uses it. A list inside a card (the inspector's backlinks, an epic panel with no open task) keeps its one quiet line (`EmptyHint` on macOS, `today::muted` on Linux, a `bodyMedium` line on Android): the component is for a place whose whole content is empty, and for Today's Do today part in its compact style.

The component has four parts, always in this order:

1. **The panda** ([look.md](look.md), "Empty pages"; until the calm look, the place's own icon of §11.3), in the secondary colour, 48 pt on macOS (`ContentUnavailableView`'s size), 64 px on Linux (`adw::StatusPage`), 96 dp on Android with no circle, since its thin lines need the size.
2. **A title**: a few words, in sentence case, with no full stop. It says the state, not the cause ("All clear", not "No ready tasks found").
3. **One line**: one sentence, with a full stop, that says why it is empty or what fills it. It may name a value of the vault (a symbol, a count, a day). Code (`job_stage`, `[w]`) is in a code span on macOS and Linux (`<tt>`), plain on Android.
4. **One action**, or none where this spec says none: a button that does the most likely next thing. Never two buttons.

| | macOS | Linux | Android |
| --- | --- | --- | --- |
| Type | `struct EmptyState: View` over `ContentUnavailableView { Label } description: { Text } actions: { Button }` | `fn empty_state(state: &EmptyState) -> adw::StatusPage`; the action is a `gtk::Button` with `pill` and `suggested-action`, its `action_name` and target set from the state | `@Composable fun EmptyState(state: EmptyState, onAction: (EmptyAction) -> Unit)`; the action is a `FilledTonalButton` |
| Compact (in a card or a narrow pane) | `.controlSize(.small)`, the icon left out | the `compact` style class on the status page | the icon left out, the title `titleSmall` |
| Accessibility | one element: "<title>. <line>", then the button | the status page reads title and description; the button is focusable | `Modifier.semantics(mergeDescendants = true)` on the text; the button separate |

**The words come from a pure function**, not from the view. Each app's core has `EmptyStates` (Swift `enum EmptyStates` in DaftarCore, Rust `daftar_core::empty_states`, Kotlin `object EmptyStates` in `core/markdown`) with one function per place that takes the facts it needs and returns `EmptyState { icon, title, line, action }`, where `icon` is the place's key (§11.3) and `action` one of a closed set:

```text
capture · newTask · newNote(folder, text) · newEpicNote · showUpcoming · showAllNotes · showChecklists ·
showClosed · clearFilter · clearFocus · syncNow · chooseCalendars · openVault · addVault · searchByMeaning ·
openWeeklyReview · openDaftarToml · close
```

Each app maps an action to its own command (§11.4). `BoardView.emptyMessage` on macOS becomes `EmptyStates.board`, its words kept.

### 11.2 The states, word for word

The placeholders are filled by the function: `<q>` is the query as typed, trimmed; `<note>` a note's title; `<day>` a relative day in the app's style (`tomorrow`, `Fri 4 Dec`, as `RelativeDay.label`); `<n>` a count; `<w>` the vault's first `ON_HOLD` status symbol ([work-items.md](work-items.md) §2.1); `<folder>` the week notes' folder (`Calendar`); `<area>` the focused area's name.

| Place or view | When | Title | Line | Action |
| --- | --- | --- | --- | --- |
| **Inbox** (wave 2) | the inbox note has no item (`Inbox::items` is empty) | Inbox zero | Everything you captured has found its note. | **Capture** (`capture`) |
| Inbox (wave 2) | there is no inbox note | No inbox yet | Capture writes to `<inbox path>`, and each item waits here until it moves. | **Capture** |
| **Today**, Do today | no overdue, due or in-progress task; the meetings, the job search's event and Slipped and waiting still show | Nothing due today | Next: `<task>` `<day>`. — or, with no dated open task: No open task has a date. | **Show Upcoming** (`showUpcoming`) |
| Today, the meetings | the week note of today exists and has no meeting | — (one muted line: "No meetings today.") | | |
| **Calendar not synced** (Today's meetings) | no week note for today in `<folder>/` (desktop; Android with calendars chosen reads them live, so this does not happen there) | Calendar not synced today | There is no week note for today in `<folder>/`. Daftar on the phone writes it when it syncs. | **Sync Now** (`syncNow`) |
| Calendar not synced, Android | no calendar chosen and no week note for today | No calendar chosen | Choose the phone's calendars and Daftar writes `<folder>/<week>.md` for the other devices. | **Choose Calendars** (`chooseCalendars`) |
| Calendar written before today | the week note exists but its last change (its last commit, else its file's modified time) is before today | — (no empty state: the meetings show, and the part's header says "Written `<day>`" in the secondary colour) | | |
| **Upcoming** | no open task in the next 7 days | Nothing coming up | No open task is due or scheduled in the next 7 days. | **New Task** (`newTask`) |
| **Ready** | no ready task | All clear | No task can be started today. — then, when any: `<n>` wait on someone. — then, when any open task starts or is scheduled later: The next starts `<day>`. | **Show Upcoming** |
| **Waiting** | no open task is `ON_HOLD` or has a `waiting` field | Nothing waiting | Mark a task `[<w>]`, or add `[waiting:: Name]` to it, to keep track of what others owe you. (With no `ON_HOLD` status in the vault: Add `[waiting:: Name]` to a task to keep track of what others owe you.) | **New Task** |
| **Board** | a filter `<q>` matches nothing, checklists hidden would match | No task matches “`<q>`” | Checklist items do: the boxes with no date in notes outside the task folders. | **Show Checklists** (`showChecklists`) |
| Board | a filter matches nothing in one note | No task matches “`<q>`” | In `<note>`. Clear the filter, or look in all notes. | **Show All Notes** (`showAllNotes`) |
| Board | a filter matches nothing | No task matches “`<q>`” | Clear the filter to see every task. | **Clear Filter** (`clearFilter`) |
| Board | one note chosen, no open task in it | No open tasks in `<note>` | The board is showing this note only. | **Show All Notes** |
| Board | only checklists would show | No dated tasks | The boxes with no date in notes outside the task folders are checklists, and are not shown. | **Show Checklists** |
| Board | the vault has tasks, none open | Nothing open | Every task is done or cancelled. | **New Task** |
| Board | the vault has no task | No tasks | A task is a line like `- [ ] Call Sara 📅 2026-11-02` in any note. | **New Task** |
| **Epics** | no epic note | No epics | An epic is a note whose front matter has `type: epic`; its tasks name it, sit under a heading that links to it, or are in it. | **New Epic Note** (`newEpicNote`: New Note with the text `---\ntype: epic\nstatus: <first of epic_statuses>\n---\n`, in the current folder) |
| Epics | every epic is closed and Closed is folded | Every epic is closed | `<n>` closed epics are folded in Closed. | **Show Closed** (`showClosed`) |
| **Job Search** | no note has `job_stage` | No applications | An application is a note with a `job_stage` property, such as `job_stage: applied`. | **New Note** (`newNote` with the text `---\njob_stage: applied\njob_applied: <today>\n---\n`, in the current folder) |
| Job Search, the events strip | nothing booked in 14 days | — (one line: "Nothing is booked in the next 14 days.") | | |
| **Review Cards** | the deck ([drill-review.md](drill-review.md) §1, `Learning/Interview-Preparation` by default) has no card | No cards | A card is a heading in `<deck folder>`, and its section is the answer. | **Open Weekly Review** (`openWeeklyReview`) where the app has the review page, else none |
| Review Cards | cards exist, none due | No cards are due | The next is due `<day>`. | **Open Weekly Review**, else none |
| Review Cards | a session just ended | Done for now | `<n>` cards reviewed. The next is due `<day>`. | **Close** (`close`) |
| **Updates** (wave 2) | no note changed since it was read | All read | No note changed since you last read it. | none |
| **Any narrowed place** (wave 2) | the focus leaves the list empty, and the list without the focus would not be | Nothing in `<area>` | The focus shows `<area>` only. | **Clear Focus** (`clearFocus`) |
| **Search** | a query `<q>` finds no note, search by meaning available and on (desktop, `meaning.search`) | No results for “`<q>`” | No note says these words. | **Search by Meaning** (`searchByMeaning`) |
| Search | the same, without meaning search (Android; a desktop with it off) | No results for “`<q>`” | No note says these words. | **New Note “`<q>`”** (`newNote` named `<q>` in the vault's root, empty) |
| **Settings search** (wave 2) | no setting matches `<q>` | No setting matches “`<q>`” | A key Daftar has no control for may still be set in .daftar.toml. | **Open .daftar.toml** (`openDaftarToml`) |
| **First run** | no vault chosen | Choose a vault | A vault is a folder of Markdown notes, usually a Git repository. | desktop **Open Vault…** (`openVault`); Android **Add a Vault** (`addVault`) |
| A vault with no notes | the vault's index has no note | This vault has no notes yet | `<vault folder name>` holds no Markdown file. | **New Note** (`newNote` in the root) |
| Android Notes, a vault not yet synced | the vault is set up and its first sync has not finished | Not synced yet | Pull down to sync, or wait for the first sync to finish. | none (the pull gesture is the action; `browse_empty` today) |

Rules for every state:

- **The words above are the words.** A platform may change the punctuation of a key name only (`⌘` against `Ctrl`); it does not reword.
- **An action that cannot run is not shown.** In a read-only vault ([read-only-vault.md](read-only-vault.md)) **New Task**, **New Note**, **New Epic Note** and **Capture** are left out and the state shows no button; **Sync Now** stays (a read-only clone pulls). An action whose page the platform does not have yet (Open Weekly Review on Linux and Android) is left out too.
- **Today's "Nothing due today" never hides the meetings, the job search's next event, or Slipped and waiting** (decision 4): it replaces only the Do today list.

### 11.3 Icons

The same keys name the sidebar's and the drawer's rows (§4). Linux ships `mail-inbox-symbolic`, `emblem-ok-symbolic` and `briefcase-symbolic` itself (`data/icons/`), since Adwaita 49 has none of them; a theme that has its own draws its own.

| Key | macOS (SF Symbol) | Linux (icon name) | Android (Material Symbols, outlined) |
| --- | --- | --- | --- |
| inbox | `tray` | `mail-inbox-symbolic` | `Icons.Outlined.Inbox` |
| today | `checkmark.circle` | `emblem-ok-symbolic` | `Icons.Outlined.TaskAlt` |
| upcoming | `calendar` | `x-office-calendar-symbolic` | `Icons.Outlined.Upcoming` |
| calendar | `calendar.badge.exclamationmark` | `x-office-calendar-symbolic` | `Icons.Outlined.EventBusy` |
| ready (and the Tasks row) | `checkmark.seal` | `emblem-ok-symbolic` | `Icons.Outlined.Verified` |
| waiting | `person.crop.circle.badge.clock` | `avatar-default-symbolic` | `Icons.Outlined.HourglassEmpty` |
| board | `checklist` | `checkbox-checked-symbolic` | `Icons.Outlined.ViewKanban` |
| epics | `flag.2.crossed` | `emoji-flags-symbolic` | `Icons.Outlined.Flag` |
| jobs | `briefcase` | `briefcase-symbolic` | `Icons.Outlined.Work` |
| cards (and the Review row) | `rectangle.on.rectangle.angled` | `view-paged-symbolic` | `Icons.Outlined.Style` |
| updates | `sparkles` | `starred-symbolic` | `Icons.Outlined.AutoAwesome` |
| search | `magnifyingglass` | `system-search-symbolic` | `Icons.Outlined.SearchOff` |
| vault | `books.vertical` | `folder-symbolic` | `Icons.Outlined.FolderOpen` |

### 11.4 Actions

| Action | macOS | Linux | Android |
| --- | --- | --- | --- |
| capture | `QuickCaptureController.shared.show()` | `app.capture` | the capture sheet (`CaptureActivity`'s content, as the tile opens it) |
| newTask | `window.newTask(store:)` | `win.new-task` | `AddTaskDialog` |
| newNote, newEpicNote | `fileAction = .newNote(folder:text:)` | `win.new-note` with the folder and the text | the New note sheet (§10.3) with the text |
| showUpcoming | Go › Upcoming | `win.upcoming` | `UpcomingRoute` |
| showAllNotes, showChecklists, clearFilter, showClosed | the board's or the page's own state | the page's own widgets | the screen's ViewModel |
| clearFocus | `Clear Focus` | `win.clear-focus` | clears the chip |
| syncNow | Sync Now | `win.sync` | a sync of the vault (`SyncScheduler` run now) |
| chooseCalendars | — | — | Settings › This Vault › Calendar |
| openVault, addVault | Open Vault… | `win.open-vault` | the add-vault flow |
| searchByMeaning | the search's Meaning mode with the same query | the same | — |
| openWeeklyReview | Go › Open Weekly Review | `win.weekly-review` when it exists | — |
| openDaftarToml | opens `.daftar.toml` in the editor | the same | the same |

## 12. One page header (wave 1)

### 12.1 The header

Every work page has the same header, at its top, over the full width of the page's content column:

```text
┌─────────────────────────────────────────────────────────────────────────┐
│ Title                                         [view switch] [filters…]  │
│ one-line summary                                                        │
└─────────────────────────────────────────────────────────────────────────┘
```

- **Title**: the place's name as the sidebar and the command table name it, in the primary label colour, never a gradient. macOS `.title2.bold()`; Linux the `title-2` class; Android the top app bar's title (`MediumFlexibleTopAppBar`, `headlineSmall`).
- **Summary**: one line under the title in the secondary colour that says what the counts are (§12.3). macOS `.callout` `.secondary`; Linux `dim-label`; Android the top app bar's `subtitle`. It never wraps on the desktop: it is cut with an ellipsis, and its whole text is its tooltip. In wave 2 a focus adds its chip at the end of the line (§6.4).
- **Controls at the right**, in this order from left to right: the view switch (a segmented control), then the filters (a note menu, the Closed toggle, the filter field). macOS a segmented `Picker` and `Menu`s in the header row; Linux an `adw::ToggleGroup` (§15) and `gtk::MenuButton`s; Android the top app bar's `actions` for menus and toggles, and the view switch as a `SingleChoiceSegmentedButtonRow` right under the bar.
- **Narrow**: when the controls do not fit beside the title, they move to a row under the summary, aligned to the start (macOS `ViewThatFits`; Linux the header is an `adw::WrapBox` with the title block and the controls block as children; Android always under the bar).
- **One title on screen.** On Linux the window's title widget over a work page shows the vault's name, not the place's again (today `set_titles(&tab, "Board", "")` with the board's own "Board" under it); the tab's label keeps the place's name. macOS keeps the window title as the place's name and the header title is the same word, since the toolbar title is the system's; this is the one allowed repeat.
- **No icon before the title** on the desktop (Linux's board and Epics icon goes); the sidebar row carries the icon.
- The header scrolls away with the page on Android (`exitUntilCollapsedScrollBehavior`) and stays on the desktop.
- The long sentences under the Ready and Waiting titles today ("open, not on hold, not blocked, and not scheduled later") move to the title's tooltip (desktop) and the empty state; the header says counts only.

### 12.2 The pages

| Page | Title | View switch | Filters |
| --- | --- | --- | --- |
| Inbox (wave 2) | Inbox | — | Open Scratchpad |
| Today | Today | — | — |
| Upcoming | Upcoming | — | — |
| Ready | Ready | — (wave 3 makes Ready, Waiting, Board and Epics one switch) | filter field |
| Waiting | Waiting | — | filter field |
| Board | Board | Status · Day · File | note menu ("All Notes"), Closed (every done and cancelled task, not only the last two weeks'), filter field |
| Epics | Epics | — | Closed |
| Job Search | Job Search | — | Channels (a popover), Closed |
| Weekly Review | Weekly Review | — | the week (previous and next) |
| Review Cards | Review Cards | — | — |
| Review (wave 2) | Review | — | — |
| Updates (wave 2) | Updates | — | Mark All as Read |

On Android the Tasks segments of §4.3 are the view switch of Ready, Waiting, Board and Epics already in wave 2.

### 12.3 The summaries

A summary is parts joined by ` · `, each part a count and its noun, the noun singular for 1 (`Spoken.count` on macOS, the same rule in the others). A part whose count is 0 is left out, except the first part, which is always there. The words come from a pure function per app, `PageHeader.summary(page, facts)`, next to `EmptyStates`:

| Page | Summary | Example |
| --- | --- | --- |
| Inbox | `<n> items` · `oldest <day>` | `4 items · oldest Mon 23 Nov` |
| Today | `<date>` · `<n> meetings` · `<n> overdue` · `<n> due` · `free <length>` (§7.4) | `Tuesday 1 December · 3 meetings · 2 overdue · 4 due · free 3h 30m` |
| Upcoming | `<n> tasks in 7 days` | `9 tasks in 7 days` |
| Ready | `<n> tasks to do now` · `in <n> notes` | `12 tasks to do now · in 4 notes` |
| Waiting | `<n> tasks waiting` · `on <n> people` | `5 tasks waiting · on 3 people` (the groups other than **Someone** are the people) |
| Board | `<n> open` · `<n> closed in 14 days` (or `<n> closed` with Closed on) · `in <note>` when one note is chosen | `31 open · 6 closed in 14 days` |
| Epics | `<n> open` · `<n> closed` | `4 open · 9 closed` |
| Job Search | `<n> going` · `<n> closed` · `<n> booked in 14 days` | `3 going · 71 closed · 1 booked in 14 days` |
| Weekly Review | `<from> to <to>` · `<n> done` · `<n> cancelled` · `<n> overdue` | `23 Nov to 29 Nov · 18 done · 2 cancelled · 3 overdue` |
| Review Cards | `<n> due` · `<n> in the vault` | `7 due · 212 in the vault`; during a session `3 of 7` replaces it |
| Review | `<n> cards due` · `<n> done this week` | `7 cards due · 18 done this week` |
| Updates | `<n> notes changed since you read them` | `6 notes changed since you read them` |

## 13. Undo (wave 2)

### 13.1 What can be undone

A change made **outside an editor** that writes the vault happens at once, with no question, and a toast says what it did and offers **Undo**. The same edits, on every app where the app can do them:

| Action | Where | Kept as | Toast says | Edit › Undo names it |
| --- | --- | --- | --- | --- |
| Tick (a task's box, `x` on a row) | every task row, the reader's task, a query's result | lines | `Completed: <task>` · `Reopened: <task>` | Complete Task · Reopen Task |
| Status change (a picker, a menu, a cancel with a reason, waiting with who) | the same | lines | `Cancelled: <task>` · `<status name>: <task>` (`In Progress: …`, `Waiting: …`) | Cancel Task · Change Status |
| Postpone, Move to Today | task rows, `p`, `T`, the board's menu | lines | `Postponed to <day>: <task>` | Postpone Task |
| Board drop | the board | lines | the status's words above, or `Moved to <day>: <task>`, `No date: <task>` | Move Task |
| The task form, saved | the task form | lines | `Changed: <task>` | Edit Task |
| New task | New Task, quick add | lines | `Added the task to <note>.` | Add Task |
| Sort Tasks | a note's menu | lines | `Sorted the tasks of <note>.` | Sort Tasks |
| Epic status move | the Epics board, its Move to menu | lines | `Moved <epic> to <Status>.` | Move Epic |
| Job stage move | the Job Search board (macOS) | lines | `Moved <company> to <Stage>.` | Move Application |
| Move a note or a folder | drag in the tree, Move Note To… | a move | `Moved <name> to <folder>.` and, when links followed, ` <n> notes' links follow.` | Move Note · Move Folder |
| Rename a note or a folder | F2, Rename Note… | a move | `Renamed <old> to <new>.` | Rename Note · Rename Folder |
| Trash a single note | the tree's menu, Move Note to Trash… | a trash | `Moved <name> to the Trash.` | Move to Trash |

`<task>` is the task's plain text cut to 48 characters with `…` (`EditUndo.longest`); `<day>` the relative day (`tomorrow`, `Wed`, `Fri 4 Dec`); `<Status>` and `<Stage>` the column's title. The words of the first seven rows are the Mac's today (`EditUndo.label`) and do not change. The Mac's Job Search and Epics moves have no receipt today (`ownEdit` is called without a `what`); they get the new `EditUndo.What` cases `epicMove` and `jobMove`.

Not undone from a toast (they keep what they do today): typing in an editor (the editor's own undo), a setting (its control shows it), a sync, a tag rename across notes, Replace in Vault, a heading rename or a section move, a folder sent to the Trash (it keeps its confirmation, §13.6). A capture says `Captured to <note>.` with no Undo.

Android has no move, rename or trash of notes; it undoes the task rows and the epic move.

### 13.2 The receipt of a line edit

Every row "lines" is one receipt, the Mac's `EditUndo` ported by name to `daftar-core` (`edit_undo.rs`, `EditUndo::receipt`, `EditUndo::reverted`) and to `core/markdown` (`EditUndo.kt`):

- **`receipt(path, old, new, what)`**: the one run of lines that differs between the file before the write (`old`) and after it (`new`), found from the lines they share at the start and at the end; `line` is the first changed line (from 0), `before` and `after` the lines as they were and became, each with the `\r` it had. An edit that only took lines away keeps the line above it (else the one under it) in both, so the receipt always has a line to find its place by. Nil when nothing changed.
- **`reverted(text, receipt)`**: the text with `after` at `line` replaced by `before`; refused (`TextMoved`) unless the lines at `line .. line + after.count` are exactly `after`. **This is the moved-line guard**: a line edited since, a line added or removed above it, or the task opened again by hand all refuse. A change elsewhere in the note, under the receipt's lines, is kept.
- **Bytes**: an undo writes back bytes the file had; it does not write a task through the task writer again, so a format that the writer would normalise stays as it was.
- The receipt is made by the store's one write path (macOS `VaultStore.ownEdit`; Linux a `VaultStore::write_undoable` beside `write`, which `toggle_task`, `move_task`, `edit_task`, `add_task`, `sort_tasks`, `move_epic`, the status and postpone actions call; Android `VaultWriteRepository.apply` returning the old and new texts of the local write).

### 13.3 The receipt of a move or a trash (desktop)

- **A move or a rename** keeps: the map of moves (`VaultMoves::plan`, old path to new path, one for a note, many for a folder), and for every note whose links the move rewrote (`VaultMoves::perform`'s touched set) its text before and after. Undo, after the editors save:
    1. refuses with nothing written when any moved file is not at its new path, any old path is taken, or any touched note's text on disk is not exactly its after-text;
    2. moves each file back by a plain rename (no link rewriting), then writes each touched note's before-text, through the ordinary write (so a read-only clone refuses at the first step);
    3. makes the bookmarks, the Iconic icons and the reading places follow the reverse map, as a move does (`bookmarks.follow`, `Iconic::moving`, `places.moved`), and every window and tab follows the files back.
- **A trash of one note** keeps the note's bytes, its path, its bookmark entry and its Iconic entry, read before the trash. Undo writes the bytes back at the path with `create_new` (refused when a file is there again), puts the bookmark and the icon entry back, and then removes the app's copy from the system Trash when it can find it: macOS moves it back from the URL `trashItem(at:resultingItemURL:)` returns instead of writing the bytes; Linux looks in `trash:///` for the item whose `trash::orig-path` is the file and whose `trash::deletion-date` is the trash's own, and deletes that copy after the write succeeded (a copy it cannot find stays in the Trash, which is harmless).
- A note larger than 16 MB is trashed with the confirmation of §13.6 and no Undo, so the bytes kept in memory stay small.

### 13.4 The toast

| | macOS | Linux | Android |
| --- | --- | --- | --- |
| Where | the notice banner over the bottom of the window (`NoticeBanner`, glass capsule) | the window's `adw::ToastOverlay` | the screen's `SnackbarHost` |
| Undo button | **Undo**, `.glassProminent` | `adw::Toast::button_label("_Undo")`, its `connect_button_clicked` | `actionLabel = Undo` |
| Keyboard | ⌘Z outside an editor (`UndoMenu`), named in Edit › Undo | Ctrl+Z when the focus is not in an editor or a text field (a `win.undo-edit` action whose accelerator is set only while no editor has focus) | — |
| How long | `NoticeKind.seconds`: `max(5, 4 + 0.3 × words)` seconds, at least 8 for a toast with Undo or a failure, 20 for one with a choice, never more than 20 | the same function, rounded up to whole seconds, as `Toast::timeout` | the same function, as a delay after which the snackbar (shown `Indefinite`) is dismissed; with TalkBack or Switch Access, `LocalAccessibilityManager.calculateRecommendedTimeoutMillis(ms, containsControls = true, containsText = true)` |
| One at a time | a new notice replaces the shown one | a new Undo toast dismisses the shown Undo toast (`Toast::dismiss`) before it is added, so they do not queue | a new snackbar replaces the shown one (`currentSnackbarData?.dismiss()`) |

⌘Z and Ctrl+Z are the system's Undo keys (`reserved` in the table), not rows of the table: outside an editor they take back the newest receipt.

- **Undo takes back the newest edit**, the one the toast names. Each app keeps the last **30** receipts, newest last; Undo (the button or the key) takes the last, and the one before it becomes the last. Leaving or switching the vault empties the list. The menu bar's tick on macOS keeps its 20-second line (`MenuBarUndo`).
- **After an Undo** the toast says `Undid <Edit › Undo name>` (`Undid Complete Task`) with no button, kind info.
- **When the guard refuses**, nothing is written, the receipts of that note are dropped (what was written before it in the same note was written under it), and the toast says, as a failure:
    - lines: `<note> changed since; nothing was undone.`
    - a note that is gone: `<note> is not there any more; nothing was undone.`
    - unreadable: `<note> could not be read; nothing was undone.`
    - a move: `<name> could not go back: <path> is taken; nothing was undone.` or `<note> changed since; nothing was undone.` naming the first touched note that changed
    - a trash: `<path> is there again; nothing was undone.`
- **A sync between the edit and the Undo** is the usual case of a refusal: a pull that changed the note's lines, or added lines above the receipt, refuses; a pull that changed other lines further down keeps the Undo working. The app never pulls, merges or asks: it says so and stops.
- **The editors save first**, as for every write (macOS `afterEditors`; Linux `save_editors`), and the file is read again at the Undo.
- An Undo is an ordinary write: the index reads the note again, the app's own change does not make the note "updated since you read", and the sync hears of it (on the desktop it is committed with the next sync; on Android it is its own commit, §13.5).

### 13.5 Android: queued edits

Android writes the local file at once and queues the edit as an intent (`PendingEditEntity`: the anchor to find, the text to write), which reaches the repository at once when online, else at the next sync.

- A new `EditKind.UNDO_LINES`: the anchor is the receipt's `line` and its `after` lines (each line after a `PART`), the text its `before` lines. Applied locally with `EditUndo.reverted`; queued and re-applied to the repository's file with the same guard when it is sent, where a refusal is a failed edit in the journal, named as the others (`<note> changed since; nothing was undone.`).
- **When the edit to undo is still in the queue** (offline, not sent), Undo deletes that queued edit (`pending.delete`) and writes the local file back; nothing is sent, so no commit is made.
- The commit of a sent Undo is `docs(tasks): undo "<task>"` for a task, `docs: undo move of <epic>` for an epic.
- `Rescheduling.Undo` (a postpone undone by moving the dates back) is replaced by the line receipt, so a postpone's Undo writes the old line's bytes, as on the desktop.

### 13.6 The Trash without a question

- **A single note** goes to the Trash at once from the tree's menu, Move Note to Trash… and the Delete key in the tree, with the Undo toast of §13.4. The Linux `AlertDialog` ("Move “x” to the Trash?") and the macOS `FileActionSheet.delete` sheet are not shown for it. The command keeps its `…` in the table, since a folder or several items still ask.
- When links point to it, the toast adds ` <n> notes link here; their links show as missing.` (the words the dialog has today) and stays the 8 seconds or more its words need.
- **A folder, several items at once, or a file over 16 MB** keep the confirmation as it is today, and have no Undo.
- A read-only vault refuses before anything happens, as today (`VaultEdits::writable`).

## 14. Settings by group, with search (wave 2)

### 14.1 One table

The settings are one table in each app, the Mac's `SettingsPanes.rows` grown by one column: **group**, **page**, **section**, **key**, plus a **title** and **aliases** for search. The window, the search and the tests read the table; a control is placed by its row, never by hand. The template test that exists on macOS (`SettingsPanes.missing`: every key of the template has a row or a `fileOnly` reason) is ported to the other two.

**Two groups**, always in this order, each with its pages:

| Group | What it is | Pages, in order |
| --- | --- | --- |
| **App** | how Daftar looks and behaves on this device | General · Appearance · Reading · Editor · Notifications · Capture · Terminal (desktop) · Privacy |
| **This Vault** | the open vault's own rules, kept in its `.daftar.toml` | Vaults · Sync · Tasks · Calendar · Files · Home · Concepts |

Both groups hold keys a vault may set ([vault-config.md](vault-config.md) §2): the group says what a setting is about, the mark (§14.3) says where its value comes from. A key on the never rows of `vault-config.md` §2 is always under App, marked "This device only".

The pages and their sections (`·` separates sections; `[m]` macOS only, `[l]` Linux only, `[a]` Android only):

| Group | Page | Sections and keys |
| --- | --- | --- |
| App | General | Window: `window.restore_tabs`, `appearance.dock_badge` [m], `appearance.hide_menu_bar` [m], `appearance.spotlight` [m], `android.start_screen` [a] · Keyboard: the shortcuts sheet's button (desktop) · About and storage [a]: the journal, storage, the build |
| App | Appearance | Theme: `appearance.theme`, `appearance.dark_palette`, `appearance.light_palette` · Text: `appearance.font`, `appearance.code_font`, `appearance.text_size`, line spacing [a], `appearance.text_width`, `appearance.block_width`, `appearance.reading_line`, `appearance.reading_caret`, Persian font [a] · Widgets [a]: widget background |
| App | Reading | Notes: `appearance.fold_sections`, `appearance.section_bar`, `appearance.link_preview`, `appearance.remote_images`, hide done [a], hold to define [a], stylus [a], keep screen on [a], tap for full screen [a] · Export as PDF: `export.contents`, `export.landscape` |
| App | Editor | Writing: `editor.live_preview`, `editor.format_bar`, `editor.slash_menu`, `editor.properties_form`, `editor.spell_check`, `editor.format_on_save` · Modes: `editor.typewriter`, `editor.focus` · Neovim (desktop): `editor.vim_mode`, `editor.nvim`, `editor.nvim_config`, `editor.neovide` [l], cursor keys [m] |
| App | Notifications | Meetings: `notifications.meetings`, `notifications.meeting_lead` · Tasks: `notifications.digest`, `notifications.digest_time` · Rules: the `[notifications.rules.*]` of the vault, listed |
| App | Capture | Capture: `capture.hotkey` [m], `capture.target`, `capture.heading` · Scratchpad: `scratchpad.note` (`scratchpad.folder` [l]) |
| App | Terminal | Terminal: `terminal.shell`, `terminal.font_size` (desktop) |
| App | Privacy | Lock [a]: app lock, recent apps · WakaTime (desktop): `wakatime.enabled`, `wakatime.cli` |
| This Vault | Vaults | Vaults: `vault`, `vaults` (desktop), the repositories [a] · This clone: read-only, the address (`Vault · Git` on Linux) · Settings from the vault: `vault_settings` |
| This Vault | Sync | Sync: `git.sync_interval`, `git.pull_on_launch`, `android.git.sync_interval` [a], transport [a] · Author: `git.name`, `git.email`, the app's own author [a] |
| This Vault | Tasks | Tasks: `tasks.default_scheduled`, statuses (`[tasks.statuses.*]`, listed) · Today: `today.layout` (§2.7) · Areas: `[areas.*]` (listed, §2.1) · Work: `work.*` (listed) · Digest: `notifications.digest_filter` (listed) · Job search: `jobs.waiting`, `jobs.closed` (listed) |
| This Vault | Calendar | Days: `appearance.persian_calendar`, `calendar.place`, `calendar.working_day` · Phone calendars [a]: the calendars chosen and the week notes |
| This Vault | Files | Files: `files.hidden`, `files.show_hidden`, `files.attachments`, `files.ignore`, folder order [a] · Notes: `daily.*`, `templates.*`, `[folders."<folder>"]` (listed) · Search by meaning (desktop): `meaning.search`, `meaning.refresh_minutes` |
| This Vault | Home | Home page: `home.image`, `home.greeting`, `home.clock`, `home.show_*` · Tabs: `home.new_tab` · Sidebar: `sidebar.hidden` (a switch per place and area, §2.6), `sidebar.tags_folded` |
| This Vault | Concepts | Concepts: `okf.actor` (marked "This device only") |

"Listed" is a key the window has no control for (the Mac's `fileOnly` and the rule sections): its row shows the value as the file writes it, read-only, with **Open .daftar.toml**, which opens the file in the app's editor at that key's line.

**Every section has a title**, on every app (today 7 of 25 on macOS). A page with one section still titles it.

### 14.2 The window

| | macOS | Linux | Android |
| --- | --- | --- | --- |
| Frame | a Settings window with a `NavigationSplitView`: the sidebar lists the two groups as sections ("App", "This Vault"), each page a row with its symbol; the detail is the page's `Form` with `.formStyle(.grouped)`, a `Section` per section | `adw::PreferencesDialog` with one `adw::PreferencesPage` per page (its `icon_name` and title), in the table's order, App's pages first; each section an `adw::PreferencesGroup` with its title; the This Vault pages' first group has the header of this section | `SettingsHomeScreen` lists the pages under two headers, "App" and "This Vault", each page a `ListItem` with its icon and a one-line summary; a page is its own screen with a `ListItem` group per section |
| The This Vault header | the first line of each This Vault page | the description of its first group | the top of each This Vault screen |
| Search | `.searchable` on the sidebar | the app's own search page (§14.4) | a search bar at the top of `SettingsHomeScreen` |
| Opened from | Daftar › Settings… ⌘, and the sidebar's footer | the primary menu, Ctrl+, | the gear on Home and the drawer's footer |

**The This Vault header** says, in one line: `Kept in <vault name>/.daftar.toml and shared with your other devices at the next sync.` followed by **Open .daftar.toml** (an `adw::ButtonRow` on Linux). In a read-only clone: `Read from <vault name>/.daftar.toml; this clone does not write it.` In a vault with no `.daftar.toml` that can be written: `<vault name> has no .daftar.toml yet; the first change makes it.`

### 14.3 The marks

The marks of [vault-config.md](vault-config.md) §4 and §5 stay, as the row's subtitle (macOS a caption under the control, Linux the row's subtitle as `from_vault` writes it, Android the `ListItem`'s supporting text), and one is added:

| Mark | When |
| --- | --- |
| `From the vault` | the vault's `.daftar.toml` (its shared section or this platform's table) sets the key; the control works and writes the vault, as today |
| `Kept on this device` | the key is in `vault_settings`' declined list |
| `This device only` (new) | the key is on the never rows of `vault-config.md` §2, or is the device's only (`vault`, `vaults`, `vault_settings`, `okf.actor`): it never goes to the vault |
| — | the key's value is the device's or the default, and a change would go to the vault: no mark |

### 14.4 Search

- **What it matches**: every word of the query, case-insensitive and with accents and Persian letter forms folded as the vault search folds them (`text::slugs::fold` and its ports), must be found in the row's title, its section's title, its page's title, its key (`git.sync_interval`, with `.` and `_` also read as spaces) or its aliases.
- **Aliases** are a short list per row in the table, for the words a person may use for it: `appearance.theme` has `dark mode`, `light`, `colour`; `appearance.text_size` has `font size`, `zoom`; `git.sync_interval` has `commit`, `push`, `pull`, `automatic`; `files.hidden` has `ignore`, `exclude`; `notifications.digest` has `morning`, `summary`; `calendar.working_day` has `hours`, `work time`; `scratchpad.note` has `inbox`; `sidebar.hidden` has `hide`, `places`; `today.layout` has `full today`, `sections`.
- **What it shows**: the matching rows, in the table's order, each with its place under its title as `Page › Section` (`Sync › Sync`), and its control live; macOS and Android in a results list in place of the page, Linux in its own search page.
- **No match**: the empty state of §11.2 (Settings search).
- **Choosing a result** opens its page, scrolls to the row and marks it for 2 seconds (macOS a highlight ring, Linux `grab_focus` on the row, Android a brief `secondaryContainer` background).

Linux: `adw::PreferencesDialog`'s own search matches a row's title (and an `adw::ActionRow`'s subtitle); a key and the aliases are not searched by it. Linux therefore sets the dialog's `search_enabled` off and builds its search page from the table's `find`, opened by Ctrl+F in the dialog, so the three apps give the same results for the same query.

### 14.5 What moves where

**macOS** (`SettingsPanes.swift`, `SettingsViews.swift`):

| Today | Becomes |
| --- | --- |
| 10 tabs in a `TabView` | a sidebar window, groups App and This Vault |
| General › Appearance | App › Appearance › Theme |
| General › App | App › General › Window |
| General › Calendar | This Vault › Calendar › Days |
| Reading › Text | App › Appearance › Text |
| Reading › Notes, Export as PDF | App › Reading |
| Editor (Writing, Modes, Neovim) | App › Editor, sections kept |
| Files & Search › Hidden files | This Vault › Files › Files |
| Files & Search › Search by meaning | This Vault › Files › Search by meaning |
| Files & Search › WakaTime | App › Privacy › WakaTime |
| Vault › Vaults, From the vault | This Vault › Vaults |
| Vault › Concepts | This Vault › Concepts |
| Git › Sync | This Vault › Sync |
| Notifications, Capture, Terminal | App › the same |
| Home › Home page, Tabs | This Vault › Home |
| `fileOnly` keys (no control) | listed rows in This Vault › Tasks and Calendar |

**Linux** (`preferences.rs`):

| Today (one page) | Becomes |
| --- | --- |
| Appearance group | App › Appearance (theme, text) and App › Reading (fold, section bar, link preview, pictures from the web); Persian calendar and Holidays to This Vault › Calendar |
| Git group | This Vault › Sync |
| The settings file group | the This Vault header and **Open .daftar.toml**; `config.toml`'s path under App › General as a row "This device's settings" |
| Files | This Vault › Files, the hidden files as an editable list (one `adw::EntryRow` per name with a remove button, and an add row) instead of one comma-separated field |
| Editor | App › Editor |
| Notifications | App › Notifications |
| Quick Capture | App › Capture |
| WakaTime | App › Privacy |
| Home | This Vault › Home |
| Vault, Vault · Git | This Vault › Vaults |

The digest time becomes a time picker (two `adw::SpinRow`s for hours and minutes in a row's popover) and the fonts a `gtk::FontDialogButton`.

**Android** (`feature/sync/*Section.kt`):

| Today | Becomes |
| --- | --- |
| Reading › size, line spacing, line width, theme, soft dark, Persian font, widget background | App › Appearance |
| Reading › hide done, hold to define, stylus, remote images, keep screen on, tap full screen, fold sections | App › Reading |
| Reading › open on | App › General |
| Reading › folder order, hide agent files, show hidden files | This Vault › Files |
| Writing › author | This Vault › Sync › Author |
| Writing › capture target | App › Capture |
| Vaults | This Vault › Vaults |
| Sync | This Vault › Sync |
| Calendar | This Vault › Calendar |
| Notifications | App › Notifications |
| Privacy | App › Privacy |
| Advanced | App › General › About and storage |

The Android README's "Settings › Appearance › Widget background" then names a real place, and stays.

## 15. Linux on libadwaita 1.7 (wave 1)

`crates/daftar/Cargo.toml` raises `adw = { version = "0.9.2", package = "libadwaita", features = ["v1_5"] }` to `features = ["v1_7"]`. The crate 0.9.2 already has the 1.6 and 1.7 bindings behind those features. What this spec uses from them:

| Since | Widget | Used for |
| --- | --- | --- |
| 1.7 | `adw::ToggleGroup` / `adw::Toggle` | the page header's view switch (§12.1: the Board's Status · Day · File, replacing three linked `gtk::ToggleButton`s) and the Closed toggles |
| 1.7 | `adw::WrapBox` | the page header's narrow layout (§12.1), and Today's chips (§7.4) |
| 1.7 | `adw::InlineViewSwitcher` | not used before wave 3's one Tasks place |
| 1.6 | `adw::Spinner` | loading states (the index, search by meaning) in place of `gtk::Spinner` |
| 1.6 | `adw::ButtonRow` | **Open .daftar.toml** and other actions in Settings (§14) |
| 1.5 and before | `adw::SplitButton`, `adw::StatusPage`, `adw::Toast` with a button, `adw::AboutDialog` | the New button (§10.2), the empty state (§11), Undo (§13), About (§9.2) |

- The runtime floor becomes libadwaita 1.7 (GNOME 48). Arch (the CI image and the AUR's `daftar-bin`) ships newer. `packaging/aur/daftar-bin/PKGBUILD` writes `depends=(… 'libadwaita>=1.7' …)` so an older system refuses to install rather than fail at launch; the README's build line names the floor, and says that Ubuntu 24.04 LTS (libadwaita 1.5) is no longer supported.
- `adw::ShortcutsDialog` (1.8) and `adw::Sidebar` (1.9) wait for wave 3.

## 16. `daftar-cli`, queries and the MCP server

### 16.1 `daftar-cli`

- **`daftar-cli tasks --upcoming`** (wave 1): the list of §5 (the days only), `--json` one record each with `group` set to the day (`2026-12-02`). A test in `daftar-core` checks the rule once for Linux and the CLI. `daftar-cli agenda` and the MCP's `vault_brief` keep their own output.
- **`daftar-cli areas`** (wave 2) lists the areas by order: id, name, open tasks (§3.2), Do today count (§7.2), notes, then a `No area` line with its counts; `--json` gives one record each with `id`, `name`, `tasks`, `folders`, `jobs`, `open`, `do_today`, `notes`.
- **`daftar-cli tasks --area <id or name>`** (wave 2) keeps the tasks of that area; `--area none` keeps No area's. It combines with every other filter (`--ready`, `--waiting`, `--upcoming`, `--due`, `--path`, `--epic`). An unknown area fails with `no area "nope": hatchup, avee, baly, rahacloud, bitbarg, snapp, jobs, personal, none` (exit 2). `--json` adds `area` (the id, or `null`) to each record whatever the filter.
- `daftar-cli search --area`, `daftar-cli epics --area` and `daftar-cli agenda --area` narrow the same way.
- `daftar-cli doctor` names a bad area id, an area with nothing in it, a path or folder that does not exist, and a task note two areas list (§2.1, §2.2).

### 16.2 Queries (wave 2)

Added to each app's TasksQuery, case-insensitive like the rest:

| Line | Matches |
| --- | --- |
| `area is <id or name>` / `area is not <id or name>` | the task's area (§2.3); `none` is No area |
| `group by area` | the area's name, by the areas' order, `No area` last |

Expressions: `task.area` (the id, or null). The Board's Display menu groups by area with it. Like the work-items filters, this is Daftar's syntax; Obsidian's Tasks plugin does not read it.

### 16.3 The MCP server (wave 2)

- `tasks`, `query_tasks` (through the filter above), `ready_tasks`, `waiting_tasks`, `search`, `semantic_search`, `epics` and `vault_brief` take an optional `area` (id or name, or `none`). An unknown area is refused with the CLI's message.
- A new read-only tool, `areas {}`, returns what `daftar-cli areas --json` prints.
- The write tools take no `area`: a task is written where it is.

## 17. Tests every app must have

Ported by name in each app (camelCase in Swift and Kotlin, snake case in Rust), with these inputs and results. Today is 2026-12-01, a Tuesday, and the zone is Europe/Madrid unless a test says otherwise; the statuses are the defaults plus `[tasks.statuses.waiting]` of [work-items.md](work-items.md) §2.2. A test of a wave 2 part is added in wave 2. Tests 26 to 34 read the command table from the app's own copy.

### 17.1 Areas and the focus (wave 2)

1. `areasAreReadFromTheSettings`: `[areas.hatchup]` with `name = "HatchUp"`, `tasks = ["Tasks/HatchUp.md"]`, `folders = ["/Companies/Hatchup/"]`, `color = "teal"`, `order = 2`, and `[areas.jobs]` with `jobs = true`, `order = 1` give two areas, `jobs` first; the folder is `Companies/Hatchup`; the colour is `grey`. `[areas."Avee Health"]` (a bad id), `[areas.empty]` with only `name`, and `folders = [""]` alone give no area. No `[areas]` gives none. `[areas.bitbarg]` with `tasks = ["Tasks/Nope.md"]` (no such note) is an area with 0 open tasks: it has its row and its focus command, and `doctor` names the missing note. `[macos.areas.x]` with `tasks = ["Tasks/X.md"]` gives no area.
2. `aNoteBelongsToItsTaskFileThenItsFolder`: with the areas of §2.4, `Tasks/HatchUp.md` and `Companies/Hatchup/Bayat Staff Panel.md` are `hatchup`; `tasks/snapp!.md` is `snapp`; `Companies/HatchupX/a.md`, `Tasks/Teaching.md` and `Tasks/Elaheh Interviews.md` are none; `Tasks/Loans.md` is `personal`.
3. `theJobSearchTakesApplicationsAndTheirFolders`: `Companies/Langfuse/Langfuse.md` with `job_stage: rejected` and `Companies/Langfuse/Interview Preparation.md` are `jobs`; `Companies/Acme.md` with `job_stage: applied` is `jobs` and `Companies/Other.md` is none; `Companies/Snapp/Snapp.md` with `job_stage: applied` is `snapp` (the folder wins).
4. `theMostSpecificFolderWins`: area `a` with `folders = ["Companies"]` and `b` with `folders = ["Companies/Snapp"]`: `Companies/Snapp/x.md` is `b`, `Companies/Baly/x.md` is `a`; with `a.tasks = ["Companies/Snapp/Tasks.md"]`, that note is `a`. Two areas listing `Tasks/X.md` give it to the first by order, and `doctor` names both.
5. `aTaskIsInItsNotesArea`: `- [ ] T [epic:: [[Personal Epic]]]` in `Tasks/HatchUp.md` is `hatchup` though the epic note is in `Personal/`; the epic is `personal`'s.
6. `theFocusNarrowsTasks`: tasks in `Tasks/HatchUp.md`, `Tasks/Personal.md` and `Tasks/Teaching.md`: focus `hatchup` keeps the first, `none` the third, no focus all three; Ready and Waiting narrow the same.
7. `aForgottenAreaClearsTheFocus`: a stored focus `bayat` with the areas of §2.4 is no focus; with no `[areas]`, a stored `hatchup` is no focus, and the focus commands and the Areas section are absent.
8. `theFocusIsKeptPerWindow`: on the desktop, the focus of a window is written to the state file a second after it changes, a second window opened from it starts with it, and neither changes `.daftar.toml`; on Android, the focus survives the view model being made again and is kept per vault id.

### 17.2 The places

9. `thePlacesAreInTheirOrder` (wave 2): the sidebar's (macOS, Linux) or the drawer's (Android) ids are `inbox, today, upcoming, tasks, job-search, review`, then the areas in the areas' order and `area:none`, then `bookmarks, updates, files, tags` (Linux without `job-search` and `review` until built). Android's bar (wave 1) is `home, tasks, notes, calendar, search`, and Settings is on Home's top bar (and, wave 2, in the drawer), not in the bar.
10. `eachPlaceCountsWhatItsRowSays` (wave 2), the inbox note:

    ```markdown
    ## 2026-11-30

    - Call the bank
        - about the card
    - Book the dentist

    A loose paragraph.

    ## 2026-12-01
    ```

    and `Tasks/HatchUp.md`:

    ```markdown
    - [ ] a 📅 2026-11-30
    - [ ] b ⏳ 2026-11-28
    - [ ] c 📅 2026-12-01
    - [ ] d ⏳ 2026-12-01 📅 2026-12-05
    - [/] e
    - [w] f [waiting:: Arian]
    - [x] g ✅ 2026-11-29
    ```

    → Inbox 3 (the bank with its sub-item, the dentist, the paragraph); Today 2 (a overdue, c due; d is not due today, as its 📅 wins); Tasks 5 (Ready by work-items §6: a, b, c, d, e; f is on hold); the area `hatchup` (`tasks = ["Tasks/HatchUp.md"]`) 6 (a to f); Review 0 cards and a dot when `Reviews/2026-11-21 to 2026-11-27.md` is missing, no dot when it is there. Job Search, with `Companies/A/A.md` at `job_stage: applied`, `Companies/B/B.md` at `screening` and `Companies/C/C.md` at `rejected`, is 1; with `jobs.waiting = ["applied", "screening"]` it is 0.
11. `theFocusNarrowsTheWorkCounts` (wave 2): with the fixture of 10 plus `Tasks/Baly.md` holding `- [ ] z 📅 2026-12-01`, Today is 3 with no focus and 2 with focus on `hatchup`; the `baly` row (`tasks = ["Tasks/Baly.md"]`) still counts 1; Inbox is 3 either way.
12. `aHiddenRowStaysHiddenAndAnEmptySectionGoes` (wave 2): `[sidebar] hidden = ["upcoming", "nope"]` → Now is Inbox, Today; `nope` is ignored; `hidden = ["bookmarks", "updates", "files", "tags"]` → no Notes section; `hidden = ["area:baly"]` → no Baly row, and `Focus on Baly` is still in the palette; `tags_folded` missing → Tags folded.
13. `daftarLinksOpenEveryPlace`: `daftar://open?path=` with each id of §3.7 opens its place, or, for a place the app has not built, Today with the notice naming the app; `jobs` opens Job Search and `drill` Review Cards; `path=nope` opens nothing and says `No place is called “nope”.`
14. `theInboxListsItsItemsAndOpensTheNote` (wave 2): on the inbox note of 10, the page lists `Call the bank about the card`, `Book the dentist` and `A loose paragraph.` under `2026-11-30`; activating the second opens the inbox note at line 4 (from 0); nothing is written.

### 17.3 Upcoming (wave 1)

15. `upcomingIsTheNextSevenDays`:

    ```markdown
    - [ ] a 📅 2026-11-30
    - [ ] b ⏳ 2026-11-28
    - [ ] c ⏳ 2026-11-25 📅 2026-12-04
    - [ ] d 📅 2026-12-01
    - [ ] e ⏳ 2026-12-02
    - [ ] f 📅 2026-12-08
    - [ ] g 📅 2026-12-09
    - [x] h 📅 2026-12-03 ✅ 2026-11-30
    - [w] i ⏳ 2026-12-03 [waiting:: Arian]
    - [ ] j 🛫 2026-12-05
    ```

    → Tomorrow (2026-12-02): e; Thursday, 3 December: i; Friday, 4 December: c; Tuesday, 8 December: f. Not listed: a (overdue, on Today), b (slipped, on Today), d (today), g (the eighth day), h (closed), j (no 📅 or ⏳). Inside a day, `- [ ] p ⏳ 2026-12-02` comes after `- [ ] q 📅 2026-12-02`. The summary is `4 tasks in 7 days`. Linux also: `daftar-cli tasks --upcoming --json` gives the same four with `group` `2026-12-02`, `2026-12-03`, `2026-12-04`, `2026-12-08`.

### 17.4 Today (wave 2)

16. `theShortTodayHasItsPartsInOrder`: with a timeline, 2 overdue, 1 slipped and applications in the vault, `short` is `timeline, doToday, jobs, slippedWaiting, links`; with nothing due it is `timeline, calm, jobs, links`; with no timeline and a `Calendar/` folder, `meetings` stands first; with no application, `jobs` is absent; `full` is macOS 0.32.2's order for the same counts.
17. `doTodayListsEachTaskOnce`: `- [ ] A 📅 2026-11-28`, `- [ ] B ⏳ 2026-12-01`, `- [/] C`, `- [/] D ⏳ 2026-11-25`, `- [ ] E ⏳ 2026-11-27`, `- [w] F [waiting:: Arian] ⏳ 2026-11-20`, `- [ ] G [reason:: visa first] ⏳ 2026-11-26`, `- [ ] H 📅 2026-12-03`, `- [w] I ⏳ 2026-12-10`, `- [ ] J` in `Tasks/Personal.md`: Do today is A (`3d late`), B, D, C; Slipped is E; Waiting is `Arian` → F, `Someone` → G; H, I and J are not on Today. The chips are `2 in progress`, `1 slipped`, `2 waiting`.
18. `theFocusNarrowsToday`: on the tasks of 17 in `Tasks/Personal.md` plus `- [ ] K 📅 2026-12-01` in `Tasks/HatchUp.md`, focus `hatchup` gives Do today K and no Slipped and waiting, and the job part is absent; focus `jobs` shows the job part; the meetings and the free time are the same with and without a focus.
19. `theJobPartSaysWhenNothingIsBooked`: on the fixture of `job_search.rs` with `job_next` in the past only, the part says `Nothing booked`; with one ahead it is that event and `0 more`; with no `job_stage` note it is absent.
20. `theLinksNameTheNewestReview`: `Reviews/2026-11-14 to 2026-11-20.md` and `Reviews/2026-11-21 to 2026-11-27.md` give `Weekly review · 21 to 27 Nov` linked to the second; with no `Reviews/` the chip is absent.
21. `theLayoutIsTheSetting`: `[today] layout = "full"` is full; `"Full"`, `"compact"` and no `[today]` are short.
22. `theHomeCardShowsThreeRows` (Android): with the tasks of 17, the card says `1 overdue · 1 due · 2 in progress` and shows A, B, D; a tick on B writes `- [x] B ⏳ 2026-12-01 ✅ 2026-12-01` and offers Undo.

### 17.5 The page header (wave 1)

23. `theSummaryCountsWhatThePageShows`: on work-items' `readyAndWaiting` fixture → Ready `4 tasks to do now · in 1 note`, Waiting `2 tasks waiting · on 1 person`; Epics with 1 open and 0 closed → `1 open`; Job Search on `job-board.md`'s fixture → its going, closed and booked counts; Upcoming on the fixture of 15 → `4 tasks in 7 days`.
24. `aZeroPartIsLeftOutButTheFirst` and `oneIsSingular`: Ready with no task → `0 tasks to do now`; Board with 3 open and none closed → `3 open`; `1 task to do now`, `1 item`, `1 meeting`.
25. `todaysSummaryNamesTheDay`: 2026-12-01 with 0 meetings, 0 overdue, 2 due → `Tuesday 1 December · 2 due`; with the Persian calendar on, the Jalali date follows in parentheses; with 3 meetings and 3h 30m free from now → `Tuesday 1 December · 3 meetings · 2 due · free 3h 30m`.

The view test of the header is 54.

### 17.6 The command table (wave 1)

26. `theTableIsWellFormed`: every `id` matches `^[a-z]+\.[a-z0-9-]+$`, starts with its group in lower case, and is unique; every title is unique; every `group` is in `groups`; every `android` value is in `android_places`; every platform in `later` has a non-null field; outside the Format group, every title's first word (without `…`) is one of `Go Clear Show Open New Capture Reopen Close Clip Save Forget Sync Pull Resolve Edit Bookmark Rename Move Extract Set Copy Export Share Mark Add Pin Find Search Replace Select Paste Format Fix Translate Read Ask Sort Split Focus Use Check Zoom Merge About Quit`.
27. `noTwoCommandsShareAKeyOnAPlatform`: for macOS, every `mac` key parsed by `KeyCombo.parse` and compared as a combo; for Linux, every `linux` key by `gtk::accelerator_parse` (a letter in either case is the same key); no combo belongs to two commands, `later` and `builtin` rows included. The failure names both ids: `<Ctrl><Shift>h is format.highlight and edit.replace-vault`. Version 1 has 87 macOS keys and 102 Linux keys, all distinct.
28. `noCommandTakesAReservedKey`: no command's key is in its platform's `reserved` list, so none of `<Ctrl><Alt>t`, `<Ctrl><Alt>Left`, `<Ctrl><Alt>Right`, `<Ctrl><Alt>Up` and `<Ctrl><Alt>Down` is any command's key on Linux, and `⌥⌘T` none on macOS; adding `{"key": "⌘L", "why": "test"}` to `reserved.mac` fails on `go.periodic-note`.
29. `everyKeyIsWrittenAsItsMenuWritesIt`: macOS `KeyCombo.parse(k).text == k`; Linux `gtk::accelerator_name(gtk::accelerator_parse(k))` equals `k` up to the letter's case.
30. `theCopyIsTheSpecs` (macOS, Android): the copy is byte for byte `../daftar-linux/docs/specs/commands.json` when that file exists (skipped otherwise), and the file `COMMANDS_JSON` names when it is set (CI).
31. `thePlaceKeysAreTheirNumbers`: `go.inbox`, `go.today`, `go.upcoming`, `go.tasks`, `go.job-search`, `go.review`, `go.waiting`, `go.board`, `go.epics` have `["⌘1"]` to `["⌘9"]` and `["<Ctrl>1"]` to `["<Ctrl>9"]` in that order; no other command has a bare ⌘ or Ctrl with a digit from 1 to 9 (`view.actual-size` keeps ⌘0 and Ctrl+0).
32. `theAppWiresEveryCommandItHas`: the ids the app maps to an action are exactly the ids whose field for the platform is not `null`, minus `later` and `builtin`. macOS: `PaletteCommands` and the menus' `TableCommand(id:)` calls (read from the sources, as `everySymbolOfTheMenusIsThere` reads them); no `.keyboardShortcut(` with a literal key outside `TableCommand`, the Format keys (`FormatCommands`, which take theirs from `FormatCommand.combo`), and a sheet's own buttons: `.cancelAction`, `.defaultAction`, the weekly review sheet's Save ⌘S (a `reserved` key) and the task sheet's Save ⌘↩ (`TaskEditSheet`), which act only while their sheet is up. Linux: `ACTIONS` (id to `win.` or `app.` action) has every id, and after `install_accels(&app)` each action's `accels_for_action` equals the row's `linux` keys. Android: every `android` row has its `command_*` string, equal to the title ignoring case.
33. `theShortcutsSheetListsEveryKeyedCommand` (macOS, Linux): the sheet's rows are the table's rows with a key on that platform, not `later`, in the order of `groups` then the table, with the table's titles (macOS: `titles.mac` where there is one); with a note open and with none, the same rows.
34. `thePaletteFindsByTitleAndAlias` (macOS, Linux): "sync" finds `file.sync`; "pull" finds `file.pull` first and `file.sync` second; "bigger text" finds `view.zoom-in`; "show the graph" finds `note.graph`; "hatchup" finds `Focus on HatchUp` with the areas of §2.4 (wave 2); no two palette rows have the same title; a toggle's title is the same on and off, and its row says "On" or "Off"; a recent id `board` from before the table is read as `go.board`.

### 17.7 Creation (wave 1)

35. `theCurrentFolderIsWhereANewNoteGoes`: the tree's selected folder `Companies/Acme` → New Note in `Companies/Acme`; no selection with `Tasks/Personal.md` open → `Tasks`; nothing → the root (`""`). With `[folders."Companies"]` `template = "Templates/Company.md"`, New Note in `Companies/Acme` starts with that template chosen.
36. `todaysNoteIsNamedByItsPeriod`: a daily periodic setting → `Open Today's Note`, and `Today's Note` in a creation menu; a weekly one → `Open This Week's Note` and `This Week's Note`.
37. `aReadOnlyVaultCreatesNothing`: New Note, New Task, New Folder and Capture are off; Today's Note opens an existing note and is off when the note is missing.
38. `theNewMenuHoldsTheFiveCommands` (Linux): the split button's menu model has New Note, New Task…, New Folder…, Capture…, Today's Note in that order, each with an action that exists on the window or the app.
39. `theFabMenuOpensToFourItems` (Android, Robolectric): the FAB menu on Home opens to Capture, New task, New note, Today's note; New note opens the sheet with the root as the folder; the FAB is absent in a read-only vault with no today's note. Roborazzi shots `fab_menu_open_light` and `fab_menu_open_dark`.

### 17.8 Empty states (wave 1)

40. `everyPlaceHasOneEmptyState`: for each row of §11.2, the function with the facts of that row gives that title, that line (placeholders filled as in the tests below) and that action; the icon is the row's key.
41. `theBoardSaysWhyItIsEmpty` (the Mac's `emptyMessage` cases, by the core function): query `call`, no note, checklists hidden and matching → "No task matches “call”", Show Checklists; query `call`, note `Work` → "In Work. Clear the filter, or look in all notes.", Show All Notes; query `call` → Clear Filter; note `Work`, no query → "No open tasks in Work"; no query, checklists hidden → "No dated tasks"; vault with only closed tasks → "Nothing open", New Task; empty vault → "No tasks", New Task; query `  call  ` is trimmed.
42. `waitingNamesTheVaultsOnHoldSymbol`: with `[tasks.statuses.waiting]` `symbol = "w"`, `type = "ON_HOLD"` → the line starts "Mark a task `[w]`, or add"; with no `ON_HOLD` status → it starts "Add `[waiting:: Name]` to a task".
43. `readySaysWhenTheNextTaskStarts`: tasks `- [w] a`, `- [ ] b ⏳ 2026-12-04`, `- [ ] c ⛔ x1` and `- [ ] d 🆔 x1 🛫 2026-12-02` give an empty Ready (a is on hold, b is scheduled later, c is blocked by d, d starts tomorrow) and the line "No task can be started today. 1 waits on someone. The next starts tomorrow." (`waits` for 1, `wait` for more; the next is the earliest 🛫 or ⏳ after today among open tasks that are not on hold).
44. `todaySaysTheNextDatedTask`: no task due by today; `- [ ] Pay rent 📅 2026-12-03` and `- [ ] File taxes ⏳ 2026-12-10` → "Next: Pay rent Thu 3 Dec." (the relative day as the app writes it), Show Upcoming; no dated task → "No open task has a date."
45. `searchOffersMeaningOrANewNote`: query `  tram pass ` with meaning on → "No results for “tram pass”", Search by Meaning; with meaning off → New Note “tram pass”.
46. `calendarNotSyncedOffersSync`: no `Calendar/2026-W49.md` → "Calendar not synced today", Sync Now; the note present with no meeting today → no empty state; the note last changed 2026-11-30 → no empty state, and the part's header gives "Written yesterday".
47. `aReadOnlyVaultOffersNoWrite`: with the vault read-only, Board "No tasks", Epics "No epics", Upcoming "Nothing coming up" and Inbox "Inbox zero" have no action; "Calendar not synced today" keeps Sync Now.
48. `theFocusSaysWhatItHides` (wave 2): Ready empty under the focus `hatchup` while `Tasks/Personal.md` has a ready task → "Nothing in HatchUp", "The focus shows HatchUp only.", Clear Focus; with no ready task anywhere → "All clear".

### 17.9 Undo (wave 2)

The Mac's `EditUndoTests` and `EditUndoStoreTests`, ported by name, on its fixture (`today` 2026-10-26, note `# Work\n\n- [ ] Book the train 📅 2026-10-26\n- [ ] Water the plants 🔁 every week 📅 2026-10-26\n- [/] Write the report\n\nThe end.\n`):

49. `aTickIsTakenBackToTheSameBytes`: ticking line 2 → receipt line 2, before `- [ ] Book the train 📅 2026-10-26`, after `- [x] Book the train 📅 2026-10-26 ✅ 2026-10-26`, said `Completed: Book the train`, action `Complete Task`; reverted gives the note back byte for byte.
50. The receipt's cases, each a test of its own name: `aRepeatingTaskThatBecameTwoLinesIsOneAgain` (ticking line 3 → before 1 line, after 2, `Completed: Water the plants`, reverted gives the note); `nothingChangedIsNoReceipt`; `aNoteWithCarriageReturnsKeepsThem` (the note with `\r\n` keeps `\r` on every `after` line and reverts to the same bytes); `aLineEditedInBetweenIsRefused` ("Book the train" edited to "Book the night train" after the tick → `TextMoved`; the original note, the task opened by hand → `TextMoved`; `""` → `TextMoved`); `aLineAddedAboveIsRefused` (`"A new first line\n" + new` → `TextMoved`, the case of a sync that added a line above); `aChangeElsewhereInTheNoteIsKept` ("The end." changed to "The end, written since." → reverted keeps that change); `aNewTaskGoesAgain`; `sortedTasksGoBackToTheirOrder`; `linesOnlyTakenAwayKeepALineToKnowThePlaceBy` (`("a\nb\nc","a\nc")`, `("a\nb","b")`, `("a\nb","a")`, `("a\nb\n","")`, `("a\na\na","a")` each revert; a receipt with no `after` line refuses).
51. `eachEditSaysWhatItDid`: the Mac's cases (`Completed`, `Cancelled`, `In Progress`, `Postponed to Wed`, `Moved to tomorrow`, `No date`, `In Review` from `[tasks.statuses.review]`, `Reopened`, `Changed`), and the new ones: an epic `---\ntype: epic\nstatus: active\n---\n# Pathinnova\n` moved to `done` → `Moved Pathinnova to Done.`, `Move Epic`; a job note moved from `applied` to `screening` → `Moved Perk to Screening.`, `Move Application` (macOS). Also `aLongTaskIsCutInTheNotice` and `aNoticeStaysAsLongAsItTakesToRead` (`Pulled` 5 s; `Completed: Book the train` with Undo 8 s; a failure 8 s; 500 words 20 s; a choice 20 s; never shorter for more words).
52. Store tests, each app's store on a temporary vault: `eachEditOutsideAnEditorIsTakenBack` (tick, status, postpone, board drop, form, new task, Sort Tasks, epic move); `severalEditsAreTakenBackLastFirst`; `noMoreEditsAreKeptThanTheDepth` (31 edits keep 30); `anEditThatFailedLeavesNothingToTakeBack`; `theEditorsSaveBeforeAnUndo`; `aReadOnlyVaultIsNotWritten`; `aNoteThatWentIsNotMadeAgain`; `aVaultLeftLeavesNothingToTakeBack`; `aNoteChangedSinceIsLeftAsItIs` (the file written by another process between the edit and the Undo → the toast says `Plan changed since; nothing was undone.` and the file is as the other process left it).
53. Desktop only: `aMoveIsTakenBackWithItsLinks` (`A.md` linked as `[[A]]` from `B.md`, moved to `Folder/A.md` → Undo puts `A.md` back and `B.md` byte for byte as before; with `B.md` edited in between → refused, nothing moved; with a new `A.md` made in between → refused) and `aTrashIsTakenBack` (a bookmarked note with an icon, trashed and undone → the same bytes at the same path, the bookmark and the icon back; with a new note at that path → refused). Android only: `anUndoOfAQueuedEditSendsNothing` (offline, a tick and its Undo leave no queued edit and the local file as it was; online, the Undo is one queued `UNDO_LINES` edit whose anchor is the ticked line).

### 17.10 View tests (one per app: macOS an `OffScreen` view test, Linux a GTK test under Xvfb as the board tests are, Android a Robolectric Compose test with a Roborazzi shot)

54. `theBoardHeaderHasOneTitle` (wave 1): the Board page shows one title "Board" in the page (Linux: and not "Board" in the window title widget), the summary under it, and the view switch at the right at 1200 px; at 560 px the controls are under the summary.
55. `theReadyPageShowsTheEmptyState` (wave 1): the Ready page of an empty vault shows the component (one icon, the title, the line, one button), and the button opens Upcoming. Android shot `empty_state_ready`.
56. `aTickShowsAnUndoToast` (wave 2): a tick shows a toast with Undo, which puts the line back; on the desktop a single-note trash shows no dialog.
57. `searchingZoomFindsTheTextSize` (wave 2): searching `zoom` in Settings shows one result, the text size row, under `Appearance › Text`, and choosing it opens that page.

### 17.11 Settings by group (wave 2)

58. `everyTemplateKeyHasARowOrAReason`: the Mac's `SettingsPanes.missing` on each app's template is empty, `[areas]`, `[sidebar]` and `[today]` included.
59. `aSettingIsFoundByTitleSectionKeyOrAlias`: `dark` → the theme row (by alias) and the soft dark palette row (by title); `sync interval` → `git.sync_interval` (by key read as words); `font size` → `appearance.text_size`; `inbox` → `scratchpad.note`; `hide` → `sidebar.hidden`; `zzz` → none, and the Settings search empty state; `Sync` matches every row of the Sync page by its page title; results are in the table's order.
60. `everySectionHasATitle` and `theGroupsComeInOrder`: no row has an empty section; the pages are App's then This Vault's, in the table's order.
61. `theMarkSaysWhereTheValueComesFrom`: with `.daftar.toml` `[appearance]` `theme = "dark"` → the theme row is `From the vault`; with `vault_settings = ["appearance.theme"]` → `Kept on this device`; `terminal.shell` → `This device only`; `git.sync_interval` unset → no mark.
62. `theVaultHeaderSaysWhereItIsKept`: a writable vault named `org` → `Kept in org/.daftar.toml and shared with your other devices at the next sync.`; read-only → `Read from org/.daftar.toml; this clone does not write it.`; no file → `org has no .daftar.toml yet; the first change makes it.`

### 17.12 `daftar-cli` and queries (wave 2; the CLI tests in `daftar-linux` only)

63. `theCliNarrowsByArea`: on the tasks of 6, `tasks --area hatchup`, `--area "avee health"` (the name), `--area none` and `--area HatchUp --ready` keep what 6 keeps; `--area nope` exits 2 with `no area "nope": hatchup, avee, baly, rahacloud, bitbarg, snapp, jobs, personal, none`; `--json` has `"area": "hatchup"` or `null`; `areas --json` gives `hatchup` with `open` 1; with no `[areas]`, `--area hatchup` exits 2 with `the vault has no [areas]`.
64. `theQueryKnowsAreas`: on the tasks of 6, `area is hatchup` keeps the first, `area is not none` the first two, and `group by area` names `HatchUp`, `Personal`, `No area` in that order.

### 17.13 Robustness

65. For made-up paths, settings, inbox notes, task lines, `[areas]`, `[sidebar]` and `[today]` tables, and receipts: `area_of` never fails and gives at most one area; the counts, Upcoming and the groups of Today never fail, and Today puts every open task in at most one part; reading them writes nothing; `reverted` either gives a text or refuses, and never changes a line outside the receipt.

## 18. What changes in the other specs

Each change below is made in the named spec in the same commit as this one, so no two specs disagree:

| Spec | Section | Change |
| --- | --- | --- |
| [vault-config.md](vault-config.md) | §2, both tables | New rows: `areas.<id>.*` yes (the shared section only, §2.1), `sidebar.hidden` and `sidebar.tags_folded` yes, `today.layout` yes. Values: `areas.<id>.name` text of one line; `.tasks` and `.folders` lists of paths in the vault; `.jobs` a boolean; `.icon` text of one line; `.color` one of §2.1's names; `.order` -1000 to 1000; `sidebar.hidden` a list of one-line texts; `sidebar.tags_folded` a boolean; `today.layout` `short` or `full`. `areas`, `sidebar` and `today` join the sections a vault may set. |
| [work-items.md](work-items.md) | §5.4, Opening | Epics: macOS Go › Show Epics ⌘9 (was ⇧⌘E), Linux Ctrl+9 (was Ctrl+7) and the sidebar's Tasks › Epics row (wave 2), Android the Tasks segments (wave 2) and the drawer. |
| [job-board.md](job-board.md) | §2, Opening | macOS ⌘5 (was ⇧⌘J); Linux and Android: Ctrl+5 and the drawer, when built (wave 3); the link is `daftar://open?path=job-search`, `jobs` still read. The palette's title is `Go to Job Search`. |
| [new-task.md](new-task.md) | §3, Opening | macOS ⇧⌘N (was ⌥⌘T), Linux Ctrl+Shift+N (was Ctrl+Alt+T); also the New split button (Linux), the FAB menu (Android) and the empty states' **New Task**. |
| [weekly-review.md](weekly-review.md) | Opening | macOS: Go › Open Weekly Review, no key (⌘4 is Tasks), and the Review page (§3.5); Linux: no key until built (Ctrl+4 is Tasks). |
| [drill-review.md](drill-review.md) | Opening, Counts | macOS: no key (⇧⌘R is Open Random Note), the Review page and its sidebar row; the row is always there and shows the count when it is above 0 (§2.6), in place of a row only while cards are due. `daftar://open?path=review-cards`, `drill` still read. |
| [today-timeline.md](today-timeline.md) | §5 | In the short layout (§7) the Meetings card is folded into the timeline card; the full layout keeps it as §5 says. |
| [more-vault-settings.md](more-vault-settings.md) | §4 | None: the Job Search row's count reads `jobs.waiting` and `jobs.closed` (§3.2). |
| [README.md](README.md) | the table | A row for this spec, naming `commands.json`'s version each release ships (§8.2). |

