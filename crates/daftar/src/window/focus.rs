//! The focus (`docs/specs/redesign.md`, section 6): one area, No area or
//! nothing, which narrows Today, Upcoming and the task views to the area's
//! tasks, the full-text search and the file tree to its notes. Each window has its own, kept in the state folder (never the
//! vault) a second after it changes; a new window starts with the one kept
//! last. The switcher is a menu button at the header bar's start, and the
//! Areas rows of the sidebar set it too.

use std::path::Path;

use adw::prelude::*;
use gtk::{gio, glib};

use daftar_core::{Scope, reading_places::state_file};

use super::Window;

/// The file the focus of the vault at [root] is kept in.
fn focus_file(root: &Path) -> std::path::PathBuf {
    state_file(root, "focus")
}

/// The focus kept in [file], by its id; `None` for none.
fn kept_focus(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json.get("focus").and_then(serde_json::Value::as_str).map(String::from)
}

/// Keeps [focus] in [file], or that there is none.
fn keep_focus(file: &Path, focus: Option<&Scope>) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, serde_json::json!({ "focus": focus.map(Scope::id) }).to_string())
}

impl Window {
    /// The focus actions: Focus on Area… opens the switcher, Clear Focus,
    /// one area's focus by its id (`none` is No area, empty clears), and
    /// an Areas row, whose second click clears the focus it set.
    pub(super) fn add_focus_actions(&self) {
        let open = gio::SimpleAction::new("focus", None);
        let this = self.clone();
        open.connect_activate(move |_, _| {
            if this.focus_button.is_visible() {
                this.focus_button.popup();
            }
        });
        self.window.add_action(&open);
        let clear = gio::SimpleAction::new("clear-focus", None);
        let this = self.clone();
        clear.connect_activate(move |_, _| this.set_focus(None));
        self.window.add_action(&clear);
        let area = gio::SimpleAction::new("focus-area", Some(glib::VariantTy::STRING));
        let this = self.clone();
        area.connect_activate(move |_, target| {
            let id = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            this.set_focus(this.scope_of(&id));
        });
        self.window.add_action(&area);
        let row = gio::SimpleAction::new("area-row", Some(glib::VariantTy::STRING));
        let this = self.clone();
        row.connect_activate(move |_, target| {
            let id = target.and_then(glib::Variant::get::<String>).unwrap_or_default();
            let scope = this.scope_of(&id);
            let focused = this.store.borrow().as_ref().and_then(|store| store.focus());
            if scope.is_some() && focused == scope {
                this.set_focus(None);
            } else {
                this.set_focus(scope);
                this.show_tasks();
            }
        });
        self.window.add_action(&row);
        // Show All Files: the focus no longer narrows the tree, until it changes.
        let all = gio::SimpleAction::new_stateful("show-all-files", None, &false.to_variant());
        let this = self.clone();
        all.connect_change_state(move |action, state| {
            let Some(all) = state.and_then(glib::Variant::get::<bool>) else { return };
            action.set_state(&all.to_variant());
            let Some(store) = this.store.borrow().clone() else { return };
            store.set_all_files(all);
            this.sidebar.set_tree(&store.tree());
        });
        self.window.add_action(&all);
    }

    fn scope_of(&self, id: &str) -> Option<Scope> {
        let store = self.store.borrow().clone()?;
        store.areas().kept(id)
    }

    /// The focus kept for this vault, read when the vault opens.
    pub(super) fn restore_focus(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        store.set_focus(kept_focus(&focus_file(&store.root)).and_then(|id| store.areas().kept(&id)));
        self.refresh_focus();
    }

    /// Sets the focus, keeps it a second later, and draws what it narrows again.
    pub(super) fn set_focus(&self, scope: Option<Scope>) {
        let Some(store) = self.store.borrow().clone() else { return };
        store.set_focus(scope);
        let (file, kept) = (focus_file(&store.root), store.focus());
        glib::timeout_add_seconds_local_once(1, move || {
            let _ = keep_focus(&file, kept.as_ref());
        });
        let said = store.focus_name().map_or_else(|| "Focus cleared".to_string(), |name| format!("Focus: {name}"));
        self.window.upcast_ref::<gtk::Widget>().announce(&said, gtk::AccessibleAnnouncementPriority::Medium);
        self.refresh_focus();
        self.sidebar.set_tree(&store.tree());
        self.redraw_page();
    }

