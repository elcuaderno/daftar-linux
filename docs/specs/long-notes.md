# Long notes: the archive of a history, and the word limit

A note that a person reads first and an agent reads again says what is so now at the top, and keeps a dated, append-only history under it. The history only grows, until most of the note is what was so a year ago. `daftar-cli archive-history` moves the old part to a note beside it, and the audit can say which notes are too long. Only the CLI does both; the apps show the archive as an ordinary note.

## 1. The history

- **The section** is the one heading named `History` (`--heading` names another), in any case, at any level, to the next heading of its level or above. No such heading, or two, is an error.
- **An entry** starts at a line whose first characters are a bold date: `**2026-12-08**`, `**2026-12-08 (evening)**`, `**2026-11-06 09:30 CET**`. It is the same rule as the audit's `memory-stale-status`. The entry is that line and all under it, blank lines too, to the next entry or the next heading: more paragraphs, lists, code blocks, callouts, tables, a block id on a line of its own.
- **No entry starts** in a code block, in a `%%` or `<!-- -->` comment, in a callout, or on an indented line.
- **What stays:** the text before the first entry, a heading in the section and the undated text under it, and an entry whose date is no day (`**2026-13-40**`). So a heading never moves. A paragraph with no date that follows an entry is that entry's.
- A code block or a comment that is never closed is an error: what it holds cannot be told from what follows it.

## 2. What moves

`daftar-cli archive-history <note> (--before <day> | --keep <n>) [--heading <text>] [--to <note>] [--dry-run]`

- `--before 2026-12-01` moves the entries dated before that day. `--keep 5` moves all but the five newest; of two entries of one day, the section's own order (newest first or last) says which is newer. One of the two is needed.
- **The archive** is `--to`, else the note that the section's `Older entries:` line links to, else `<note> <heading>.md` in the note's folder (`Ship History.md`).
- **A new archive** has the front matter `archived_from: "[[<note>]]"`, the section's heading as written, and the entries in the note's order.
- **An archive that is there** gets each entry at its day's place in the section of the same name, in the order that archive has (newest first or last), and the section is added at its end when it has none. Nothing else in it changes. An entry it holds already, byte for byte, is not added again.
- **The note** keeps one line for them, `Older entries: [[Ship History]]`, after the text before the first entry. A section that links to the archive there already gets no second one.
- **An entry is never changed**: each of its lines is in the archive byte for byte, with its line ending and the spaces at its end. Between entries there is one blank line.

## 3. Links

- A link from any note to a block that moved (`[[Ship#^paint]]`, `![[Ship#^paint]]`, `[x](Ship.md#^paint)`, by an alias too, and `[[#^paint]]` in the note itself) goes to the archive after, in the form it was written in, as links follow a moved note. A link to the note or to one of its headings stays.
- Since an entry is never changed, the command refuses, writes nothing and lists each place (`path:line`) when:
  - an entry links to a part of its own note that stays (`[[#Plan]]`, `[x](#plan)`), or names a block that moves by the note's name;
  - an entry's link, embed, `src`, `href` or link definition would go to another file from the archive's folder, which happens only when `--to` is in another folder;
  - a footnote or a link definition is on one side of the cut and used on the other, or the archive defines the same name;
  - a block id that moves is also on a block that stays, or on another in the archive;
  - a canvas or a bookmark names a block that moves, as this command does not write those files;
  - the new archive's name would take links that go to another note now.

## 4. Safety

- The command reads the files, works everything out, and checks that every entry is in the archive's new text and every other line in the note's, before it writes.
- It writes the archive first, then the notes whose links follow, and the note last. Each write reads its file again and refuses when it changed. When one fails, those before it are put back; a file that changed meanwhile is named and left as it is. So an entry can be in both notes after a crash, and never in none, and the next run adds nothing twice.
- `--dry-run` does all but the writes, refusals too. A read-only vault refuses the command without it.
- Prints `path:line`, a tab, the archive, a tab and the start of the entry, for each; then `links rewritten` (`would rewrite links`), a tab and the note, for each other note that changed. The counts go to stderr. Nothing to move is no error, and writes nothing.

## 5. The word limit

`note_words = 5000` under `[check]` in `.daftar.toml` (or in a profile such as `[audit]`, which wins) makes `daftar-cli check` warn of each note with more words than that, as `note-long` on line 1. There is no limit unless it is set. Words are what blanks separate, without the front matter. A note with `archived_from` in its front matter is long on purpose and is left out, and `[check.skip]` leaves out others.

## 6. Test cases

1. `--before 2026-12-01` on entries of 12-08, 11-20 and 11-06, newest first: the last two are in `Ship History.md` in that order, and the note has the first under `Older entries: [[Ship History]]`.
2. An entry with a list, a code block that holds `**2026-01-01**` and `## Not a heading`, a callout, a table and `^id` moves whole.
3. `--keep 2`, then `--keep 0`, for both orders and two entries of one day: the archive has all in the order the note had, each once. The same run again adds nothing.
4. `**2026-13-40**`, a sub-heading with undated text and the next section stay.
5. `[[Ship#^paint|the paint]]` in another note becomes `[[Ship History#^paint|the paint]]`; the same in a code span stays.
6. Each refusal of section 3 leaves every file as it was.
7. The note changed between the read and the write: the archive is not there after, and the notes with links are as they were.
8. CRLF line endings stay, and a note with no line break at its end gets none.
9. `note_words = 10`: a note of 11 words is a `note-long`, one of 10 is not, nor an archive of 50.
