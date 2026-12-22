# Whether git may run in a vault

Shared by Daftar for Linux (Rust, `daftar-linux`) and macOS (Swift, `daftar-mac`). Android makes its own clones, so no config or hook in them comes from elsewhere.

`git clone` never brings a `.git/config` or a hook. A folder that came as an archive, on a disk or through a file sync brings its whole `.git`, and there `core.fsmonitor`, `core.sshCommand`, a filter or a hook runs a program at the first `git status`, before any note is read. So an app looks at the clone before it runs git in it, and asks the person once.

## 1. What is harmless

The app reads `git config --local --includes --list -z`, and the same with `--worktree` for a clone that has `extensions.worktreeConfig`, which runs nothing, and compares each entry with a list of harmless keys. The list is of what is harmless, not of what is dangerous: git gets new keys that name a program, and a key not on the list is asked about.

| Key | Harmless when |
| --- | --- |
| `core.*` that says how files, names and text are read (`repositoryformatversion`, `filemode`, `ignorecase`, `quotepath` and their like) | always |
| `core.fsmonitor` | it is `true` or `false`, which is git's own watcher. Any other value is a program. |
| `extensions.objectformat`, `extensions.refstorage` | always |
| `user.*`, `daftar.*` | always |
| `remote.<name>.fetch` | always |
| `remote.<name>.url`, `remote.<name>.pushurl` | it is an address of another computer, by `https`, `http`, `ssh`, `git` or `user@host:path`. A folder's path is not harmless: a push to it runs that folder's hooks here. Nor is `<helper>::…`, which runs a program. |
| `branch.<name>.merge`, `branch.<name>.rebase`, `branch.<name>.description` | always |
| `branch.<name>.remote`, `branch.<name>.pushremote`, `remote.pushdefault` | it is `.` or a remote with an address of its own. Any other name is a folder. |

An app may add a key to its own list when git runs no program for it, whatever its value (`pull.rebase`, `push.default`, `gc.auto`). A key that turns a check off (`core.protectHFS`, `http.sslVerify`), that points the work tree elsewhere (`core.worktree`) or that includes a file (`include.path`) is never on it.

Two more things of the clone are not harmless: a hook in its own hooks folder that git would run (executable, and not a `.sample`), and another repository inside the work tree, a submodule or not, since git runs a git of its own there by that repository's config.

## 2. The question

- With nothing found, nothing is asked and nothing is kept.
- Else the app shows what it found before it runs any git but `config` and `rev-parse`, and asks once. A value that may be a secret (`http.<url>.extraHeader`) is not shown.
- **Yes** is kept on the computer, in the app's state folder, by the vault's folder, never in the vault. It keeps hashes, not values, since a value may hold a password. A hook is kept with its text.
- **No** runs no git there. The app either opens the vault without git (macOS: no sync, no history, no status, and Settings asks again) or does not open it (Linux: the vault before stays).
- **What changed asks again**: a new key, another value, another text of a hook. What went away does not ask. A change the app writes itself on the person's word (the SSH key, the address) is trusted with it.
- **The vaults the app knew before it asked are trusted as they are.** On the first start of a version with this rule, each vault of the list in `config.toml` counts as answered with yes, so an update asks nobody about their own `core.hooksPath`. A state file that is there and cannot be read trusts none.
- **Linux asks only about a folder that is not in the list of vaults.** A vault of the list was opened there before, so a later change of its config or hooks does not ask, at a launch or at a change of vault, and there is no first start to remember.
- `daftar-cli` does not ask: it runs git as a terminal does. When an app runs it in a vault without git, it runs it with `GIT_DIR=/dev/null`.

macOS looks at a vault when it opens and before each sync and pull, so a change that arrives while the vault is open is asked about before the next sync. A shell or an editor that the person starts in the folder runs git by its own rules.

## 3. Tests every app has

Tests 6 and 7 are the Mac's, and so is the no that is kept in test 5: Linux does not open the folder.

1. `aPlainCloneAsksNothing`: what `git init`, `git clone` and the app's own settings write gives no question.
2. `whatCouldRunAProgramIsAsked`: `core.fsmonitor`, `core.sshCommand`, `core.hooksPath`, `credential.*.helper`, `filter.*.clean`, `include.path`, `url.*.insteadOf` and a key no list has are each named.
3. `aRemoteThatIsAFolderOrACommandIsAsked`: `/tmp/x.git`, `../x.git`, `file:///x.git` and `ext::sh -c x`.
4. `theCloneIsReadWithNothingRun`: a repository whose `core.fsmonitor` writes a marker file, with a hook: both are named and the marker is not there.
5. `anAnswerCoversWhatWasShown`: a new value asks again, a key that went does not, and a no is kept.
6. `theVaultsKnownBeforeTheQuestionAreTrustedAsTheyAre`.
7. The app opens such a vault and leaves no marker until the answer is yes.
