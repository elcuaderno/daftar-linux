# Trackers: one tap that writes a line in a note

Shared by `daftar-cli` (Rust, `daftar-linux`), Daftar for macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`).

A log kept by hand (a weight, a session of exercise, a prayer) stops when writing its line costs more than the thing it records. A tracker is a few lines of settings that say which note keeps the log and how a line of it looks. The app then asks for the value alone, and reads the same lines back. The note stays the only store, and stays readable with no app.

## 1. The settings

```toml
[trackers.weight]
name = "Weight"
note = "Diet/Weight.md"
heading = "Alex"
kind = "number"
unit = "Kg"
line = "- {date:D MMM YYYY}: {value} Kg"
days = ["wed"]

[trackers.exercise]
name = "Exercise"
note = "Exercise/Exercise Log.md"
heading = "Log"
kind = "text"
options = ["A", "B", "C", "Walk"]
line = "| {date:YYYY-MM-DD} | {value} | yes | | |"

[trackers.prayer]
name = "Prayer"
note = "Religious/Prayer Log.md"
kind = "check"
line = "- {date:YYYY-MM-DD}"
```

| Key | Value | Required |
| --- | --- | --- |
| `note` | a path in the vault, as a notification rule's `note` | yes |
| `line` | the line of a day (§2) | yes |
| `kind` | `check` (the day's line is there or not), `number` or `text` | yes |
| `name` | what the app calls it; the id when absent | no |
| `heading` | the text of the heading the lines are under; the first with it, compared trimmed and with case. The whole note when absent | no |
| `unit` | shown after a number | no |
| `options` | for `text`: one-line texts offered as chips; another value can still be typed | no |
| `days` | the days it is asked for, as a notification rule's `days`; every day when absent | no |
| `order` | whole number; the trackers are shown by it, then as the file writes them. 0 when absent | no |

- `<id>` is as a notification rule's. A section with a required key missing, or any key that does not fit, is no tracker; the others stand. A vault may set every key.
- `heading`, `unit`, `name`, `line` and each option are one line.

## 2. The line

`line` is a template with one `{date:<moment.js format>}` and, for `number` and `text`, one `{value}` after it. Any other text is literal. A tracker whose template has none or two of either, `{value}` before the date, `{value}` in a `check`, or no text between the date and the value, is ignored.

- **A row** is a template that starts with `|`. Its cells are the text between the `|`, trimmed; the date and the value must each be a whole cell.
- **Any other** template is a line.

### 2.1 Reading a day

The lines of the section are those from its heading to the next heading of the same level or higher, fenced code left out, and front matter left out. For a day, `{date}` is written in its format and:

- **a line** is the day's when, trimmed at its ends, it starts with the template's text up to `{value}` (trimmed at its end). For a `check` the text after it must be empty or start with something that is not a letter or a digit. The value is the rest, trimmed; when the rest ends with the template's text after `{value}`, trimmed, that is taken off.
- **a row** is the day's when its cell at the date's place is the date. The value is the cell at the value's place. The other cells are not looked at, and padding is not either.
- **a number** is the first number in the value: digits with one `.` or `,` in them; `70.70 Kg / 72.35 Kg (two measurements)` is 70.70. A value with no number is no entry.
- an empty value is no entry. The last line of the day wins.

### 2.2 Writing a day

- The value is trimmed. For a number, Persian and Arabic digits become `0`–`9`, and `,` and `٫` become `.`; what is not one number of 0 or more is refused. For a text, one that is empty, has a newline, or has a `|` in a row is refused.
- **A day with no line** gets the template, filled in, after the last item of the section's last list (its indented lines included), or for a row after the last row of the section's last table. A row with no table in the section is refused: `No table under Log`. A line with no list in the section goes at the section's end, after one blank line. The note's line ending is kept.
- **A day with a line** has its value replaced and nothing else: the number alone for a `number`, the cell's text for a row, the value for a line. The same value changes nothing. A `check` already there changes nothing.
- **A day whose line has no value** gets it there: in the empty cell of a row (a row cut short gets the cells up to it), and any other line as the template writes it.
- A line that would not be read back is refused, `A code block in Religious/Prayer Log.md is not closed`: in a code block with no end nothing reads it, and each log would add it again.
- A row is written as the template fills it, not padded; the vault's formatter pads it.
- A note, or a heading, that is not there is refused, naming it: `No note Diet/Weight.md`, `No heading Alex in Diet/Weight.md`. The app does not make a log the person did not ask for.
- The write is the app's guarded one, made from the note's text as it is at the write. Undo takes the line out, or puts the old value back, while the line is still as written.

## 3. How it is shown

- **Home (Android) and Today (both)** have a **Trackers** card with a row for each tracker asked for today, and no card when there is none. A `check` is a round box; a `number` a field with the last value as its hint and the unit; a `text` its chips and Other…. A tracker logged today shows its value, and a tap changes it.
- **The Trackers page** (`go.trackers`, `daftar://open?path=trackers`) has every tracker, today's or not. A `check` and a `text` show the last five weeks as a grid of days, Monday first, each filled when there is an entry, with its value as the tooltip or description. A `number` shows its entries of the last 90 days as a line, with the last value, its day, and the change over the 90 days. A click on a day logs that day, up to today. The tracker's name opens its note.
- **The words are plain**: `4 of the last 7 days`, counting only the days it is asked for. There is no streak, no score and no red mark for a missed day: a log that scolds is a log that is closed.
- **Android** has a widget with today's trackers. A `check` is ticked from it; the others open the app at the field.
- **`daftar-cli track`** lists today's trackers: the id, the name, and the value or `-`; `--json` one array of `{id, name, kind, unit, asked, value, entries: [{day, value}]}` with the entries of `--days` (35 by default). `daftar-cli track <id> [value] [--day D]` logs one. The MCP has `trackers` and `log_tracker`.

