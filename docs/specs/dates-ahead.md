# Dates ahead: what expires, and what comes each year

Shared by `daftar-cli` (Rust, `daftar-linux`), Daftar for macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`).

A passport, a residence card, an insurance and a lease end on a day that is written in a note and read again when it is too late. A task three years ahead is the wrong home for it: the day belongs beside the thing. A field marks the day where it is written, and one page gathers them.

## 1. The fields

```markdown
- **Expires:** 2030-02-10 [expires:: 2030-02-10 Residence card, Alex]
- Lease of the flat, one year [expires:: 2027-11-30]
- Sara's birthday [yearly:: 1990-05-04 Sara's birthday]
```

- `[expires:: <day> <label>]` is a day that comes once. `[yearly:: <day> <label>]` comes each year on that month and day; 29 February is 28 February in a year without one. A `yearly` day's first time is its own year.
- The day is `YYYY-MM-DD`, a real one, or the field is text. The label is the rest, trimmed, and may be empty.
- The key and the brackets are read as the other inline fields' ([task-reasons-and-statuses.md](task-reasons-and-statuses.md) §1), but **every** field of a line counts, on any line of a note, a table's cell too. Fenced code, code spans, `%%` comments and the front matter are not read.
- The front matter may have the properties `expires` and `yearly`, one day each (the first of a list), for a note that is about one thing.
- A task line may have a field; the task's own days and text rules are not changed by it.

**The label is never taken from the line.** With no label it is the text of the heading the field is under, then the note's title: `Residence card · Alex Identity`; with no heading, or with one that is the title, the title alone. A line of an identity note holds the number beside the day, and a label is shown on a phone's lock screen.

## 2. The list

- **Expired:** the `expires` days before today, the latest first.
- **Ahead:** the days from today to `ahead.months` months on, the soonest first, a `yearly` one at its next time (today counts) with the years since its own: `Sara's birthday · 36 years`, and no years when it is the first time.
- Equal days are in the order of their label, then their path and line. Hidden notes are left out.

Settings: `ahead.months`, 1 to 120, 12 by default. A vault may set it.

## 3. How it is shown

- **The page** Dates Ahead (`go.dates-ahead`, `daftar://open?path=dates-ahead`): Expired, then the months, each with its days: the day, the label, how far (`today`, `tomorrow`, `in N days`, and from 60 days `in N months`, the whole ones), the note. A click opens the note at the line.
- **Today** has one line, `Residence card, Alex expires in 25 days`, for each `expires` within 30 days and each `yearly` today or tomorrow, and none otherwise.
- **`daftar-cli ahead`** prints them, a line each: `path:line`, the day, the days left, the label; `--days N` in place of `ahead.months`; `--json` one array of `{path, line, day, days, kind, label, years}`, with `line` counted from 1 and 1 for a property. The MCP's `dates_ahead` gives the same, and `vault_brief` names the ones within 30 days and the expired.
- **Reading view:** the field is not drawn as text; it is a small calendar mark with the label and the day as its tooltip. The editor shows it as written.
- An empty page says how to write a field.

## 4. The reminder

A sixth kind of notification rule (`more-vault-settings.md` §5): `ahead`, a list of texts, each a whole number of days from 0 to 3650 (the settings have no list of numbers), in place of `heading`, `query`, `quiet_days`, `tonight` and `tracker`.

```toml
[notifications.rules.documents]
ahead = ["180", "60", "14", "1"]
at = "10:00"
```

It rings on a day when a date (of either kind) is exactly one of those numbers of days away. The title is `title`, else `Dates ahead`; the body `message`, else the first three as `<label> in N days` (`today`, `tomorrow`), joined with `, `. A click opens Dates Ahead.

## 5. Tests every app must have

Today is 2026-12-27.

1. `aFieldIsReadOnAnyLine`: `- **Expires:** 2030-02-10 [expires:: 2030-02-10 Residence card]` is that day, `Residence card`, once; a line with two fields gives two; `[Expires ::2030-02-10]` is read.
2. `aDayThatIsNotRealIsText`: `[expires:: 2030-02-30]` and `[expires:: soon]` give none.
3. `codeIsNotRead`: a field in a fence, in a code span, or in a `%%` comment gives none.
4. `aLabelIsNeverTheLine`: `# Alex Identity\n\n## Passport\n\n- Number X123 [expires:: 2030-03-15]` in `Identity/Alex Identity.md` is `Passport · Alex Identity`, and `X123` is nowhere in it.
5. `aYearlyDayComesAgain`: `1990-05-04` is 2027-05-04, 37 years; `1990-12-27` is today, 36 years; `2000-02-29` is 2027-02-28; `2027-03-01` is that day, with no years.
6. `expiredIsKeptApart`: 2026-12-26 is expired and 2026-12-27 is ahead; with `ahead.months = 12`, 2027-12-27 is listed and 2027-12-28 is not.
7. `aPropertyIsRead`: `---\nexpires: 2027-02-01\n---` in `House/Lease.md` is `Lease`.
8. `anAheadRuleRings`: with a date on 2027-01-10 and `ahead = ["14", "1"]` it rings on 2026-12-27, `Residence card in 14 days`, and not on 2026-12-28; `ahead = []`, `ahead = ["-1"]` or `ahead = ["soon"]` is no rule.
9. `howFarIsWhole`: 59 days is `in 59 days`, 60 days on from 2026-12-27 (2027-02-25) is `in 1 month`, 2027-02-27 is `in 2 months`.
