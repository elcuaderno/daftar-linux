//! The command table on Linux (`docs/specs/redesign.md`, section 8): each
//! command the app has, mapped to the action that runs it, with the keys,
//! the titles and the shortcuts sheet all taken from
//! `docs/specs/commands.json` through `daftar_core::CommandTable`. Nothing
//! types a title or a key by hand.

use adw::prelude::*;
use gtk::gio;

use daftar_core::commands::Command;
use daftar_core::settings::Platform;
use daftar_core::{CommandTable, Period};

/// Each command Linux wires, by its id, and the action that runs it: a
/// window's `win.` action or the application's `app.` one, with its
/// target after `::` (`win.rename::` is the note on screen).
pub const ACTIONS: &[(&str, &str)] = &[
    ("go.back", "win.back"),
    ("go.forward", "win.forward"),
    ("go.inbox", "win.inbox"),
    ("go.today", "win.today"),
    ("go.upcoming", "win.upcoming"),
    ("go.tasks", "win.tasks"),
    ("go.ready", "win.ready"),
    ("go.waiting", "win.waiting"),
    ("go.board", "win.board"),
    ("go.epics", "win.epics"),
    ("go.focus", "win.focus"),
    ("go.clear-focus", "win.clear-focus"),
    ("go.updates", "win.updates"),
    ("go.home", "win.home"),
    ("go.periodic-note", "win.periodic"),
    ("go.previous-period", "win.periodic-previous"),
    ("go.next-period", "win.periodic-next"),
    ("go.random-note", "win.random-note"),
    ("go.quick-open", "win.quick-open"),
    ("go.command-palette", "win.commands"),
    ("file.new-note", "win.new-note::"),
    ("file.new-task", "win.new-task"),
    ("file.plan-day", "win.plan-day"),
    ("file.new-folder", "win.new-folder::"),
    ("file.capture", "app.capture"),
    ("file.open-scratchpad", "win.scratchpad"),
    ("file.new-tab", "win.new-tab"),
    ("file.close-tab", "win.close-tab"),
    ("file.new-window", "app.new-window"),
    ("file.clip", "win.clip"),
    ("file.save", "win.save"),
    ("file.open-vault", "win.open-vault"),
    ("file.forget-vault", "win.forget-vault"),
    ("file.sync", "win.sync"),
    ("file.pull", "win.pull"),
    ("file.conflicts", "win.conflicts"),
    ("note.edit", "win.edit"),
    ("note.bookmark", "win.bookmark-note"),
    ("note.rename", "win.rename::"),
    ("note.move", "win.move::"),
    ("note.extract", "win.extract"),
    ("note.trash", "win.trash::"),
    ("note.history", "win.history"),
    ("note.graph", "win.graph"),
    ("note.copy-link", "win.copy-link"),
    ("note.copy-path", "win.copy-path"),
    ("note.reveal", "win.reveal::"),
    ("note.open-neovide", "win.neovide"),
    ("note.export-pdf", "win.export-pdf"),
    ("note.mark-verified", "win.mark-verified"),
    ("edit.find", "win.find"),
    ("edit.find-next", "win.find-next"),
    ("edit.find-previous", "win.find-previous"),
    ("edit.replace-note", "win.replace-note"),
    ("edit.search-vault", "win.search"),
    ("edit.replace-vault", "win.replace-in-vault"),
    ("edit.rename-tag", "win.rename-tag::"),
    ("edit.paste-plain", "win.editor::edit.paste-plain"),
    ("edit.format-note", "win.format-note"),
    ("edit.read-aloud", "win.read-aloud"),
    ("format.bold", "win.editor::format.bold"),
    ("format.italic", "win.editor::format.italic"),
    ("format.highlight", "win.editor::format.highlight"),
    ("format.strikethrough", "win.editor::format.strikethrough"),
    ("format.code", "win.editor::format.code"),
    ("format.link", "win.editor::format.link"),
    ("format.heading-1", "win.editor::format.heading-1"),
    ("format.heading-2", "win.editor::format.heading-2"),
    ("format.heading-3", "win.editor::format.heading-3"),
    ("format.heading-4", "win.editor::format.heading-4"),
    ("format.heading-5", "win.editor::format.heading-5"),
    ("format.heading-6", "win.editor::format.heading-6"),
    ("format.body", "win.editor::format.body"),
    ("format.toggle-task", "win.editor::format.toggle-task"),
    ("format.line-up", "win.editor::format.line-up"),
    ("format.line-down", "win.editor::format.line-down"),
    ("format.duplicate-line", "win.editor::format.duplicate-line"),
    ("format.duplicate-line-up", "win.editor::format.duplicate-line-up"),
    ("format.delete-line", "win.editor::format.delete-line"),
    ("structure.section-up", "win.editor::structure.section-up"),
    ("structure.section-down", "win.editor::structure.section-down"),
    ("structure.sort-headings", "win.sort-headings::"),
    ("structure.sort-tasks", "win.sort-tasks"),
    ("view.sidebar", "win.sidebar"),
    ("view.inspector", "win.inspector"),
    ("view.terminal", "win.terminal"),
    ("view.problems", "win.problems"),
    ("view.split", "win.split"),
    ("view.other-pane", "win.other-pane"),
    ("view.hidden-files", "win.show-hidden"),
    ("view.focus-mode", "win.focus-mode"),
    ("view.zoom-in", "win.bigger-text"),
    ("view.zoom-out", "win.smaller-text"),
    ("view.actual-size", "win.actual-size"),
    ("help.shortcuts", "win.shortcuts"),
    ("app.settings", "win.preferences"),
    ("app.about", "app.about"),
    ("help.github", "app.github"),
    ("app.quit", "app.quit"),
];

