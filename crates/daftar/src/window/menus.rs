//! The window's menus from the command table (`docs/specs/redesign.md`,
//! sections 9 and 10): the primary menu on F10, the note menu (the header's
//! button, the note's crumb and a tab's context menu) and the New split
//! button, with the actions only they have: the shortcuts sheet, copying
//! the note's link and path, the bookmark's check mark, a new note with a
//! starting text, the editor's Format commands and a vault by its folder.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::{gio, glib};

use daftar_core::{Period, Vault};

use super::Window;
use crate::command_table::{self, item, title};

/// A section of [ids], each with its table title and action.
fn section(ids: &[&str], period: Period) -> gio::Menu {
    let part = gio::Menu::new();
    for id in ids {
        if let Some(action) = command_table::action_of(id) {
            part.append_item(&item(&title(id, period), action));
        }
    }
    part
}

/// The note menu (section 9.3), the same in the header, the note's crumb
/// and, with [tab], a tab's context menu, whose first section is the tab's.
/// Its commands act on the note on screen; Open in Neovide is there when
/// [neovide] is installed.
pub fn note_menu(tab: bool, neovide: bool) -> gio::Menu {
    let menu = gio::Menu::new();
    let day = Period::Day;
    if tab {
        menu.append_section(None, &section(&["file.close-tab"], day));
    }
    menu.append_section(None, &section(&["note.edit", "note.bookmark"], day));
    menu.append_section(None, &section(&["note.rename", "note.move", "note.extract", "note.trash"], day));
    let views: &[&str] = if neovide { &["note.history", "note.graph", "note.open-neovide"] } else { &["note.history", "note.graph"] };
    menu.append_section(None, &section(views, day));
    menu.append_section(None, &section(&["note.copy-link", "note.copy-path", "note.reveal", "note.export-pdf"], day));
    menu
}

/// The header's button for the note menu, beside Edit.
pub fn note_menu_button() -> gtk::MenuButton {
    gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text("Note Menu")
        .menu_model(&note_menu(false, super::extras::has_neovide()))
        .build()
}

/// Today's Note in a creation menu: the noun alone, by the vault's period
/// (`This Week's Note`).
pub fn todays_note_label(period: Period) -> String {
    let title = title("go.periodic-note", period);
    title.strip_prefix("Open ").unwrap_or(&title).to_string()
}

/// The New menu (section 10.2): New Note, New Task…, New Folder…, then
/// Capture… and Today's Note.
pub fn new_menu(period: Period) -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append_section(None, &section(&["file.new-note", "file.new-task", "file.new-folder"], period));
    let more = section(&["file.capture"], period);
    more.append_item(&item(&todays_note_label(period), "win.periodic"));
    menu.append_section(None, &more);
    menu
}

/// The New split button, at the start of the sidebar's header: New Note
/// in the current folder, and the other ways to create in its menu.
pub fn new_button() -> adw::SplitButton {
    let button = adw::SplitButton::builder()
        .icon_name("document-new-symbolic")
        .tooltip_text(command_table::tooltip("file.new-note"))
        .dropdown_tooltip("More ways to create")
        .action_name("win.new-note")
        .action_target(&"".to_variant())
        .menu_model(&new_menu(Period::Day))
        .build();
    button.upcast_ref::<gtk::Widget>().update_property(&[gtk::accessible::Property::Label("New Note")]);
    button
}

impl Window {
    /// The primary menu at the end of the header bar, opened by F10 too;
    /// its Switch Vault lists the vaults as they are when it opens.
    pub(super) fn primary_menu(&self) -> gtk::MenuButton {
        let button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .primary(true)
            .tooltip_text("Main Menu (F10)")
            .menu_model(&command_table::primary_menu(&gio::Menu::new()))
            .build();
        let settings = self.settings.clone();
        button.set_create_popup_func(move |button| {
            let vaults = gio::Menu::new();
            for entry in settings.borrow().vaults(&glib::home_dir()).entries() {
                let item = gio::MenuItem::new(Some(&entry.name), None);
                if !entry.in_use && !entry.is_missing() {
                    item.set_action_and_target_value(Some("win.switch-to"), Some(&entry.path.to_string_lossy().to_variant()));
                }
                vaults.append_item(&item);
            }
            button.set_menu_model(Some(&command_table::primary_menu(&vaults)));
        });
        button
    }

