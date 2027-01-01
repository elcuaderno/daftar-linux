# Tonight's read: one note to read each night

Shared by Daftar for macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`), and by `daftar-cli` (Rust, `daftar-linux`). Nothing is written to the vault.

A vault gathers notes that nobody goes back to. Open Random Note finds one of them, when a person thinks of asking, and as easily a task file as an article. Tonight's read is for a habit: each night the app names one note from the folders the person chose, of a length that fits before sleep, and the home page and a notification show it. Every device names the same one.

## 1. The settings

```toml
[tonight]
folders = ["Learning"]
exclude = ["Learning/References"]
min_words = 600
max_words = 3000
```

| Key | Default | Value |
| --- | --- | --- |
| `tonight.folders` | `[]` | the folders the notes come from, each at any depth. Empty is off: nothing is picked or shown |
| `tonight.exclude` | `[]` | folders, or notes by their path, left out of those |
| `tonight.min_words` | `600` | 0 to 100000 |
| `tonight.max_words` | `3000` | 1 to 100000 |

- A folder is a path in the vault; spaces and `/` at its ends are taken off, and one that is empty then is no folder. `Learning` holds `Learning/Go.md` and not `Learning2/Go.md`. A path is compared as written, with case.
- With `min_words` over `max_words`, no note fits and nothing is picked.
- A vault may set each key (`vault-config.md`): it names notes of the vault and starts nothing.

## 2. The note of a night

**The night** is a date: the local date four hours ago. At 00:30 it is still the evening that began the day before, so a note begun before midnight stays; it turns over at 04:00.

**The candidates** are the vault's notes under `folders`, without those under `exclude`, without the folder notes (`X/X.md`, a note named as its folder, which is mostly a list of the others), as the drill's deck leaves them out, and without the hidden ones (`files.hidden`, the ignored files and the agents' files), as Open Random Note leaves them out. They stay out when hidden files are shown too, since that is a setting of one device. A note that cannot be read, or is not UTF-8, is passed over.

**The ring.** All numbers are unsigned 64-bit and wrap around.

1. A note's place is the FNV-1a hash (offset `0xcbf29ce484222325`, prime `0x100000001b3`) of the UTF-8 bytes of the night's year, a line feed, and the note's vault path: `2026\nLearning/Go.md`.
2. The notes are sorted by their place, and by path in byte order when two are equal.
3. The night's place is the days from 1970-01-01 to the night, times `0x9E3779B97F4A7C15`.
4. The order of the night starts at the first note whose place is the night's or after it, and goes on to the end and round from the start.

**The pick** is the first note in that order whose length fits: `min_words` ≤ words ≤ `max_words`. **Another** is the next one that fits, and so on; past the last it is the first again. A note is read only when the order comes to it, so a night costs a few files and not the folder.

Why a ring and not a random number: no state has to be kept or synced for two devices to agree, a new note changes a night only when it falls right at that night's place, and the step (the golden ratio) puts the nights of a year far from each other. On a real folder of 1,024 notes that fit, a year gave 340 different notes, and none came back within 95 nights. The year in the hash gives each year an order of its own, so a note that sits close behind another is not passed over for ever.

**The words** are the runs of letters, digits and marks, with an apostrophe (`'`, `’`) or a zero-width non-joiner inside one word: `[\p{L}\p{N}\p{M}]+(?:['’\x{200C}][\p{L}\p{N}\p{M}]+)*`. They are counted in the note's text without its front matter and without its fenced code blocks (the fence lines too). A fence is a line of at most three spaces, then three or more `` ` `` or `~`; it closes at a line of at most three spaces and as many or more of the same sign, with nothing after them but white space, or at the note's end. Front matter is a first line `---` up to the next line that is `---`; with no such line there is none.

**The minutes** are the words divided by 220, rounded half up, and at least 1.

## 3. Another one

The person may ask for another note. How many times they asked is kept on the device for that night and that vault, so the home page and the notification say the same; the next night starts at 0. It is not shared: another device still names the night's first note.

## 4. The home page

A card `Tonight's read` with the note's title, then its folder's name and `N min`, and a button `Another one`. A tap on the card opens the note. There is no card when the setting is off or when nothing fits.

The app does not say that a note was read, and keeps no count: an open note is not a read one. A habit tracker is the person's own.

### 4.1 The Today page

A desktop app shows the note on its Today page (`redesign.md` §7) too, since its home page is only there while no note is open.

- **The card** `Tonight's read` has the title, the folder's name, `N min` and `Another one`, as the home page's has. In the short layout it stands after Slipped and waiting, and in the full one after the job search; in both, the dates near and the links or the weekly review come after it.
- **The chip** `Tonight's read · N min` is the last of the chips under the summary, before the day's holidays, and scrolls to the card. Do today may list fifty tasks, and the card is under them.
- Neither is there when the home page has no card, nor under a focus: the note belongs to no area's work.
- Both pages name the same note, and `Another one` on one of them changes the other.

## 5. The notification

A fourth kind of notification rule (`notification-rules.md`, `more-vault-settings.md` §5):

```toml
[notifications.rules.read]
tonight = true
at = "22:30"
```

- `tonight` is `true`, in place of `heading`, `query` and `quiet_days`; any other value makes the rule ignored. `note` is not read. `days`, `title` and `message` are as in the other kinds.
- At `at`, it rings with the night's note. The title is `title`, else `Tonight's read`; the body is `message`, else `<the note's title> · N min`. A click opens the note.
- It does not ring when there is no note to name.
- An app that does not know the kind sees a rule with none of the kinds, and ignores it.

## 6. The title

The note's title is what the app's lists call it.

## 7. Tests every app must have

The notes of tests 3 to 5 are `Learning/A.md` to `Learning/H.md`, and each fits unless the test says otherwise.

1. `theNightTurnsOverAtFour`: 2026-12-27 00:30 and 03:59 are the night 2026-12-26; 04:00 is 2026-12-27.
2. `theHashIsFnv`: the place of `Learning/A.md` in 2026 is `0xf6966349f7793f6c`, and the place of the night 2026-12-26 is `0x24334e11daa9f751`.
3. `theOrderOfANight`: on 2026-12-26 the order is C, F, D, E, B, H, A, G, and on 2026-12-27 it starts with H.
4. `aNoteThatDoesNotFitIsPassedOver`: when the first of 2026-12-26 has 599 words, the pick is the second; Another gives the third, and after as many as there are notes that fit it is the second again.
5. `aNewNoteLeavesTheOrderOfTheOthers`: with `Learning/I.md` added, the others keep their order.
6. `theFoldersAreAPath`: `folders = ["/Learning/"]`, `exclude = ["Learning/References", "Learning/Fruits.md"]` takes `Learning/Go/Maps.md`, and not `Learning/Go/Go.md` (a folder note), `Learning2/X.md`, `Learning/References/X.md`, `Learning/Fruits.md` or `Tasks/X.md`.
7. `theWordsAreOfTheProse`: `---\ntags: a b c\n---\nDon't stop.\n\n` then a fence of `yaml` with `a: b` and then `می‌خواهم بروم` has 4 words. 1000 words are 5 minutes, 10 are 1.
8. `offWithNoFolders`: with no `folders` nothing is picked, and the rule does not ring.
9. `tonightOnToday` (an app with a Today page that shows it): with a note of 11 minutes the chip is `Tonight's read · 11 min` and goes to the card; with no note there is no chip and no card.
10. `aTonightRule`: `tonight = true` and `at = "22:30"` is a rule titled `Tonight's read`; `tonight = false`, or `tonight = true` beside `heading`, is none.