/// The table this build carries.
pub fn table() -> &'static CommandTable {
    CommandTable::shipped()
}

/// The action of the command [id], when Linux wires it.
pub fn action_of(id: &str) -> Option<&'static str> {
    ACTIONS.iter().find(|(command, _)| *command == id).map(|(_, action)| *action)
}

/// The command [id] of the table; every id the app names is there.
pub fn command(id: &str) -> &'static Command {
    table().get(id).unwrap_or_else(|| panic!("{id} is not in docs/specs/commands.json"))
}

/// The title the app shows for [id], in a vault whose notes are by [period].
pub fn title(id: &str, period: Period) -> String {
    let command = command(id);
    if id == "go.periodic-note" { command.title_for(period).to_string() } else { command.title_on(Platform::Linux).to_string() }
}

/// Every command's keys, as the table has them, on [app]: the accelerators
/// of each action, and nothing typed by hand.
pub fn install_accels(app: &impl IsA<gtk::Application>) {
    for (id, action) in ACTIONS {
        let keys: Vec<&str> = command(id).keys(Platform::Linux).iter().map(String::as_str).collect();
        app.set_accels_for_action(action, &keys);
    }
}

/// [accel] as a person reads it: `Ctrl+Shift+N`, `Alt+Page Up`, `F2`.
pub fn key_label(accel: &str) -> String {
    let mut out = String::new();
    let mut rest = accel;
    let mut held: Vec<&str> = Vec::new();
    while let Some(after) = rest.strip_prefix('<') {
        let Some((modifier, tail)) = after.split_once('>') else { break };
        // A modifier it has no word for (`<Meta>`) is passed over, never read again.
        rest = tail;
        held.push(match modifier.to_lowercase().as_str() {
            "ctrl" | "control" | "primary" => "Ctrl",
            "alt" | "mod1" => "Alt",
            "shift" => "Shift",
            "super" => "Super",
            _ => continue,
        });
    }
    for modifier in ["Ctrl", "Alt", "Shift", "Super"] {
        if held.contains(&modifier) {
            out.push_str(modifier);
            out.push('+');
        }
    }
    let key = match rest {
        "bracketleft" => "[".to_string(),
        "bracketright" => "]".to_string(),
        "backslash" => "\\".to_string(),
        "grave" => "`".to_string(),
        "period" => ".".to_string(),
        "greater" => ">".to_string(),
        "comma" => ",".to_string(),
        "question" => "?".to_string(),
        "plus" => "+".to_string(),
        "equal" => "=".to_string(),
        "minus" => "-".to_string(),
        key if key.chars().count() == 1 => key.to_uppercase(),
        key => key.replace('_', " "),
    };
    out.push_str(&key);
    out
}