## 4. The reminder

A fifth kind of notification rule (`more-vault-settings.md` §5): `tracker = "weight"`, in place of `heading`, `query`, `quiet_days` and `tonight`. At `at` it rings when the tracker is asked for today and has no entry. The title is `title`, else the tracker's name; the body `message`, else `Nothing logged today.`; a click opens Trackers. An id that is no tracker never rings.

## 5. Tests every app must have

The weight note is `## Sara\n\n- 4 Jun 2025: 60.00 Kg\n\n## Alex\n\n- 21 Oct 2026: 80.50 Kg (start)\n- 22 Oct 2026: 79.40 Kg\n`; the exercise note is `## Log\n\n| Date | Session | Alex | Sara | Notes |\n| --- | --- | --- | --- | --- |\n| 2026-12-26 | A 30/30 | yes | no | late start |\n`; the settings are those of §1.

1. `aTrackerIsReadFromItsSection`: the three of §1, in order. Without `line`, with `kind = "mood"`, with `note = "../x.md"`, with `{value}` in a `check`, or with `line = "- {value}"`, a tracker is left out and the others stand.
2. `aLineIsReadBack`: weight on 2026-10-21 is 80.50 and on 2026-10-22 is 79.40; on 2025-06-04 none, as that is under another heading.
3. `aRowIsReadByItsCells`: exercise on 2026-12-26 is `A 30/30`, with the cells padded too.
4. `theFirstNumberCounts`: `- 30 May 2025: 70.70 Kg / 72.35 Kg (two)` is 70.70.
5. `aLineGoesAfterTheLastItem`: 78.8 on 2026-12-30 adds `- 30 Dec 2026: 78.8 Kg` as the last line; a note with `\r\n` keeps it.
6. `aRowGoesAfterTheLastRow`: `Walk` on 2026-12-27 adds `| 2026-12-27 | Walk | yes | | |`.
7. `aDayIsWrittenOnce`: 79 on 2026-10-21 makes that line `- 21 Oct 2026: 79 Kg (start)`; `B` on 2026-12-26 changes that cell alone, and `late start` stays.
8. `digitsOfAnyKeyboard`: `۷۸٫۸` and `78,8` are 78.8; `about 78`, an empty text and `-3` are refused.
9. `aCheckIsALine`: prayer in `- 2026-12-26\n` is there on the 26th and not on the 27th; `- 2026-12-261` is not the 26th; logging the 26th again changes nothing.
10. `aMissingPlaceIsNamed`: no note, no heading and no table give the three messages of §2.2.
11. `onlyTheDaysAskedFor`: weight is asked for on Wednesday 2026-12-30 and not on 2026-12-27; an entry on another day is still read.
12. `aTrackerRuleRings`: on 2026-12-30 with no weight it rings, `Weight` and `Nothing logged today.`; with one, on 2026-12-27, or for `tracker = "sleep"`, it does not.
13. `anEmptyListGetsItsFirstLine`: `# Prayers\n` with prayer on 2026-12-27 is `# Prayers\n\n- 2026-12-27\n`.
14. `anOpenCodeBlockIsRefused`: prayer on 2026-12-27 in `` # Log\n\n```text\nx\n `` is refused, naming the note.
15. `aDayWithNoValueGetsIt`: 79 on 2026-12-30 makes `- 30 Dec 2026: none Kg` into `- 30 Dec 2026: 79 Kg`; `B` on 2026-12-27 fills the empty cell of `| 2026-12-27 |  | yes |`.