    /// The actions of the menus and the places.
    pub(super) fn add_menu_actions(&self) {
        for (name, run) in [
            ("shortcuts", Window::show_shortcuts as fn(&Window)),
            ("copy-link", Window::copy_link),
            ("copy-path", Window::copy_path),
            ("inbox", Window::show_inbox),
            ("inbox-note", Window::open_inbox),
            ("updates", Window::show_updates),
            ("upcoming", Window::show_upcoming),
            ("tasks", Window::show_tasks),
        ] {
            let action = gio::SimpleAction::new(name, None);
            let this = self.clone();
            action.connect_activate(move |_, _| run(&this));
            self.window.add_action(&action);
        }
        // Ctrl+D with its check mark: the note on screen bookmarked, or not.
        let bookmark = gio::SimpleAction::new_stateful("bookmark-note", None, &false.to_variant());
        let this = self.clone();
        bookmark.connect_activate(move |_, _| {
            let _ = WidgetExt::activate_action(&this.window, "win.bookmark", Some(&"".to_variant()));
            this.refresh_note_actions();
        });
        self.window.add_action(&bookmark);
        // An empty state's New Note: the folder, the name and the starting text.
        let new_note = gio::SimpleAction::new("new-note-from", Some(glib::VariantTy::STRING));
        let this = self.clone();
        new_note.connect_activate(move |_, target| {
            let target = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            let (folder, name, text) = crate::empty_state::read_new_note_target(&target);
            this.new_note(folder, name, text);
        });
        self.window.add_action(&new_note);
        // The Format and Structure commands, on the editor while it edits.
        let editor = gio::SimpleAction::new("editor", Some(glib::VariantTy::STRING));
        editor.set_enabled(false);
        let this = self.clone();
        editor.connect_activate(move |_, target| {
            let id = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            this.tab().editor.command(&id);
        });
        self.window.add_action(&editor);
        // The editor's keys follow the focus: in the terminal or a field they
        // are that widget's, never an edit of the note behind it.
        let this = self.clone();
        self.window.connect_focus_widget_notify(move |_| this.refresh_editor_action());
        let switch_to = gio::SimpleAction::new("switch-to", Some(glib::VariantTy::STRING));
        let this = self.clone();
        switch_to.connect_activate(move |_, target| {
            if let Some(folder) = target.and_then(glib::Variant::get::<String>) {
                this.switch_vault(PathBuf::from(folder));
            }
        });
        self.window.add_action(&switch_to);
    }

    /// The actions that follow the note on screen: the editor's commands
    /// while it edits (Neovim takes its own keys), and the bookmark's check.
    pub(super) fn refresh_note_actions(&self) {
        let tab = self.tab();
        self.refresh_editor_action();
        let bookmarked = match (tab.current(), self.store.borrow().as_ref()) {
            (Some(path), Some(store)) => store.bookmarks.borrow().contains(&path),
            _ => false,
        };
        if let Some(action) = self.window.lookup_action("bookmark-note").and_downcast::<gio::SimpleAction>() {
            action.set_state(&bookmarked.to_variant());
        }
    }

    /// `win.editor` on only while the built-in editor edits a writable
    /// vault and its text has the focus: a disabled action lets the key
    /// through to the widget that has it (the terminal's Ctrl+Shift+C and
    /// Ctrl+Shift+V, a field's Ctrl+K).
    fn refresh_editor_action(&self) {
        let tab = self.tab();
        if let Some(action) = self.window.lookup_action("editor").and_downcast::<gio::SimpleAction>() {
            action.set_enabled(tab.editing() && !tab.editor.is_neovim() && !self.read_only.get() && tab.editor.has_focus());
        }
    }

    /// Ctrl+?: the keys of every command, from the table.
    fn show_shortcuts(&self) {
        command_table::shortcuts_window(&self.window).present();
    }

