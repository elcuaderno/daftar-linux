# The shared cases: task lines and repeat rules

The rules of a task line exist three times, in Rust, Swift and Kotlin, and an error in one of them can change a person's notes. The files here state the rules as data: an input and the exact result. Each app runs every case with its own core, so the three cannot drift apart unseen.

An expected result comes from a spec, never from what one app happens to print.

## Who runs them

| App | Runner | The cases |
| --- | --- | --- |
| Linux and `daftar-cli` | `crates/daftar-core/tests/cases.rs` | this folder |
| macOS | `Tests/DaftarCoreTests/SharedCasesTests.swift` | a copy in `Tests/Cases/` |
| Android | `core/markdown/src/test/kotlin/me/parham1995/notes/markdown/SharedCasesTest.kt` | a copy in `core/markdown/src/test/resources/cases/` |

`just cases` in `daftar-mac` and `daftar-android` takes the copy again from the sibling checkout `../daftar-linux`. A test there compares the copy byte for byte with the sibling checkout, and on CI with the folder that `SPEC_CASES` names: the workflow takes it from daftar-linux's branch of the same name, else from `main`. This is how `commands.json` is shared too.

## The format, version 1

One JSON file holds the cases of one kind:

```json
{
  "version": 1,
  "kind": "task-tick",
  "about": "What the file covers.",
  "statuses": [{"symbol": "r", "name": "In Review", "next": "x", "type": "IN_PROGRESS"}],
  "cases": [
    {
      "name": "tick/open",
      "spec": "task-reasons-and-statuses.md §3",
      "line": "- [ ] Ship it",
      "today": "2026-10-05",
      "expect": ["- [x] Ship it ✅ 2026-10-05"]
    }
  ]
}
```

- `version` is the version of this format. It changes when a kind or a key changes its meaning, not when a case is added.
- `statuses` are the vault's own statuses, added to the four that every vault has. A file with none leaves it out.
- `name` is unique over all the files and does not change, as a failing test reports it. `spec` says where the rule is written.
- Every day is `YYYY-MM-DD`, and `today` is always given. A runner never reads the clock.
- `expect` is `null` when the line is not a task, when nothing changes, or when a rule has no next day.

| Kind | Input | `expect` |
| --- | --- | --- |
| `task-read` | `line` | an object: `status`, `text`, and each of `created`, `start`, `scheduled`, `due`, `done`, `cancelled`, `priority` (the emoji), `recurring`, `id`, `depends_on` (a list), `reason`, `waiting`, `epic` that the line has; a part it lacks is left out |
| `task-tick` | `line`, `today` | the lines a click on the box leaves, the next occurrence first |
| `task-status` | `line`, `status`, `today`, and `reason` or `waiting` when one is given (an empty one clears it) | the lines the change leaves |
| `task-postpone` | `line`, `by` (`day`, `2days`, `3days`, `week`, `2weeks`, `month`), `today` | the line |
| `repeat-rule` | `rule` | `amount`, `unit` (`day`, `week`, `month`, `year`, `jalali_month`, `jalali_year`), `when_done` |
| `repeat-days` | `rule`, `from`, `today` | the next days: the first counts from `from` (from `today` for "when done"), and each later one from the day before it, ticked on that day |

A runner fails, and never skips, on a version, a kind or a key it does not know, on two cases with one name, and on a file with no case. It runs all the cases and reports the name of each one that fails.

## Adding a case

1. Write the rule in its spec first, when no spec has it.
2. Add the case here with a new name, and run `cargo test -p daftar-core --test cases`.
3. Run `just cases` and the tests in `daftar-mac` and `daftar-android`. Use a branch of one name in the three repositories, and merge this one first.

When the apps disagree, the spec decides, and the app that is wrong is mended. A case is never weakened to pass.

## Not decided yet

The apps do not agree on these, and no spec says who is right, so no case holds them. Each needs a line in a spec first:

- Persian digits in a date (`📅 ۲۰۲۶-۱۲-۰۵`) and in a list number.
- Postponing a task with more than one planned day, with only a start day, or that is closed.
- The order of the signifiers after a status change, when they were not in the Tasks plugin's order.
- Tags after the signifiers.
- `[X]` as read by the index, and `[X]` set to `x`.
- An `🆔` longer than 32 characters.
- A task in a quote or a callout.

## Next parts

- Links and quick add (`quick-add.md`).
- The precedence of a tasks query, `(a) OR (b) AND (c)`: macOS alone reads `AND` before `OR`, as the plugin does (daftar-mac `ec30413`).
- The heading `## C#`, which macOS alone reads as `C#` and not `C` (`3d974ee`).
- A heading after a line that starts with inline code, which macOS alone does not take for a fence (`f5d8a5c`).
