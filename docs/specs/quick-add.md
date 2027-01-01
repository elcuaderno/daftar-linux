# Quick add: a new task typed as one line

Shared by Daftar for Linux (Rust, `daftar-linux`), macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`). It is wave 3, item 2, of the redesign (`Tools/Daftar Redesign.md` in the vault). It builds on [New Task](new-task.md): the line written, the place it goes and the created date are that spec's, and only the way the fields are filled is new. Everything stays plain Markdown that the Obsidian Tasks plugin (emoji format) still reads.

## 1. What the person types

New Task opens with one field. The person types the task as a sentence, and the words that name a day, a priority, a repeat rule or an area are read into the task's fields:

```text
Call Sara tomorrow p2 @hatchup every week
```

writes, on 2026-12-09, in the first task file of the area `hatchup`:

```markdown
- [ ] Call Sara ⏫ 🔁 every week ➕ 2026-12-09 ⏳ 2026-12-10
```

Each word read is shown as a chip under the field before the task is saved, so nothing is ever read silently. A tap or a click on a chip keeps its words as text: the line is read again with that piece left out, and it stays left out while the line still has those words at that place. A word that reads as nothing stays in the text. The words are English on every platform, whatever the app's language.

## 2. The words read

Words are split on white space and compared without case. The pieces are read from the start of the line, and only the first of each kind is read; a second date, priority or rule stays in the text.

| Kind | Words | Writes |
| --- | --- | --- |
| A day | `today`, `tonight`; `tomorrow`, `tmr`, `tmrw`; a weekday (`friday`, `fri`, `tues`, `thurs`), the next one, today when today is that day; `next friday`, a week after `friday`; `next week`, the next Monday; `in 3 days`, `in a week`, `in 2 months`, `in 1 year`; `2027-01-05`; `dec 20`, `20 december`, this year, or next year when the day has passed. `on` before a day is read with it | ⏳ the day |
| A due day | `due` or `by`, then a day as above | 📅 the day |
| A priority | `p1` to `p5` | 🔺 ⏫ 🔼 🔽 ⏬, highest first |
| A repeat rule | `daily`, `weekly`, `monthly`, `yearly`; `every day`, `every week`, `every month`, `every year`, `every weekday`, `every monday`; `every 2 weeks` | 🔁 `every day`, `every monday`, `every 2 weeks` |
| An area | `@` and the area's id or name, case, spaces and punctuation ignored (`@JobSearch` is `job-search`) | the file, section 3 |

**Words that are never read** (macOS; Android does not have this rule yet): those in a `[[link]]`, a `[link](address)`, `` `code` `` or an inline field (`[waiting:: Sara]`), and all from the first signifier typed by hand (`📅 2027-01-05`), which the line keeps as it is.

`due` with no day after it, `in 2 parts`, `31 feb` and `every word` read as nothing and stay text. A token with `@` inside it (an address) is no area.

## 3. Where the task goes, and the dates

- **An area** sends the task to the area's first task file (`[areas.<id>] tasks`, [redesign.md](redesign.md) §2.1) that the form offers, at the end of the note. A file the person picked by hand wins over the area.
- **An area with no task file** (macOS): its `@word` is not read, since it has nowhere to go.
- **⏳**: the day the line names. With none, the form's own ⏳ (`tasks.default_scheduled` days after today, [more-vault-settings.md](more-vault-settings.md) §2), left off when it would fall after the line's 📅, which the vault's audit reports.
- **A repeat rule with no day** gets its first day as ⏳: today, or the weekday the rule names, since a rule needs a date to repeat from.
- **➕** is New Task's: today, unless changed in the form's details.

## 4. The form

- One field, with the keyboard up as it opens. Under it, a chip for the file the task goes in (a tap picks another file), then a chip for each piece read, in the line's order.
- Return or Done adds the task and keeps the form open with an empty field, the file and dates kept, for the next task; the last task added is named under the field. The Add button adds it and closes.
- Details shows the rest of New Task's form: the section, Created and Scheduled.
- Android: a bottom sheet (`AddTaskDialog`, `QuickAdd` in `core/markdown`). macOS and Linux: the New Task sheet's first row, Tab to the details.
- macOS: Return adds the task and closes the sheet, as a sheet's default button does there; ⇧Return, or Add Another, adds it and keeps the sheet open. The sheet's rows show what the line says. A row the person sets wins over the line, and a row they clear gives its words back to the text.
- macOS, quick capture: a task is read as it is typed, with the chips shown when the Task box is off too, since ⌘↩ adds a task either way. An area sends it to the area's file, with New Task's own ⏳; without one it goes to the capture note, with ➕ and only the fields the line names. A line with nothing to read, a whole task line, and a capture that is no task are written as typed.

## 5. Tests every app must have

Ported by name (snake case in Rust, camelCase in Kotlin), with today Wednesday 2026-12-09 and the areas `hatchup` ("HatchUp", task file `Tasks/HatchUp.md`) and `job-search` ("Job search"):

1. `aLineWithNothingToReadIsItsText`: `"  Call   Sara about the trip "` is `Call Sara about the trip` with no pieces.
2. `theProposalsExampleReadsEveryPart`: `Call Sara tomorrow p2 @hatchup every week` is the text `Call Sara`, ⏳ 2026-12-10, ⏫, area `hatchup`, `every week`, the pieces in that order.
3. `daysAreReadFromToday`: `today` 2026-12-09, `tmr` 12-10, `friday` 12-11, `wed` 12-09, `on mon` 12-14 (text `x`), `next friday` 12-18, `next week` 12-14, `in 3 days` 12-12, `in a week` 12-16, `in 2 months` 2027-02-09, `2027-01-05`, `dec 20` 2026-12-20, `3 March` 2027-03-03.
4. `dueAndByWriteTheDueDate`: `Pay rent due friday` is `Pay rent` with 📅 2026-12-11 and no ⏳; `Send it by dec 31` 📅 2026-12-31; `Find what is due` stays as it is.
5. `aRuleWithNoDateStartsOnItsFirstDay`: `Water plants daily` is `every day` from 2026-12-09; `Standup every monday` from 2026-12-14; `every 2 weeks`, `every weekday`; `Review every week friday` keeps ⏳ 2026-12-11.
6. `onlyTheFirstOfEachKindIsRead`: `Move friday meeting to monday p1 p3` is ⏳ 2026-12-11, 🔺, text `Move meeting to monday p3`.
7. `anAreaIsNamedByItsIdOrName`: `@JobSearch` and `@job-search` are `job-search`; `Mail @nobody` and `Mail sara@example.com` stay as they are.
8. `aChipTurnedOffKeepsItsWords`: `Plan the monday meeting` with its one piece kept is that text, no ⏳.
9. `wordsThatAreNotDaysStayText`: `Read in 2 parts`, `Call 31 feb` (no ⏳), `Write every word` (no rule).
10. `theLineWrittenIsOneTheTasksPluginReads`: `Call Sara tomorrow p2 every week`, created 2026-12-09, writes `- [ ] Call Sara ⏫ 🔁 every week ➕ 2026-12-09 ⏳ 2026-12-10`.
11. `quickAddWritesWhatItShows`, in the form: the line of test 2, opened on `Tasks/Work.md` at section `Beta`, goes to `Tasks/HatchUp.md` at the end of the note; a file picked by hand wins over `@hatchup`; with 3 default days, `Pay rent due tomorrow` has no ⏳ and `Pay rent due dec 31` has ⏳ 2026-12-12.
12. `linksCodeFieldsAndTypedSignifiersStayText` (macOS): `Read [[Plan today now]]`, `` Run `at tomorrow now` ``, `Ask [waiting:: Sara on monday]` and `Call 📅 2027-01-05` stay as they are; `Read [[Plan today now]] tomorrow` has ⏳ 2026-12-10.
