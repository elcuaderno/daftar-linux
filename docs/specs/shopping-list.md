# The shopping list: one note as a list for the shop

Shared by Daftar for macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`), and by `daftar-cli` (Rust, `daftar-linux`). What is marked (2026-12-31) is built on Android first; `features.json` says which app has it.

A shopping list is tasks with none of what a task has: no priority, no project, and a day only when a person wrote one. In the task lists each item is one more late task; in a shop the lists are too small to use with one hand. The setting names the note, and the app shows it for what it is.

## 1. The setting

`shopping.note`, a path in the vault; absent, there is no shopping list. A vault may set it.

- **The note's tasks are in none of the task lists and none of their counts** (2026-12-31), whatever days they have: Today with its Do today, Slipped and Waiting, Ready, Waiting, Upcoming, the board, the calendar's tasks, Plan Day, the guided review ([guided-review.md](guided-review.md)) and its lightest day, the counts of the places and the areas, the badge, the tasks widget, the morning digest, and the files New Task offers. What asks for tasks by name keeps them: a `tasks` block, a notification rule with a `query`, search, the note itself, and an epic's progress. An ID or a `⛔` of an item still resolves. Only the vault whose setting names the note leaves it out.
- **In `daftar-cli` and its MCP server** the lists are `tasks`, its `--ready`, `--waiting`, `--blocked` and `--upcoming`, `late`, `plan`, `agenda`, `ics`, `areas`, `brief`, the TUI's open tasks, and the tools of the same names. The weekly review leaves the items out too, but still names the ones to mend, as `check` does. What asks by name is `query`, `--id`, `--epic`, and a `--path` (the tools' `path`) that is the note's whole path, with its `.md` or without: a folder or the start of a path does not name it.
- **To buy** is the note's open tasks in the note's order, under their headings when it has more than one with open tasks.
- **Bought before** is the texts of the note's done tasks that are not to buy now, the most often bought first, then the last bought, then the text; the first 20.
- **Two texts are one item** when they are equal without case and with Arabic `ي` and `ك` as Persian `ی` and `ک`, and also (2026-12-31) with runs of white space as one space, with a zero-width non-joiner as a space, and without one part in round brackets at the end. `Soap (jabón)`, `soap` and `Soap (hand)` are one item; `Soap dish` is another. A text that is only brackets is compared whole. A text is compared as the note reads it, so `**Soap**` is `Soap`. What is written keeps its brackets.

## 2. Writing

- **A tick** is the tick of any task. The item stays where it is, struck through, until the page is closed, so a wrong tap is seen and taken back.
- **Add** writes `- [ ] <text> ➕ <today>` after the last task, with its indented lines, of the first heading that has tasks, or at the note's end after one blank line when it has none, unless a section is chosen. It has no ⏳, whatever `tasks.default_scheduled` says. A text that is to buy already, under any heading, adds nothing, and says so with the heading it is under. In a note with a code block that is not closed the item would be code, so it is refused: `A code block in Tasks/Shopping.md is not closed`.
- **A section** (2026-12-31) is a heading's text as the outline shows it: a shop, most often. It reaches to the next heading of any level. A chosen section takes the item after its last task, with that task's indented lines. With no task in it, the item goes after its last line that is not blank and one blank line, and one blank line stays before the next heading. When more than one heading has the text, it is the first with something to buy, else the last of them. When no heading has it, `## <section>` is made at the note's end, after one blank line and with one under it.
- **The sections offered** are the note's headings, each text once, in the note's order, without a first-level heading that has no task of its own, and a new one to type.
- **The section chosen at first** is that of the open item with the latest ➕, the last such item in the note when days are equal; an item with no ➕ is older than any other. With nothing to buy, or when that item is above every heading, none is chosen.
- **Several at once** are one write and one Undo, in the order given. An item that is there already, and a second of the same in what is given, are passed over. Nothing is written when none is left.
- **Move** takes an open item with its indented lines to the end of another section, found or made as for Add. Every byte of its text and days stays; an item that was under another loses its own indentation, and its lines lose as much. Moving to the section it is in changes nothing. An item that is not in the note any more, or not open, is refused. The heading it leaves stays. Where taking it out leaves two blank lines together, one goes, and the note ends in one line break.
- **Add with Move**: when a section is chosen, items that are to buy under another heading can be moved there in the same write.
- Tapping one of Bought before adds it, to the chosen section when there is one.
- The note is made when it is not there.

### 2.1 Text from another app (2026-12-31)

A list written to oneself in a chat arrives as one text. It becomes items by these rules, and the person sees them, and may change them, before anything is written. What is not certain is kept.

