# Planning the day across calendars: meetings by area, hours per area, a day plan, and time blocked in the calendars

Shared by Daftar for Linux (Rust, `daftar-linux`), macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`). It builds on [Today's timeline](today-timeline.md), [the areas of the redesign](redesign.md) (§2.1, §2.2) and [the working day](more-vault-settings.md) (§1).

A person who works for several clients has a calendar for each employer that gave one, and a personal calendar that holds the meetings of the others. The week notes in `Calendar/` already put every calendar on one list, and Today's timeline puts them on one axis. What the apps do not know yet is **whose** each meeting is, **when** each client's work may happen, and **where** the rest of the day's tasks fit. This spec adds four things:

1. **A meeting's area** (section 1): each meeting belongs to an area, from its calendar, its organiser or its title, and is shown in the area's colour. The area focus narrows meetings as it narrows tasks.
2. **Hours per area** (section 2): each area may have its own working hours. Free time and the day plan respect them, and Today shows how much of each area's hours the day has booked.
3. **Plan the day** (section 3): one action places the day's tasks into the free time and writes the start and end on each task line, after the person confirms.
4. **Time blocked in the calendars** (section 4): the phone keeps a busy event in an area's calendar for each planned task of that area, so colleagues who look at that calendar see the time as taken.

The vault stays the only store. A plan is a time written at the start of a task's text, in the form the timeline reads already (`today-timeline.md` §1), so Obsidian and its Tasks plugin keep it as text. The calendar events of section 4 are made from the tasks and never read back into them.

## 1. A meeting's area

### 1.1 The keys

Three keys are added to `[areas.<id>]` (`redesign.md` §2.1):

```toml
[areas.avee]
name = "Avee Health"
tasks = ["Tasks/Avee Health.md"]
calendars = ["parham@avee.health"]          # the calendar, as a week note names it
organizers = ["avee.health", "avicenna.health"]
titles = ["Tech Daily"]
```

| Key | Default | Value |
| --- | --- | --- |
| `calendars` | `[]` | Calendar names, as a week note writes them in the parentheses of a meeting's first line (`parham@avee.health`). Compared case-insensitively after trimming. |
| `organizers` | `[]` | An address (`coordinator@hatchup.capital`) or a domain (`hatchup.capital`). A domain matches an address at that domain or at any domain under it (`mail.hatchup.capital`). Case-insensitive. |
| `titles` | `[]` | Words a meeting's title contains, case-insensitive, after trimming. An empty item is ignored. |

An area that has only these keys and no `tasks`, `folders` or `jobs` is still an area: the rule "one of `tasks`, `folders` and `jobs` must give the area something" of `redesign.md` §2.1 now reads "one of `tasks`, `folders`, `jobs`, `calendars`, `organizers` and `titles`".

### 1.2 Which area a meeting belongs to

The first rule that gives an area wins:

1. **The title**: the areas, in their order (`order`, then name, then id), whose `titles` has an item that the meeting's title contains. The first such area wins.
2. **The organiser**: the areas, in their order, whose `organizers` matches the meeting's organiser address. `Organizer: me` and a meeting with no organiser match nothing here. An address beats a domain: if one area names the address and another the domain, the area with the address wins, whatever their order.
3. **The calendar**: the areas, in their order, whose `calendars` names one of the meeting's calendars. A meeting on two calendars (one line that names both) takes the first area that names either.
4. Else the meeting has **No area**.

The title comes first because it is the most specific: a daily stand-up on the personal calendar, organised by a colleague's private address, belongs to the client only by its name. The calendar comes last because a personal calendar holds the meetings of many areas.

A busy-only meeting (`Busy`, no details) can match only by its calendar.

### 1.3 Where it shows

- **The timeline** draws a meeting box in its area's colour, not in the meetings' blue. A meeting with No area keeps the blue. A tentative meeting stays fainter with a dashed edge; a busy-only one stays grey.
- **The box's tooltip or long press** names the area after the calendars.
- **The meetings list** on Today (the short layout's list under the axis, and the full layout's Meetings card) puts the area's badge (`redesign.md` §2.1) before the title.
- **The focus** (`redesign.md` §6): with an area in focus, the timeline still draws every meeting, since a meeting of another area still takes the time, but the meetings of other areas are dimmed as past items are, and the meetings list shows only the area's meetings and those with No area. With No area in focus, it shows only the meetings with No area.
- **`daftar-cli agenda`** adds the area's name after each meeting (`area: <name>`, since it prints no calendars), and `--area <id or name>` keeps the meetings of that area and those with No area, as the focus's list does.

Under a focus, a meeting is dimmed, and left out of the list, when it has an area and that area is another; with No area in focus, every meeting that has an area is. A focused area that has `hours` but whose `days` do not hold the date has no free time that day.

The week notes do not change: a meeting's area is worked out when it is read, from the vault's settings, so a change to `[areas.*]` moves the meetings at once on every device, the past weeks too.

## 2. Hours per area

### 2.1 The keys

```toml
[areas.avee]
hours = ["17:00-20:00"]
days = ["mon", "tue", "wed", "thu", "fri"]