/// The first key of [action] on [app], as a person reads it; empty with none.
pub fn keys_of(app: &impl IsA<gtk::Application>, action: &str) -> String {
    app.accels_for_action(action).first().map_or_default(|accel| key_label(accel))
}

/// A button's tooltip for [id]: its title, and its key in parentheses
/// (`Go Back (Ctrl+[)`), read from the table.
pub fn tooltip(id: &str) -> String {
    let command = command(id);
    match command.keys(Platform::Linux).first() {
        Some(key) => format!("{} ({})", command.title_on(Platform::Linux), key_label(key)),
        None => command.title_on(Platform::Linux).to_string(),
    }
}

/// The keys a page has of its own, which the sheet lists after the table's
/// groups as "On a Page"; the duplicate check does not read them.
const PAGE_KEYS: &[(&str, &str)] = &[
    ("h j k l", "Move between cards on a board"),
    ("<Shift>Left <Shift>Right", "Move a card to the next column"),
    ("space", "Tick the task"),
    ("Return", "Edit the task"),
    ("o", "Open the task's note"),
    ("p", "Postpone the task"),
];

/// The rows of the shortcuts sheet, by group: (group, [(title, keys joined by a space)]).
pub fn sheet_rows() -> Vec<(String, Vec<(String, String)>)> {
    let mut rows: Vec<(String, Vec<(String, String)>)> = table()
        .sheet(Platform::Linux)
        .into_iter()
        .map(|(group, commands)| {
            let shown = commands.iter().map(|c| (c.title_on(Platform::Linux).to_string(), c.keys(Platform::Linux).join(" "))).collect();
            (group.to_string(), shown)
        })
        .collect();
    rows.push(("On a Page".into(), PAGE_KEYS.iter().map(|(keys, title)| ((*title).to_string(), (*keys).to_string())).collect()));
    rows
}

/// The shortcuts sheet (Ctrl+?), built from the table: one section, a
/// group per table group in the table's order, and a shortcut per command
/// that has a key on Linux and is not for later. GtkShortcutsWindow until
/// libadwaita 1.8's AdwShortcutsDialog is the floor.
pub fn shortcuts_window(parent: &impl IsA<gtk::Window>) -> gtk::ShortcutsWindow {
    let section = gtk::ShortcutsSection::builder().section_name("shortcuts").build();
    for (group, rows) in sheet_rows() {
        let shown = gtk::ShortcutsGroup::builder().title(group).build();
        for (title, keys) in rows {
            shown.add_shortcut(&gtk::ShortcutsShortcut::builder().title(title).accelerator(keys).build());
        }
        section.add_group(&shown);
    }
    let window = gtk::ShortcutsWindow::builder().transient_for(parent).modal(true).build();
    window.add_section(&section);
    window
}

/// The primary menu's model (section 9.2): New Window; the vaults; hidden
/// files and sync; Settings, the shortcuts and About.
pub fn primary_menu(vaults: &gio::Menu) -> gio::Menu {
    let menu = gio::Menu::new();
    let section = |ids: &[&str]| {
        let part = gio::Menu::new();
        for id in ids {
            if let Some(action) = action_of(id) {
                part.append_item(&item(&title(id, Period::Day), action));
            }
        }
        part
    };
    menu.append_section(None, &section(&["file.new-window"]));
    let vault = section(&["file.open-vault"]);
    vault.append_submenu(Some("Switch Vault"), vaults);
    vault.append_item(&item(&title("file.forget-vault", Period::Day), "win.forget-vault"));
    menu.append_section(None, &vault);
    menu.append_section(None, &section(&["view.hidden-files", "file.sync"]));
    menu.append_section(None, &section(&["app.settings", "help.shortcuts", "app.about"]));
    menu
}