1. **One line is one item.** A line ends at `\n`, `\r\n`, `\r`, U+2028 or U+2029. A line is never split: not at a comma, a `،`, a `/` or an "and". The marks that only set a direction (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069) and U+FEFF are removed; U+00A0 and U+202F are spaces; the zero-width non-joiner stays. Lines are trimmed.
2. **Taken off the start of a line**, again and again until nothing more comes off:
    - `>` marks of a quote;
    - **a chat's prefix**: a stamp and the sender's name. A stamp has both a date (three groups of digits joined by `/`, `.` or `-`, the year first or last with 2 or 4 digits; in square brackets also two groups of 1 or 2 digits, the day and the month in either order) and a time (`H:MM`, seconds or not, and AM, PM, a.m., p.m., a. m., p. m., ق.ظ or ب.ظ or not), in either order, with a comma, a `،` or a space between, in Latin, Persian or Arabic digits. It is written `[stamp] Name: item`, or `stamp - Name: item` with `-` or `–`. The name is 1 to 60 characters without a colon, up to the first colon and space, or a colon at the line's end. With no such name the stamp alone is taken off;
    - **a list mark** with a space after it: `-`, `*`, `+`, `•`, `‣`, `◦`, `·`, `–`, `—`, or 1 to 3 digits and `.` or `)`;
    - **an empty box**: `[ ]`, `☐`, `▢`.
3. **Lines left out**: a line whose box is ticked (`[x]`, `[X]`, `☑`, `✅` or `✔` where the box would be), since it is bought; `Name, [stamp]` alone, which some chats put over a message; `<Media omitted>`; a line that starts with `On ` and ends with `wrote:`; a Markdown heading; a line with no letter and no digit.
4. **Taken off the end**: `<This message was edited>`, and a task's own marks (`➕ 2026-12-20`, `⏳ 2026-12-30`), so a list shared from Daftar does not carry two.
5. A line under a chat message with no prefix of its own is an item of its own.

These stay as they are: `[big] onions: 2`, `[2 kg] rice`, `Milk: 2 bottles`, `11:58 train ticket`, `30/12 party cups`, `12:30 - 2 lemons`, `1.5 L juice`, `2 kg rice`, `7up`, `3 eggs`, `-5 bags`, `salt, pepper`, `half-fat milk`, `Soap (jabón)`.

A subject that came with the text is not read. HTML is read, as text, only when there is no plain text.

## 3. How it is shown

- `go.shopping-list`, `daftar://open?path=shopping`: Android the drawer and a launcher shortcut, macOS the Go menu and the palette; offered only when the setting is there.
- Rows are at least 56 dp high with the whole row as the target, the add field at the top, and right to left as the text is. On Android the screen stays on while the page is open.
- **`daftar-cli shopping`** lists what is to buy, a line each; `--json` one array of `{line, text, section}`, with `line` counted from 1.
- **`daftar-cli shopping add <text>…`** adds one item, its words joined; with no text it reads a list from stdin by the rules of §2.1 and adds it in one write. `--section <heading>` chooses the section, made when it is not there; with none, none is chosen, since nobody sees an offer to change it. `--move`, only with `--section`, is Add with Move. It prints a line for each item, by tabs: the list, the item, and for one not added `there already, under <heading>` or `moved from <heading>`.
- **`daftar-cli shopping move <text>… --section <heading>`** moves the first item to buy that reads as the text. One that is not to buy is refused, and the exit status is 1.
- **The section** (2026-12-31) is named under the add field and changed there; the choice stays while the page is open. An item found under another heading is said with an action that moves it here. Holding a row offers the other sections to move it to.
- **Android's share sheet** (2026-12-31) offers **Shopping List** for text, only while the vault being read names the note and can be written. It shows the items of §2.1, one a line and editable, the section, and which are on the list already and where, with **Move them here** for those. Nothing is written before **Add**. With the app lock on it asks to unlock first, and a locked phone is never written from.
- **Android's widget** (2026-12-31) has what is to buy with a box each, the whole row as the target, under headings when more than one has something to buy or bought today, and a `+` that opens the same sheet empty. What was bought today stays, struck through, until the day ends, and a tap takes the tick back. In a vault that cannot be written it is a list with no box and no `+`.

## 4. Tests every app must have

The note is `## Food\n\n- [ ] Bread ➕ 2026-12-20\n- [x] Milk ✅ 2026-12-01\n- [x] milk ✅ 2026-12-10\n- [x] Rice ✅ 2026-12-12\n\n## House\n\n- [ ] Lamp\n`; today is 2026-12-27.