    /// The note on screen's link, `[[Title]]`.
    fn copy_link(&self) {
        let Some(path) = self.tab().current().filter(|path| Vault::is_note(path)) else {
            self.notice("Open a note first.");
            return;
        };
        let link = format!("[[{}]]", Vault::title(&path));
        self.window.clipboard().set_text(&link);
        self.notice(&format!("Copied {link}"));
    }

    /// The note on screen's path in the vault.
    fn copy_path(&self) {
        let Some(path) = self.tab().current() else {
            self.notice("Open a note first.");
            return;
        };
        self.window.clipboard().set_text(&path);
        self.notice(&format!("Copied {path}"));
    }

    /// The New Note form for [folder], named [name], starting with [text]
    /// when no template is chosen.
    fn new_note(&self, folder: String, name: String, text: String) {
        let Some(store) = self.store.borrow().clone() else { return };
        let (this, toasts) = (self.clone(), self.toasts.clone());
        crate::files::present(
            &self.window,
            crate::files::Action::NewNote { folder, name, text },
            store,
            move |done| this.files_done(done),
            move |error| toasts.add_toast(crate::toast(&error)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(menu: &gio::Menu) -> Vec<Vec<(String, String)>> {
        (0..menu.n_items())
            .map(|section| {
                let part = menu.item_link(section, gio::MENU_LINK_SECTION).unwrap();
                (0..part.n_items())
                    .map(|at| {
                        let text =
                            |name: &str| part.item_attribute_value(at, name, None).and_then(|v| v.get::<String>()).unwrap_or_default();
                        (text(gio::MENU_ATTRIBUTE_LABEL), text(gio::MENU_ATTRIBUTE_ACTION))
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_new_menu_holds_the_five_commands() {
        let menu = labels(&new_menu(Period::Day));
        let names: Vec<&str> = menu.iter().flatten().map(|(label, _)| label.as_str()).collect();
        assert_eq!(names, ["New Note", "New Task…", "New Folder…", "Capture…", "Today's Note"]);
        let actions: Vec<&str> = menu.iter().flatten().map(|(_, action)| action.as_str()).collect();
        assert_eq!(actions, ["win.new-note", "win.new-task", "win.new-folder", "app.capture", "win.periodic"]);
        // Each is an action the window or the app has: the table's, or Today's Note's.
        for (label, action) in menu.iter().flatten() {
            let known = command_table::ACTIONS.iter().any(|(_, a)| a.split("::").next() == Some(action.as_str()));
            assert!(known, "{label}: {action}");
        }
        assert_eq!(menu.len(), 2, "a separator before Capture");
    }

    #[test]
    fn todays_note_is_named_by_its_period() {
        assert_eq!(title("go.periodic-note", Period::Day), "Open Today's Note");
        assert_eq!(todays_note_label(Period::Day), "Today's Note");
        assert_eq!(title("go.periodic-note", Period::Week), "Open This Week's Note");
        assert_eq!(todays_note_label(Period::Week), "This Week's Note");
        let weekly = labels(&new_menu(Period::Week));
        assert_eq!(weekly[1][1].0, "This Week's Note");
    }

    #[test]
    fn the_note_menu_matches_the_macs() {
        let menu = labels(&note_menu(false, false));
        let names: Vec<Vec<&str>> = menu.iter().map(|part| part.iter().map(|(label, _)| label.as_str()).collect()).collect();
        assert_eq!(
            names,
            [
                vec!["Edit Note", "Bookmark Note"],
                vec!["Rename Note…", "Move Note To…", "Extract Selection to New Note…", "Move Note to Trash…"],
                vec!["Show Note History", "Show Graph"],
                vec!["Copy Note Link", "Copy Note Path", "Show in Files", "Export Note as PDF…"],
            ]
        );
        let tab = labels(&note_menu(true, true));
        assert_eq!(tab[0][0].0, "Close Tab");
        assert_eq!(tab[3].last().map(|(label, _)| label.as_str()), Some("Open in Neovide"));
    }
}