/// A menu item for [action], with its target when it has one after `::`.
pub fn item(label: &str, action: &str) -> gio::MenuItem {
    match action.split_once("::") {
        Some((name, target)) => {
            let item = gio::MenuItem::new(Some(label), None);
            item.set_action_and_target_value(Some(name), Some(&target.to_variant()));
            item
        }
        None => gio::MenuItem::new(Some(label), Some(action)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wired_command_has_an_action_and_no_other() {
        let wired = table().wired(Platform::Linux);
        let mapped: Vec<&str> = ACTIONS.iter().map(|(id, _)| *id).collect();
        assert_eq!(mapped, wired, "ACTIONS is the table's Linux commands, in its order");
        let mut actions: Vec<&str> = ACTIONS.iter().map(|(_, action)| *action).collect();
        actions.sort_unstable();
        actions.dedup();
        assert_eq!(actions.len(), ACTIONS.len(), "two commands share an action");
    }

    #[test]
    fn a_key_reads_as_its_menu_writes_it() {
        assert_eq!(key_label("<Ctrl><Shift>n"), "Ctrl+Shift+N");
        assert_eq!(key_label("<Alt>Page_Up"), "Alt+Page Up");
        assert_eq!(key_label("F2"), "F2");
        assert_eq!(key_label("<Ctrl>bracketleft"), "Ctrl+[");
        // A modifier with no word is left out, and the label still ends.
        assert_eq!(key_label("<Meta><Ctrl>k"), "Ctrl+K");
        assert_eq!(tooltip("go.back"), "Go Back (Ctrl+[)");
        assert_eq!(tooltip("file.capture"), "Capture…");
        assert_eq!(title("go.periodic-note", Period::Week), "Open This Week's Note");
    }

    #[test]
    fn the_primary_menu_holds_the_spec_items() {
        let menu = primary_menu(&gio::Menu::new());
        let labels: Vec<Vec<String>> = (0..menu.n_items())
            .map(|section| {
                let part = menu.item_link(section, gio::MENU_LINK_SECTION).unwrap();
                (0..part.n_items())
                    .map(|at| {
                        part.item_attribute_value(at, gio::MENU_ATTRIBUTE_LABEL, None).and_then(|v| v.get::<String>()).unwrap_or_default()
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            labels,
            [
                vec!["New Window".to_string()],
                vec!["Open Vault…".into(), "Switch Vault".into(), "Forget Vault…".into()],
                vec!["Show Hidden Files".into(), "Sync Now".into()],
                vec!["Open Settings".into(), "Show Keyboard Shortcuts".into(), "About Daftar".into()],
            ]
        );
    }

    /// Needs a display: `xvfb-run -a cargo test -p daftar -- --ignored
    /// the_app_wires_every_command_it_has`, alone, as GTK keeps to the
    /// thread that started it.
    #[test]
    #[ignore = "needs a display"]
    fn the_app_wires_every_command_it_has() {
        gtk::init().unwrap();
        let app = gtk::Application::new(Some("me.parham1995.notes.WiringTest"), gio::ApplicationFlags::NON_UNIQUE);
        install_accels(&app);
        for id in table().wired(Platform::Linux) {
            let action = action_of(id).unwrap_or_else(|| panic!("{id} has no action"));
            let keys: Vec<String> = app
                .accels_for_action(action)
                .iter()
                .map(|accel| {
                    let (key, mods) = gtk::accelerator_parse(accel).unwrap();
                    gtk::accelerator_name(key, mods).to_string()
                })
                .collect();
            let wanted: Vec<String> = command(id)
                .keys(Platform::Linux)
                .iter()
                .map(|accel| {
                    let (key, mods) = gtk::accelerator_parse(accel).unwrap();
                    gtk::accelerator_name(key, mods).to_string()
                })
                .collect();
            assert_eq!(keys, wanted, "{id}");
        }
        // The keys that moved do nothing at their old place.
        for old in ["<Ctrl><Alt>t", "<Ctrl><Alt>Left", "<Ctrl><Alt>Right", "<Ctrl>r", "<Ctrl><Shift>s", "<Ctrl><Alt>Up"] {
            assert!(app.actions_for_accel(old).is_empty(), "{old}");
        }
    }

    /// An accelerator's modifiers as a sorted list and its key, in small
    /// letters, with GTK's `<Control>` and `<Primary>` read as `<Ctrl>`.
    fn written(accel: &str) -> (Vec<String>, String) {
        let mut modifiers = Vec::new();
        let mut rest = accel;
        while let Some((modifier, tail)) = rest.strip_prefix('<').and_then(|after| after.split_once('>')) {
            let modifier = modifier.to_lowercase();
            modifiers.push(if modifier == "control" || modifier == "primary" { "ctrl".to_string() } else { modifier });
            rest = tail;
        }
        modifiers.sort();
        (modifiers, rest.to_lowercase())
    }

    /// Tests 27 and 29 as GTK reads the keys: every Linux key of the table
    /// is an accelerator, written as GTK writes it up to the letter's case
    /// and GTK's own name for Ctrl, and no two rows parse to one key.
    #[test]
    #[ignore = "needs a display"]
    fn no_two_commands_share_a_key_as_gtk_reads_it() {
        gtk::init().unwrap();
        let mut taken: Vec<((gtk::gdk::Key, gtk::gdk::ModifierType), &str)> = Vec::new();
        for c in &table().commands {
            for key in c.keys(Platform::Linux) {
                let parsed = gtk::accelerator_parse(key).unwrap_or_else(|| panic!("{key} of {} is no accelerator", c.id));
                let name = gtk::accelerator_name(parsed.0, parsed.1).to_string();
                assert_eq!(written(&name), written(key), "{} writes {key}, GTK {name}", c.id);
                if let Some((_, other)) = taken.iter().find(|(combo, _)| *combo == parsed) {
                    panic!("{key} is {} and {other}", c.id);
                }
                taken.push((parsed, &c.id));
            }
        }
        for gnome in ["<Ctrl><Alt>t", "<Ctrl><Alt>Left", "<Ctrl><Alt>Right", "<Ctrl><Alt>Up", "<Ctrl><Alt>Down"] {
            let parsed = gtk::accelerator_parse(gnome).unwrap();
            assert!(!taken.iter().any(|(combo, _)| *combo == parsed), "{gnome}");
        }
    }

    #[test]
    #[ignore = "needs a display"]
    fn the_shortcuts_sheet_lists_every_keyed_command() {
        gtk::init().unwrap();
        let rows = sheet_rows();
        let groups: Vec<&str> = rows.iter().map(|(group, _)| group.as_str()).collect();
        let order: Vec<&str> = table().groups.iter().map(String::as_str).filter(|g| groups.contains(g)).chain(["On a Page"]).collect();
        assert_eq!(groups, order);
        let shown: Vec<&str> = rows
            .iter()
            .filter(|(group, _)| group != "On a Page")
            .flat_map(|(_, rows)| rows.iter().map(|(title, _)| title.as_str()))
            .collect();
        let keyed = table().commands.iter().filter(|c| !c.keys(Platform::Linux).is_empty() && !c.is_later(Platform::Linux)).count();
        assert_eq!(shown.len(), keyed);
        assert!(shown.contains(&"Go to Upcoming") && !shown.contains(&"Go to Job Search"));
        // Every row is an accelerator GTK reads.
        for (_, rows) in &rows[..rows.len() - 1] {
            for (title, keys) in rows {
                for key in keys.split(' ') {
                    assert!(gtk::accelerator_parse(key).is_some(), "{title}: {key}");
                }
            }
        }
        let window = gtk::Window::new();
        let sheet = shortcuts_window(&window);
        assert!(sheet.first_child().is_some());
    }
}