    /// The switcher's label and menu, and whether it is shown at all: with
    /// no area in the vault there is no focus anywhere (section 2.5).
    pub(super) fn refresh_focus(&self) {
        let Some(store) = self.store.borrow().clone() else {
            self.focus_button.set_visible(false);
            self.sidebar.set_focused(false);
            return;
        };
        self.sidebar.set_focused(store.focus().is_some());
        if let Some(action) = self.window.lookup_action("show-all-files").and_downcast::<gio::SimpleAction>() {
            action.set_state(&store.all_files().to_variant());
        }
        let areas = store.areas();
        self.focus_button.set_visible(!areas.is_empty());
        if areas.is_empty() {
            return;
        }
        let focus = store.focus();
        let label = gtk::Label::new(Some(&store.focus_name().unwrap_or_else(|| "All Areas".into())));
        if let Some(Scope::Area(id)) = &focus
            && let Some(area) = areas.get(id)
        {
            label.add_css_class(&format!("t-{}", area.color));
            label.add_css_class("daftar-focus-name");
        }
        self.focus_button.set_child(Some(&label));
        let menu = gio::Menu::new();
        let all = gio::MenuItem::new(Some("All Areas"), None);
        all.set_action_and_target_value(Some("win.focus-area"), Some(&"".to_variant()));
        menu.append_item(&all);
        let (counts, none) = areas.open_counts(&store.listed_tasks(), &store.index(), &daftar_core::TaskStatuses::current());
        let list = gio::Menu::new();
        for (area, count) in areas.list().iter().zip(counts) {
            let title = if count > 0 { format!("{} · {count}", area.name) } else { area.name.clone() };
            let item = gio::MenuItem::new(Some(&title), None);
            item.set_action_and_target_value(Some("win.focus-area"), Some(&area.id.to_variant()));
            list.append_item(&item);
        }
        menu.append_section(None, &list);
        let other = gio::Menu::new();
        let title = if none > 0 { format!("No Area · {none}") } else { "No Area".into() };
        let item = gio::MenuItem::new(Some(&title), None);
        item.set_action_and_target_value(Some("win.focus-area"), Some(&"none".to_variant()));
        other.append_item(&item);
        menu.append_section(None, &other);
        self.focus_button.set_menu_model(Some(&menu));
    }

    /// The areas read again after `.daftar.toml` changed; a focus on an
    /// area that went is cleared, with no notice.
    pub(super) fn areas_changed(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        if store.reload_areas() {
            self.refresh_focus();
            self.sidebar.set_tree(&store.tree());
            self.redraw_page();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/specs/redesign.md, case 8 (the desktop's part): the focus is kept
    /// in the state folder by the vault, and the vault's `.daftar.toml` is
    /// never written.
    #[test]
    fn the_focus_is_kept_per_window() {
        let state = tempfile::tempdir().unwrap();
        let vault = tempfile::tempdir().unwrap();
        let toml = "[areas.hatchup]\ntasks = [\"Tasks/HatchUp.md\"]\n";
        std::fs::write(vault.path().join(".daftar.toml"), toml).unwrap();
        let file = state.path().join("daftar/focus-1.json");
        keep_focus(&file, Some(&Scope::Area("hatchup".into()))).unwrap();
        assert_eq!(kept_focus(&file).as_deref(), Some("hatchup"));
        keep_focus(&file, Some(&Scope::NoArea)).unwrap();
        assert_eq!(kept_focus(&file).as_deref(), Some("none"));
        keep_focus(&file, None).unwrap();
        assert_eq!(kept_focus(&file), None);
        assert_eq!(std::fs::read_to_string(vault.path().join(".daftar.toml")).unwrap(), toml);
        assert!(focus_file(vault.path()).to_string_lossy().contains("focus-"));
    }
}
