# Daftar task rules: a Jalali task's days in the Jalali calendar

Shared by Daftar for Linux (Rust, `daftar-linux`), macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`), and by the reader page (`web/src`, the Mac's and Linux's). It follows [Repeating by the Jalali calendar](jalali-recurrence.md).

A task that repeats by the Jalali calendar is a bill paid in Iran: an instalment due on the 12th of every Jalali month. Its person thinks of it as "the Dey instalment", not as "the one on 2 January". So the apps show the days of such a task in the Jalali calendar, `۱۲ دی ۱۴۰۵`, beside or in place of the Gregorian day. Nothing is written: the dates on the line stay Gregorian, as every date in the vault is.

## 1. Which tasks, which dates

- **A Jalali task** is a task whose `🔁` rule reads as a Jalali rule by `jalali-recurrence.md` §1: `every jalali month`, `every 3 jalali months when done`, `every jalali year`. A rule that is refused (`every jalali week`, `every jalali`) or a plain rule (`every month`) is not one. The task's status does not matter: a done Jalali task keeps its Jalali days, so the list of paid instalments says which months were paid.
- **Its planned days** are shown in the Jalali calendar: start `🛫`, scheduled `⏳` and due `📅`. The days that record what happened (created `➕`, done `✅`, cancelled `❌`) keep their usual look.
- This holds whatever `appearance.persian_calendar` says. That setting is about the whole app; this rule is about one task, whose rule says that it lives in Jalali months.

## 2. The text

`<day> <month> <year>`, one space between each, every digit Persian (`۰`–`۹`), with the month's Persian name (`فروردین` … `اسفند`, `daftar_core::jalali::MONTHS`), no weekday and no leading zero:

| Gregorian day | Shown |
| --- | --- |
| 2026-03-21 | `۱ فروردین ۱۴۰۵` |
| 2026-12-05 | `۱۴ آذر ۱۴۰۵` |
| 2027-01-02 | `۱۲ دی ۱۴۰۵` |
| 2027-03-01 | `۱۰ اسفند ۱۴۰۵` |
| 2025-03-20 | `۳۰ اسفند ۱۴۰۳` |

The text is right to left. Where it stands in a line that is left to right, it is set apart as a right-to-left run (`dir="rtl"` on the reader's chip, an isolate or its own label in a native view), so the day stays on the right of the month and the year on its left. The reader's CSS sets every chip left to right, so it lets a chip's own `dir="rtl"` win (`.query-date[dir="rtl"]`); without that, the chip read `۱۲ ۱۴۰۵ دی` (fixed in Mac 0.38.2 and Linux 0.39.1).

A Jalali task's `🔁` rule is shown in Persian too, from the parts of `jalali-recurrence.md` §1:

| Rule | Shown |
| --- | --- |
| `every jalali month` | `هر ماه شمسی` |
| `every 3 jalali months` | `هر ۳ ماه شمسی` |
| `every jalali year` | `هر سال شمسی` |
| `every jalali month when done` | `هر ماه شمسی، پس از انجام` |

A date that does not parse, or a day outside the calendar's range, is shown as it is shown today.

## 3. Where it is shown

- **The reader page** (`controls.js`'s `taskChip`): a planned day of a Jalali task is a chip whose text is the Jalali day in place of the relative day ("tomorrow", "12 Dec"). Everything else of the chip stays: its kind and icon, its colours (late, today, slipped), and its tooltip and screen-reader label, which keep the Gregorian day (`scheduled 2027-01-02`). The `🔁` chip shows §2's Persian rule, with the rule as written in its tooltip and label (`repeats every jalali month`). Every chip of a Jalali task is right to left (`dir="rtl"`), so it reads with the Persian line it sits in: the icon on the right, then the text. Its other days (`✅`, `❌`, `➕`) keep the relative day, said in Persian with Persian digits: `امروز`, `فردا`, `دیروز`, the weekday in the coming week (`جمعه`), the Jalali day after it (`۲۵ آذر`, with the year when it is not this Jalali year), and `۵ روز پیش`, `۵ هفته پیش`, `۶ ماه پیش` for a day that passed (`۵ روز تأخیر` for a late due day), rounded as the English chip rounds them. A task written in Persian (its first letter is Persian, Arabic or Hebrew: `isPersianText`) reads the same way whatever its rule: its chips are right to left and their relative days are in Persian (`۱۴ ماه پیش`), so an old `🔁 every month` instalment no longer shows `10 months ago` glued to its Persian words. Its planned days and its rule stay Gregorian (`every month`), since only a Jalali rule makes them Jalali. Any other task keeps its chips as they were. Android's reader shows the days as written, so this concerns only the desktop readers. The conversion is `web/src/jalali.js`, the port of `jalali.rs`.
- **A task's row in the app's lists** (Linux `task_rows.rs`; the Mac's and Android's rows of Today, Upcoming, Ready, Waiting and search): the row's day reads `⏳ ۱۲ دی ۱۴۰۵` in place of `⏳ 2027-01-02`, with the Gregorian day in its tooltip where the platform has tooltips.
- **Not** in the editor, the task form or `daftar-cli`: they show and take the dates as written.

## 4. In code

| | Linux | macOS | Android |
| --- | --- | --- | --- |
| The text of a day | `Jalali::date(day) -> String` | `Jalali.date(_ day: Day) -> String` | `Jalali.date(day: LocalDate): String` |
| Is it a Jalali task | `ParsedTask::repeats_by_jalali()` | `ParsedTask.repeatsByJalali` | `ParsedTask.repeatsByJalali` |
| The reader | `jalaliDate(iso)`, `jalaliRelativeDay(day, today)`, `isJalaliRule(rule)`, `isPersianText(text)` and `jalaliRuleText(rule)` in `web/src/jalali.js` | the same file | its own reader (`Blocks.kt`'s `TaskChips`), with `Jalali.ruleText(rule)` |

`repeats_by_jalali` is true when `recurring` parses (`Recurrence::parse`) to the unit `JalaliMonth` or `JalaliYear`.

## 5. Tests every app must have

- The five rows of §2's table.
- `repeats_by_jalali`, for a task line:

| Line | Jalali task |
| --- | --- |
| `- [ ] Pay 🔁 every jalali month ⏳ 2027-01-02` | yes |
| `- [x] Pay 🔁 Every 3 Jalali Months when done ⏳ 2027-01-02 ✅ 2027-01-02` | yes |
| `- [ ] Pay 🔁 every jalali year 📅 2027-03-20` | yes |
| `- [ ] Pay 🔁 every month ⏳ 2027-01-02` | no |
| `- [ ] Pay 🔁 every jalali week ⏳ 2027-01-02` | no |
| `- [ ] Pay ⏳ 2027-01-02` | no |

- The reader: `- [ ] Pay 🔁 every jalali month ⏳ 2027-01-02` draws a scheduled chip whose text is `۱۲ دی ۱۴۰۵`, with `dir="rtl"` and the label `scheduled 2027-01-02`, and a `🔁` chip `هر ماه شمسی` with `dir="rtl"` and the label `repeats every jalali month`; §2's rule table; the same line with `🔁 every month` draws the relative day and chips with no `dir`; a `✅` chip of a Jalali task draws the relative day, right to left, its words in a left-to-right run.