1. `whatIsToBuy`: Bread under Food, Lamp under House.
2. `boughtBefore`: milk, then Rice; with `- [ ] Milk` added, Rice alone.
3. `anItemHasNoDay`: adding `Eggs` puts `- [ ] Eggs ➕ 2026-12-27` after the Rice line, with `tasks.default_scheduled = 3` too.
4. `anItemIsAddedOnce`: adding ` bread ` changes nothing and says it is there; `كره` is there when `کره` is.
5. `aNewNote`: adding to a note that is not there makes `- [ ] Eggs ➕ 2026-12-27\n`.
6. `anItemKeepsItsLines`: in `## A\n\n- [ ] Bread\n    - brown\n\n## A\n\n- [ ] Lamp\n`, `Eggs` goes after `    - brown`.
7. `anOpenCodeBlockIsRefused`: adding to `` ```text\nx\n `` is refused.

From here on, (2026-12-31):

8. `theListsLeaveItOut`: `Tasks/Shopping.md`, named by the setting, has `- [ ] Lamp ⏳ 2026-12-01`, `- [ ] Rope 📅 2026-12-27`, `- [/] Paint` and `- [ ] Soap ⏳ 2026-12-29`; `Tasks/Home.md` has `- [ ] Call Sara ⏳ 2026-12-27`. Do today is Call Sara alone; Slipped, Waiting and Upcoming are empty; Ready is Call Sara; the lightest day is 2026-12-28 and stays so with two more items ⏳ 2026-12-28. With no setting all five are listed.
9. `onlyTheBracketsDiffer`: with `- [ ] Soap (jabón)`, each of `soap`, `Soap (hand)` and `SOAP  (jabón)` is there; `Soap dish` and `(jabón)` are not. `نیم‌کره` is there when `نیم کره` is.
10. `anItemGoesInItsSection`: `Eggs` in House ends the note with `- [ ] Lamp\n- [ ] Eggs ➕ 2026-12-27\n`; in Food it goes after the Rice line.
11. `anEmptySectionGetsABlankLine`: `Eggs` in Food of `## Food\n\n## House\n\n- [ ] Lamp\n` gives `## Food\n\n- [ ] Eggs ➕ 2026-12-27\n\n## House\n\n- [ ] Lamp\n`.
12. `aSectionThatIsNotThereIsMade`: `Soap` in `Corner shop` adds `\n## Corner shop\n\n- [ ] Soap ➕ 2026-12-27\n` to the note's end.
13. `twoSectionsOfOneName`: `Eggs` in A of `## A\n\n- [ ] Rice\n\n## A\n\n- [x] Lamp ✅ 2026-12-01\n` goes after Rice; with Rice done too, after Lamp.
14. `theSectionOfferedIsTheLastAddedTo`: Food; with `- [ ] Lamp ➕ 2026-12-20`, House; with nothing to buy, none.
15. `severalAreOneWrite`: `Eggs`, `bread`, `eggs (large)` and `Soap` in House add `- [ ] Eggs ➕ 2026-12-27` and `- [ ] Soap ➕ 2026-12-27` after Lamp; `Bread` alone changes nothing.
16. `anItemMovesWithItsLines`: Bread of `## A\n\n- [ ] Bread ➕ 2026-12-20 ⏳ 2026-12-30\n    - brown\n- [ ] Eggs\n\n## B\n\n- [ ] Lamp\n` moved to B gives `## A\n\n- [ ] Eggs\n\n## B\n\n- [ ] Lamp\n- [ ] Bread ➕ 2026-12-20 ⏳ 2026-12-30\n    - brown\n`. Moved to A it changes nothing.
17. `theHeadingItLeavesStays`: Eggs of `## A\n\n- [ ] Eggs\n\n## B\n\n- [ ] Lamp\n` moved to B gives `## A\n\n## B\n\n- [ ] Lamp\n- [ ] Eggs\n`; Lamp moved to A gives `## A\n\n- [ ] Eggs\n- [ ] Lamp\n\n## B\n`.
18. `anItemThatIsGoneIsNotMoved`: moving Tea, or Rice, which is bought, is refused.
19. `anItemUnderAnotherHeadingIsMovedByAdd`: `Bread` and `Eggs` in House with Move leave the three bought lines under Food and end the note with `- [ ] Lamp\n- [ ] Bread ➕ 2026-12-20\n- [ ] Eggs ➕ 2026-12-27\n`. Without Move only Eggs is added.
20. `aChatIsItsItems`: `[11:58, 30/12/2026] Sara Example: Eggs\nSoap (jabón)\n[11:59, 30/12/2026] Sara Example: Milk: 2 bottles` is `Eggs`, `Soap (jabón)`, `Milk: 2 bottles`. `[30/12/2026, 11:58:03] Sara: Eggs`, `30/12/2026, 11:58 - Sara: Eggs`, `12/30/26, 11:58 PM - Sara: Eggs` with a U+202F before PM, `[۱۱:۵۸، ۱۴۰۵/۱۰/۰۹] سارا: Eggs`, `[30/12, 11:58] Sara: Eggs`, `[12/30, 11:58 AM] Sara: Eggs`, `[۱۱:۵۸، ۱۰/۰۹] سارا: Eggs` and `Sara, [30/12/2026 11:58]\nEggs` are each `Eggs`.
21. `listMarksAreTakenOff`: `- Eggs\n* Milk\n• Rice\n1. Bread\n2) Soap\n- [ ] Lamp ➕ 2026-12-20 ⏳ 2026-12-30\n- [x] Tea ✅ 2026-12-01\n☐ Rope\n☑ Paint\n## Food\n---\n> Tape` is Eggs, Milk, Rice, Bread, Soap, Lamp, Rope, Tape.
22. `whatOnlyLooksLikeAPrefixStays`: every text of §2.1's last list is itself.
23. `sharedItemsAreReadOnce`: the items of tests 20 to 22, joined by line breaks and read again, are the same items.