[areas.hatchup]
hours = ["09:00-13:00", "14:00-17:00"]
```

| Key | Default | Value |
| --- | --- | --- |
| `hours` | `[]` | Ranges `HH:MM-HH:MM`, each start before its end, within 00:00–24:00. Ranges that overlap or touch are joined. A range that does not fit is left out. |
| `days` | `["mon", "tue", "wed", "thu", "fri"]` | The days the hours hold, as notification rules write them (`more-vault-settings.md` §5): `mon` to `sun`, case-insensitive. An unknown word is left out; a list left empty is the default. |

An area with no `hours` has no hours of its own.

### 2.2 The working day

The working day of a date is:

- **the union of the hours of every area whose `days` hold the date**, when at least one area has `hours`;
- else `calendar.working_day`, as before.

So a person who sets no `hours` sees no change. A day that no area's `days` hold (a Saturday, when every area works Monday to Friday) has no working day, and so no free time and no plan; its timeline axis is the default 09:00–18:00 range only for drawing.

The free time of the timeline (`today-timeline.md` §4) is counted inside this working day. With an area in focus, it is counted inside **that area's** hours instead, and in the working day when the area has none. A meeting of any area takes its time in both cases, since the person cannot be in two places.

The week notes' own `Free:` line still counts in `calendar.working_day`, because the phone writes it for every reader; the timeline, the plan and `daftar-cli agenda` count in the working day of this section.

### 2.3 The day's budget

Today shows, under the timeline's axis, one row per area that has hours on the day or something booked on it:

```text
Avee Health    1h 15m of 3h
HatchUp        4h 30m of 7h
No area        1h
```

- **Booked** is the length, inside the day, of the area's meetings and of the area's open tasks with a time (a task's area is its note's area, `redesign.md` §2.2). Overlapping items of one area count once. A tentative meeting counts; a meeting marked free does not, as it is not on the timeline.
- **Of** is the length of the area's hours on the day; it is left out for an area with none, and for No area.
- A booked length over the hours is written in red. Rows are in the areas' order, No area last.
- With an area in focus, only its row shows.
- On Android, the rows fold into one line of chips (`Avee 1h 15m/3h`) that opens the full list.

`daftar-cli agenda` prints the same rows after the meetings, and `--json` gives them as `budget`.

## 3. Plan the day

### 3.1 What is planned

**Plan day** looks at the tasks of Today's `Do today` list (`redesign.md` §7) for the day: the open tasks that are overdue, due or scheduled on it, or in progress. Overdue means a day (`📅`, else `⏳`) before the plan's day, so a task whose scheduled day slipped is planned too (test 8's `C`), and a task in progress is planned whatever its dates. It leaves out:

- a task whose text has a time already (`today-timeline.md` §1): the plan keeps it where it is, as a fixed item, and plans around it;
- a task that is waiting (`[w]`, a `waiting::` field) or on hold, or blocked by an open task (`⛔`, `work-items.md`);
- a task whose start date (`🛫`) is after the day.

### 3.2 The settings

```toml
[plan]
length = 30
buffer = 5
step = 15
```

| Key | Default | Value |
| --- | --- | --- |
| `plan.length` | `30` | The minutes a task takes when it has no length of its own, 5 to 480. |
| `plan.buffer` | `5` | Minutes left free after each meeting, 0 to 60. |
| `plan.step` | `15` | A planned start is a multiple of this many minutes past the hour, 5, 10, 15, 20 or 30. |

`plan.*` are vault settings of the shared section (`vault-config.md`): they can be set in `.daftar.toml` and under each app's table.

### 3.3 The order

The tasks are placed one by one, in this order:

1. Priority, highest first: `🔺`, `⏫`, `🔼`, none, `🔽`, `⏬`.
2. In progress before the others.
3. Overdue before the day's own; among the overdue, the oldest day first.
4. A task with a due date (`📅`) before one with only a scheduled date.
5. The vault's order: note path, then line.

### 3.4 Where a task goes

The free stretches are worked out as in section 2.2, from the working day minus every meeting (each followed by `plan.buffer` minutes, cut at the working day's end) and minus every task that already has a time. On the day that is today, the time before now, rounded up to the next `plan.step`, is taken too.

Each task in order is placed at the **earliest** start that:

- is a multiple of `plan.step`;
- lies in the hours of the task's area, when that area has `hours`, and else in the working day;
- leaves the task's whole length free (`plan.length`, or the length the person set in the preview).

The placed task then takes its time, so the next task goes after it. A task that fits nowhere is **not placed**: it is listed under **Does not fit**.

A planned task ends at 23:59 at the latest, never at 24:00, which no time on a task can say (`today-timeline.md` §1).

### 3.5 The preview

Nothing is written until the person confirms.

- **Desktop**: a sheet (macOS) or dialog (Linux) lists the planned tasks in time order: the start and end, the text, the area's badge, a length that `−` and `+` change by `plan.step` (each change places the plan again from the top), and a check box to leave a task out (checked at first). Leaving a task out does not place the others again; its time stays free in the preview. Under them, **Does not fit**, with **Postpone to <next working day>** for each and for all. Postpone moves the task's `📅` when it has one, else its `⏳`, to the first day after the plan's day that has a working day (section 2.2), and places the plan again.
- **Android**: the same list in a bottom sheet, with the length as a chip that opens 15m, 30m, 45m, 1h, 1h 30m, 2h.
- **Apply** writes every checked task at once. Each write puts the time range and one space at the start of the task's text, where `today-timeline.md` §1 reads it: `- [ ] Write the review 📅 2026-12-09` becomes `- [ ] 14:00-15:00 Write the review 📅 2026-12-09`. It always writes a range, so the length is kept. Each write uses the guard that refuses a line that moved; a refused line is named in the toast and the others are kept.
- The toast says `Planned 5 tasks` with **Undo**, which writes each line back as it was, through the same guard (`redesign.md` §13).

### 3.6 Where it is started

- **Today**, in the header of the timeline card: **Plan day**. It is shown only on a day with a working day and at least one task to plan.
- **The command table** (`commands.json`, version 3): `file.plan-day`, titled `Plan Day…` (it opens the preview), in the File group, ⌥⌘P on macOS and Ctrl+Alt+P on Linux. The id follows the table's rule that an id starts with its group, and `Plan` is one of the table's verbs; the row is `later` on macOS and Android until they build it, so version 3 only adds.
- **`daftar-cli plan`**, `[--day YYYY-MM-DD] [--area <id or name>] [--length <minutes>] [--write] [--json]`: prints the plan, one line each (`14:00-15:00`, the area, the note path and line, the text, by tabs), then the tasks that do not fit. `--area` plans only that area's tasks. Without `--write` it writes nothing; with it, it writes as Apply does and prints what was refused.
- **The MCP server**: `plan_day`, with `day`, `area`, `length` and `write` (false at first), returning the same as `daftar-cli plan --json`.

### 3.7 Clearing a time

**Clear time** on a task (its menu, the task sheet, and `daftar-cli plan --clear <path>:<line>`) removes the time range at the start of its text. A plan never moves a task that has a time: to plan it again, clear its time first.

## 4. Time blocked in the calendars

The phone is the only device that can write the calendars, so only Android does this. The desktops write a plan to the vault, the vault syncs, and the phone blocks the time.

### 4.1 The keys

```toml
[calendar]
block = true
block_title = "Busy"

