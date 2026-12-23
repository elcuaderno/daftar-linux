# Daftar for Linux. `just` lists the recipes.

default:
    @just --list

# The reader bundle, from web/src into crates/daftar/reader.
web:
    cd web && ([ -d node_modules ] || npm ci) && node build.mjs

# The Rust tests and the renderer's tests. WebKitGTK 6 is only for Linux, so a Mac leaves out the app crate.
test: web
    cargo test --workspace {{ if os() == "macos" { "--exclude daftar" } else { "" } }}
    cd web && node --test test/*.test.mjs

# The app's tests that need a display, each in a process, a display and a session bus of its own, since GTK keeps to the thread it started on. Only on Linux, with xvfb-run and dbus-run-session; `just test-display panda` runs those whose name has "panda".
test-display filter="": web
    #!/usr/bin/env bash
    set -euo pipefail
    # What a build prints goes to stderr, so the list is the tests alone.
    mapfile -t tests < <(cargo test -q -p daftar -- --ignored --list '{{filter}}' | sed -n 's/: test$//p')
    test ${#tests[@]} -gt 0 || { echo "no test needs a display"; exit 1; }
    out=$(mktemp)
    failed=()
    for name in "${tests[@]}"; do
      if timeout 120 xvfb-run -a -s "-screen 0 1440x900x24" dbus-run-session -- cargo test -q -p daftar -- --ignored --exact "$name" > "$out" 2>&1; then
        echo "ok      $name"
      else
        echo "FAILED  $name"
        cat "$out"
        failed+=("$name")
      fi
    done
    echo "$((${#tests[@]} - ${#failed[@]})) of ${#tests[@]} passed"
    test ${#failed[@]} -eq 0

# Formatting and clippy, as CI runs them. WebKitGTK 6 is only for Linux, so a Mac leaves out the app crate.
lint: web features-check
    cargo fmt --check
    cargo clippy --workspace {{ if os() == "macos" { "--exclude daftar " } else { "" } }}--all-targets -- -D warnings

# The table of docs/specs/README.md, written again from features.json and the other apps' copies of theirs.
features:
    node tools/features.mjs table

# This repository's features.json held to its code, tags and version, and the table to the files; no network.
features-check:
    node tools/features.mjs check
    node tools/features.mjs table --check

# The other apps' features.json, from the checkouts beside this one, else from GitHub's main, then the table. DAFTAR_MAC and DAFTAR_ANDROID name other checkouts, such as worktrees.
features-refresh:
    node tools/features.mjs refresh

# The core's slow paths timed on a made-up vault of 20,000 notes: the index, a tasks query, a rename of a much-linked note.
bench:
    cargo test --release -p daftar-core --test bench -- --ignored --nocapture

# Starts the app; `just run Notes/Inbox.md` opens that note.
run *args: web
    cargo run -p daftar -- {{args}}

# The release binaries: the app, with the reader built into it, and the CLI.
app: web
    cargo build --release -p daftar -p daftar-cli

# The command line, on the vault in the config file: `just cli tasks --due today`.
cli *args:
    cargo run -q -p daftar-cli -- {{args}}

# Installs the command line alone, which needs no GTK: ~/.local/bin/daftar-cli.
install-cli:
    cargo build --release -p daftar-cli
    install -Dm755 target/release/daftar-cli ~/.local/bin/daftar-cli

# Installs for this user: the binaries, the desktop entry, its metainfo, the icon and the licences of the fonts in the binary. The desktop's list of what opens a file or a link is made again, so `daftar:` links work at once.
install: app
    install -Dm755 target/release/daftar ~/.local/bin/daftar
    install -Dm755 target/release/daftar-cli ~/.local/bin/daftar-cli
    install -Dm644 data/me.parham1995.notes.desktop ~/.local/share/applications/me.parham1995.notes.desktop
    install -Dm644 data/me.parham1995.notes.png ~/.local/share/icons/hicolor/256x256/apps/me.parham1995.notes.png
    install -Dm644 data/me.parham1995.notes.metainfo.xml ~/.local/share/metainfo/me.parham1995.notes.metainfo.xml
    install -Dm644 web/src/fonts/literata/OFL.txt ~/.local/share/licenses/daftar/literata-OFL.txt
    install -Dm644 web/src/fonts/vazirmatn/OFL.txt ~/.local/share/licenses/daftar/vazirmatn-OFL.txt
    ! command -v update-desktop-database >/dev/null || update-desktop-database ~/.local/share/applications

# Cuts a release: `just release 0.2.0` sets the version everywhere, in features.json too, commits, tags and pushes. The tag's CI publishes the binaries, then starts the tap's bump and moves the AUR packages to them.
release version:
    #!/usr/bin/env bash
    set -euo pipefail
    test -z "$(git status --porcelain)" || { echo "commit your changes first"; exit 1; }
    old=$(cat VERSION)
    echo "{{version}}" > VERSION
    # perl, not sed -i: BSD sed on macOS reads -E as the backup suffix.
    perl -pi -e "s/^version = \"\Q$old\E\"/version = \"{{version}}\"/; s/daftar-core = \{ version = \"\Q$old\E\"/daftar-core = { version = \"{{version}}\"/" crates/*/Cargo.toml
    cargo update -q -w
    # What features.json has waiting for a release gets this version, and the table with it.
    node tools/features.mjs stamp . "{{version}}"
    git commit -qam "release v{{version}}"
    git tag -a "v{{version}}" -m "v{{version}}"
    git push -q origin HEAD "v{{version}}"

# Moves the AUR packages, daftar-bin and daftar-cli-bin, to the released VERSION, pushes them to the AUR and commits them here. The tag's CI runs it; by hand it needs your AUR SSH key, once the release's binaries are up.
aur: aur-update aur-push

# Moves packaging/aur's PKGBUILDs to a released version, VERSION by default, with new checksums and .SRCINFO. makepkg refuses to run as root.
aur-update version=`cat VERSION`:
    #!/usr/bin/env bash
    set -euo pipefail
    for pkg in daftar-bin daftar-cli-bin; do
      dir=packaging/aur/$pkg
      sed -i -E "s/^pkgver=.*/pkgver={{version}}/; s/^pkgrel=.*/pkgrel=1/" $dir/PKGBUILD
      (cd $dir && updpkgsums && makepkg --printsrcinfo > .SRCINFO && rm -f ./*.tar.gz LICENSE-*)
    done

# Pushes packaging/aur's PKGBUILDs to the AUR, which needs an AUR SSH key, and commits them here.
aur-push:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(sed -n 's/^pkgver=//p' packaging/aur/daftar-bin/PKGBUILD)
    for pkg in daftar-bin daftar-cli-bin; do
      dir=packaging/aur/$pkg
      work=$(mktemp -d)
      git clone -q "ssh://aur@aur.archlinux.org/$pkg.git" "$work"
      cp $dir/PKGBUILD $dir/.SRCINFO "$work"/
      git -C "$work" add PKGBUILD .SRCINFO
      git -C "$work" diff --cached --quiet || git -C "$work" commit -qm "$pkg $version"
      git -C "$work" push -q origin HEAD:master
      rm -rf "$work"
    done
    git add packaging/aur
    # A commit may have reached main since the tag.
    git diff --cached --quiet || { git commit -qm "aur: $version"; git pull -q --rebase; git push -q origin HEAD; }
