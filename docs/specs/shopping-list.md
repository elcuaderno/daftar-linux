# The shopping list: one note as a list for the shop

Shared by Daftar for macOS (Swift, `daftar-mac`) and Android (Kotlin, `daftar-android`), and by `daftar-cli` (Rust, `daftar-linux`).

A shopping list is tasks with none of what a task has: no day, no priority, no project. In the task lists each item is one more late task; in a shop the lists are too small to use with one hand. The setting names the note, and the app shows it for what it is.

## 1. The setting

`shopping.note`, a path in the vault; absent, there is no shopping list. A vault may set it.

- The note's tasks are left out of the guided review ([guided-review.md](guided-review.md)). The other lists keep them.
- **To buy** is the note's open tasks in the note's order, under their headings when it has more than one with open tasks.
- **Bought before** is the texts of the note's done tasks that are not to buy now, the most often bought first, then the last bought, then the text; the first 20. Two texts are one when they are equal without case and with Arabic `ي` and `ك` as Persian `ی` and `ک`.

## 2. Writing

- **A tick** is the tick of any task. The item stays where it is, struck through, until the page is closed, so a wrong tap is seen and taken back.
- **Add** writes `- [ ] <text> ➕ <today>` after the last task, with its indented lines, of the first heading that has tasks, or at the note's end after one blank line when it has none. It has no ⏳, whatever `tasks.default_scheduled` says. A text that is to buy already adds nothing, and says so. In a note with a code block that is not closed the item would be code, so it is refused: `A code block in Tasks/Shopping.md is not closed`.
- Tapping one of Bought before adds it.
- The note is made when it is not there.

## 3. How it is shown

- `go.shopping-list`, `daftar://open?path=shopping`: Android the drawer and a launcher shortcut, macOS the Go menu and the palette; offered only when the setting is there.
- Rows are at least 56 dp high with the whole row as the target, the add field at the top, and right to left as the text is. On Android the screen stays on while the page is open.
- **`daftar-cli shopping`** lists what is to buy, a line each; `--json` one array of `{line, text, section}`, with `line` counted from 1; `daftar-cli shopping add <text>…` adds.

## 4. Tests every app must have

The note is `## Food\n\n- [ ] Bread ➕ 2026-12-20\n- [x] Milk ✅ 2026-12-01\n- [x] milk ✅ 2026-12-10\n- [x] Rice ✅ 2026-12-12\n\n## House\n\n- [ ] Lamp\n`; today is 2026-12-27.

1. `whatIsToBuy`: Bread under Food, Lamp under House.
2. `boughtBefore`: milk, then Rice; with `- [ ] Milk` added, Rice alone.
3. `anItemHasNoDay`: adding `Eggs` puts `- [ ] Eggs ➕ 2026-12-27` after the Rice line, with `tasks.default_scheduled = 3` too.
4. `anItemIsAddedOnce`: adding ` bread ` changes nothing and says it is there; `كره` is there when `کره` is.
5. `aNewNote`: adding to a note that is not there makes `- [ ] Eggs ➕ 2026-12-27\n`.
6. `anItemKeepsItsLines`: in `## A\n\n- [ ] Bread\n    - brown\n\n## A\n\n- [ ] Lamp\n`, `Eggs` goes after `    - brown`.
7. `anOpenCodeBlockIsRefused`: adding to `` ```text\nx\n `` is refused.