[areas.avee]
block_calendar = "parham@avee.health"
```

| Key | Default | Value |
| --- | --- | --- |
| `calendar.block` | `false` | `true` turns the blocks on. |
| `calendar.block_title` | `"Busy"` | The title of every block, one line. The task's text is never the title, since colleagues can read a calendar they share. |
| `areas.<id>.block_calendar` | none | The calendar, by the name a week note gives it, that this area's blocks go to. An area without it gets no blocks. |

`calendar.block` is a setting of the device as well: Android's Settings → Calendar has **Block planned tasks in calendars**, written to the vault's `[android]` table when changed in the app (`vault-config.md` §5). It needs the `WRITE_CALENDAR` permission, asked for when it is turned on; without the permission it stays off and says why.

### 4.2 Which tasks get a block

Every open task that has a time (`today-timeline.md` §1), whose day is from today to 7 days on, whose area has a `block_calendar` that the phone has and may write, gets one event in that calendar:

- start and end: the task's time on its day, in the phone's time zone, the same wall-clock times the timeline shows;
- title: `calendar.block_title`;
- availability busy, visibility private, no reminder, no attendees;
- description: the last line is `daftar-block: <key>`, where the key is the task's `🆔` when it has one, else the first 16 hex digits of the SHA-256 of `<note path>\n<text without the time>`.

### 4.3 Keeping them in step

After each sync and each change of the vault, and at most once a minute, the phone compares the blocks that should be (section 4.2) with the events it finds in the writable calendars from today to 7 days on whose description has a `daftar-block:` line:

- a block that should be and is not there is made;
- one whose times, title or calendar differ is changed (a calendar change is a delete and a make);
- an event with a `daftar-block:` line that no task asks for any more (the task was done, cancelled, lost its time, was deleted, or its area lost its `block_calendar`) is deleted.

The phone never touches an event without a `daftar-block:` line, and never an event that started before today. When `calendar.block` is turned off, it deletes every block from today on.

### 4.4 The week notes leave the blocks out

The week notes and the timeline already show the planned tasks, so a block would show twice. The phone leaves out of the week notes every event whose description has a `daftar-block:` line, on any calendar. Another device's blocks are left out the same way, as the line is synced with the event.

## 5. Tests every app must have

Ported by name (snake case in Rust, camelCase in Kotlin). Times are in UTC, the viewer's zone is UTC, and `plan.*` keep their defaults unless a test says otherwise. Sections 1 to 3 are in all three apps and in `daftar-cli`; section 4 is in Android only.

1. `aMeetingTakesTheAreaOfItsTitleFirst`: with HatchUp `titles = ["standup"]` and Personal `calendars = ["parham.alvani@gmail.com"]`, `Standup Daily` on `parham.alvani@gmail.com` is HatchUp, and `Lunch` on it is Personal.
2. `anAddressBeatsADomain`: with A (order 1) `organizers = ["hatchup.capital"]` and B (order 2) `organizers = ["coordinator@hatchup.capital"]`, a meeting organised by `coordinator@hatchup.capital` is B, one by `ali@hatchup.capital` is A, one by `x@mail.hatchup.capital` is A, and one by `x@nothatchup.capital` is No area.
3. `organizerMeMatchesOnlyByCalendar`: a meeting with `Organizer: me` on `parham@avee.health`, with Avee `organizers = ["avee.health"]` and no `calendars`, is No area; with `calendars = ["Parham@Avee.Health "]` it is Avee.
4. `anAreaWithOnlyCalendarKeysIsAnArea`: `[areas.teaching]` with only `titles = ["class"]` is listed and matches `Internet Engineering class`.
5. `theWorkingDayIsTheUnionOfTheHours`: Avee `17:00-20:00` and HatchUp `["09:00-13:00", "12:30-17:00"]`, both Monday to Friday: the working day on Wednesday 2026-12-09 is 540–1200; on Saturday 2026-12-12 there is none; with no `hours` anywhere it is `calendar.working_day`.
6. `theFocusCountsFreeTimeInTheAreasHours`: Avee `17:00-20:00`, a HatchUp meeting 17:30–17:45 and an Avee meeting 19:00–20:00 on 2026-12-09: with Avee in focus, free time is 17:00–17:30 and 17:45–19:00; the HatchUp meeting is dimmed.
7. `theBudgetCountsEachAreaOnce`: Avee `17:00-20:00`, Avee meetings 17:30–17:45 and 17:40–18:00, and the Avee task `- [ ] 18:00-18:30 Review` due on the day: Avee is booked 1h of 3h.
8. `thePlanOrdersByPriorityThenLateness`: on 2026-12-09 at 08:00, working day 09:00–18:00, the tasks `- [ ] B 📅 2026-12-09`, `- [ ] A ⏫ 📅 2026-12-09`, `- [ ] C ⏳ 2026-12-07` and `- [ ] D 📅 2026-12-08`: A 09:00–09:30, C 09:30–10:00 (the oldest overdue), D 10:00–10:30, B 10:30–11:00.
9. `thePlanLeavesABufferAfterMeetings`: a meeting 09:00–09:50 and one task: the task is 10:00–10:30 (09:55 rounded up to the step); with `plan.buffer = 0` and `plan.step = 5`, 09:50–10:20.
10. `thePlanStartsAfterNow`: on the day, at 13:07, with nothing booked: the first task is 13:15–13:45. On the day after, it starts at the working day's start.
11. `aTaskGoesInItsAreasHours`: Avee `17:00-20:00`, HatchUp `09:00-17:00`, an Avee task and a HatchUp task, both 30 minutes: the HatchUp task is 09:00–09:30 and the Avee task 17:00–17:30, whatever their order.
12. `aTaskThatFitsNowhereIsListed`: working day 09:00–10:00, a meeting 09:00–09:40, and a task of 60 minutes: nothing is placed, and the task is under Does not fit.
13. `thePlanKeepsTimedTasksAndSkipsWaiting` (`[w]` is the vault's on-hold status): `- [ ] 09:00-10:00 Fixed 📅 <day>`, `- [ ] Next 📅 <day>`, `- [w] Wait 📅 <day>` and `- [ ] Later 🛫 <day after> 📅 <day>`, on a day that is not today: only Next is placed, at 10:00–10:30.
14. `applyWritesARangeAtTheStartOfTheText`: `- [ ] Write the review ⏫ 📅 2026-12-09` planned at 14:00 for 60 minutes becomes `- [ ] 14:00-15:00 Write the review ⏫ 📅 2026-12-09`; Undo gives the line back; Clear time on the planned line gives it back too.
15. `applyRefusesALineThatMoved`: two tasks planned, and the first one's line changed before Apply: the second is written, the first is named as refused.
16. (Android) `aPlannedTaskGetsOneBlock`: with `calendar.block = true` and Avee `block_calendar = "parham@avee.health"`, the Avee task `- [ ] 17:00-17:30 Review 🆔 rv1 📅 <today>` makes one busy, private event `Busy` 17:00–17:30 whose description ends with `daftar-block: rv1`; a second pass makes no second event.
17. (Android) `aBlockFollowsItsTask`: after the task's time becomes `18:00-18:30`, the event moves; after it is ticked, the event is deleted; an event in the calendar with no `daftar-block:` line is never changed.
18. (Android) `theKeyIsTheIdElseAHash`: a task with no `🆔` in `Tasks/Avee Health.md` with the text `17:00 Review` has the key of `Tasks/Avee Health.md\nReview`; changing its time keeps its key.
19. (Android) `weekNotesLeaveBlocksOut`: an event whose description ends with `daftar-block: rv1` is not in the week note, and the day's `Free:` line does not count it.
