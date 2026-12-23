# Old versions in a note's current state

The audit finds a current state older than the history under it (`memory-stale-status`). It cannot see a state that was never written again after a release: "`ship-cli` 1.9 is out", when 1.10 is. `daftar-cli check --versions <file>` compares the versions a note names as current with the real ones.

## Where the real versions come from

The caller gives them, in a JSON object of names, as the notes write them, to versions:

```json
{ "ship-cli": "1.10.0", "Ship for Sea": "3.1" }
```

A script makes it with what it trusts, for example `gh release view --json tagName -R <owner>/<name>` for each repository it knows. `check` asks no server and runs nothing.

A table in the vault's `.daftar.toml` was the other design, and is left out on purpose. A vault is text other people can write, so it must not say what the audit asks or runs; and a table that names the note or the property with the current version compares notes with notes, so it agrees when both are old. The `.daftar.toml` has no key for this check, the MCP server and the language server do not run it, and a run with no `--versions` prints what it printed before.

A file that cannot be read, is no such object, or has a value that is no version (`1.2`, `v1.2.3`, `1.2.3-rc1`) is an error, and the audit does not run.

## What is read

Only what a note says of now:

- its front matter, where `version:` is the version of the note's own subject when its title or an alias is one of the names;
- its introduction: from the front matter to the first heading (a title, `# Ship`, first of all is passed over) or the first dated entry;
- the paragraph that opens with `**Where it stands (YYYY-MM-DD):**`, wherever it is.

Dated entries, the other sections, code blocks, quotes and callouts (`>`), struck text, text in quotation marks and the archives of histories (`archived_from`) are left out: they are right to name an old version.

## What is an old version

- A name, whole and in the case the file has (`my-ship-cli` and `ship-cli-extra` are other names), then the version, with a space, `:`, `=` or `@` between, or `is`, `at`, `on`, `now`, `runs`, `version` or `release`; marks of emphasis, code, a link's end and a bracket may stand between. A version has two numbers or more. The longest name wins: `Ship for Sea 3.0` is not a version of `Sea`.
- It is old when its numbers are before the real ones, in as many as both have: `1.10` is not older than `1.10.4`. `1.10.0-rc1` is older than `1.10.0`. A newer one is not reported: the file is what is old then.
- **Not a claim of now**, and left out: a bound (`1.9 or later`, `1.9+`, `needs ship-cli 1.9`, `since`, `before`, `≥`), one end of a change (`1.9 → 1.10`, `from … to …`), a place in the past (`in ship-cli 1.9`, `as of`, `was`, `replaced`), an amount (`1.5 GB`), and any version in a sentence that gives a day (`ship-cli 1.9 was released on 2026-12-01`), which is as true today.

Each is a warning, `old-version`, on its line: `names ship-cli 1.9 as current, but 1.10.0 is out: write the state again`. `--strict`, `--json`, `[check.skip]` and given notes work as for the other warnings. Nothing is mended.

A name fits this check when the vault's owner follows its newest version: their own tools, the services they run. A language or a database that notes explain ("Go 1.22 changed the loop variable") does not, and is better left out of the file.

## Test cases

1. `ship-cli 1.9.2 is out.`, `` `ship-cli` v1.9 ``, `**ship-cli**: 1.9.2`, `[[Tools/ship-cli|ship-cli]] is at version 1.9.2` and `version: "1.9.2"` in `ship-cli.md` are each found with `1.10.0`.
2. None of the phrases left out above is found.
3. `ship-cli 1.9` in the introduction and in the state paragraph are found; under `## Setup` and in a `**2026-12-01**` entry they are not.
4. `[]`, `{"a": 1}` and `{"a": "latest"}` are errors.
