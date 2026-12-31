# The guided review: the late tasks one at a time, then the week ahead

Shared by `daftar-cli` (Rust, `daftar-linux`), Daftar for macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`). It builds on Slipped of [the redesign](redesign.md) §7.3 and on [the weekly review](weekly-review.md), which says what happened; this one decides what happens next.

A task gets a day when it is written, and the day passes. A list of a hundred late tasks is a list nobody reads. The guided review shows one late task and asks for one answer, then the next, and ends with the week ahead.

## 1. The late tasks

The task lists' own tasks (the vault's `tasks.folders`, hidden notes left out), narrowed by the focus, that are all of these:

- open, and not in progress, on hold, or of a type that is not a task;
- with no `[waiting:: …]` and no `[reason:: …]`;
- **late**: 📅 before today; or no 📅 and ⏳ before today;
- not in the shopping list's note ([shopping-list.md](shopping-list.md)).

The **late day** is the 📅 when there is one, else the ⏳. The oldest late day is first, then the path, then the line. Sub-tasks are tasks of their own. `days late` is today less the late day; from 30 days the card says `Late for N days` in the warning colour, since a task that waited a month is more often one to drop than one to move.

## 2. The answers

| Answer | Key (macOS) | What it writes |
| --- | --- | --- |
| Done | `X` | the tick, recurrence and all |
| Today | `T` | the late day's field becomes today |
| This week | `W` | the late day's field becomes the lightest day (§2.1) |
| Pick a day… | `D` | the late day's field becomes that day |
| Someday | `S` | the ⏳ and the 📅 are taken off |
| Cancel… | `C` | the status `-`, after asking for the reason (`task-reasons-and-statuses.md` §4) |
| Skip | `→` | nothing |

- **Only the field of the late day changes** when a day is set: a task with 📅 2026-12-10 and ⏳ 2026-12-06 moved to 2026-12-30 is `⏳ 2026-12-06 📅 2026-12-30`. Every other byte of the line stays.
- **Someday is not offered for a repeating task**: a repeat needs a day to repeat from.
- Every answer goes through the app's guarded write, which refuses a line that moved, and can be undone as the same edit is elsewhere. Undo brings the task back as the one shown.
- A click on the task's text opens its note at the line. Coming back goes on where it was.
- **Nothing is stored.** An answered task is no longer late, so the next review starts at what is left. A skipped task is passed over until the review is closed. The list is read once at the start; a task that is no longer late, or no longer there, when its turn comes is passed over.
- The header says `3 of 41`, counting the tasks answered or passed.

### 2.1 The lightest day

Of the six days after today, the one with the fewest open tasks whose day (📅, else ⏳) it is; the earliest of those that are equal. It is worked out again after each answer, so a run of `W` spreads the tasks over the week. Every task of the vault's lists counts, whatever the focus; the shopping list's ([shopping-list.md](shopping-list.md)) do not.

## 3. The week ahead

After the last late task, or by **Go to the week** at any time, one page shows:

- the tasks of the next seven days, as Upcoming groups them ([redesign.md](redesign.md) §5), with today's before them;
- the week's meetings, a count and the hours, when the app reads calendars;
- **up to three priorities**. A priority is a task of that list with ⏫ or 🔺. A star on each row gives ⏫ or takes the ⏫ or 🔺 off; with three given, the other stars are off, with `Three priorities are chosen` as their hint. Plan Day places the highest first, so the choice is used and not only noted.

**Finish** closes the page. It says `N moved, N done, N dropped, N someday`, leaving out the zeros, or `Nothing changed`.

## 4. Where it is

- **macOS:** File › Review Late Tasks… (`file.review-late`), the command palette, a **Review** button on Today's Slipped head and on the Review place.
- **Android:** a **Review late tasks** button on Today's Slipped head and in the drawer's Review; a full screen, with the answers as buttons at the bottom, under the thumb.
- **`daftar-cli late`** prints the late tasks, a line each: `path:line`, the days late, the text; `--json` one array of `{path, line, text, day, days_late, repeats}`, with `line` counted from 1; `--area` narrows it. The MCP's `late_tasks` gives the same, for an agent that walks a person through them.
- With nothing late, the review opens at the week ahead.

A read-only vault does not offer it.

## 5. Tests every app must have

Today is 2026-12-27.

1. `theLateTasksAreTheOnesToDecide`: `- [ ] A 📅 2026-12-10`, `- [ ] B ⏳ 2026-11-01`, `- [ ] C ⏳ 2026-12-01 📅 2027-01-05`, `- [/] D 📅 2026-12-10`, `- [w] E ⏳ 2026-12-01` (`w` is ON_HOLD), `- [ ] F [waiting:: Sara] ⏳ 2026-12-01`, `- [ ] G [reason:: no parts] ⏳ 2026-12-01`, `- [x] H 📅 2026-12-10 ✅ 2026-12-10`, `- [ ] I 📅 2026-12-27` give B (56 days late), then A (17).
2. `aDayChangesOnlyTheLateField`: `- [ ] Call ⏫ ⏳ 2026-12-06 📅 2026-12-10 ^c` to 2026-12-30 is `- [ ] Call ⏫ ⏳ 2026-12-06 📅 2026-12-30 ^c`; `- [ ] Call ⏳ 2026-12-06` is `- [ ] Call ⏳ 2026-12-30`.
3. `somedayTakesTheDaysOff`: `- [ ] Call ➕ 2026-12-01 ⏳ 2026-12-06 📅 2026-12-10` is `- [ ] Call ➕ 2026-12-01`; a task with `🔁 every week` is refused.
4. `theLightestDayIsTheEarliestOfTheFewest`: with open tasks on 12-28 (2), 12-29 (1), 12-30 (0), 12-31 (1), 01-01 (0), 01-02 (3) it is 2026-12-30; with one more on 12-30 it is 2027-01-01; with no tasks it is 2026-12-28.
5. `theShoppingListIsNotLate`: with `shopping.note = "Tasks/Shopping.md"`, a late task there is not listed.
6. `threePrioritiesAtMost`: with three of the week's tasks at ⏫, a fourth cannot be given one; one taken off, it can.
7. `aTaskThatMovedIsRefused`: a line changed since the list was read is not written.
