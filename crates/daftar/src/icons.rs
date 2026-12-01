//! The symbolic icons the app ships (`docs/specs/redesign.md`, 11.3): the
//! names its places use that Adwaita 49 no longer has, drawn here and put
//! on the icon theme's search path as unthemed icons, so a theme that has
//! its own still wins and one that has none draws these, never a broken
//! picture.

use std::path::{Path, PathBuf};

use gtk::{gdk, glib};

/// Each icon's name and its SVG, from `data/icons/`.
pub const BUNDLED: [(&str, &str); 5] = [
    ("mail-inbox-symbolic", include_str!("../../../data/icons/mail-inbox-symbolic.svg")),
    ("emblem-ok-symbolic", include_str!("../../../data/icons/emblem-ok-symbolic.svg")),
    ("briefcase-symbolic", include_str!("../../../data/icons/briefcase-symbolic.svg")),
    ("emblem-synchronizing-symbolic", include_str!("../../../data/icons/emblem-synchronizing-symbolic.svg")),
    ("emblem-important-symbolic", include_str!("../../../data/icons/emblem-important-symbolic.svg")),
];

/// Writes the icons to [folder] where they differ, and says where they are.
fn write_icons(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (name, svg) in BUNDLED {
        let file = folder.join(format!("{name}.svg"));
        if std::fs::read_to_string(&file).ok().as_deref() != Some(svg) {
            std::fs::write(&file, svg)?;
        }
    }
    Ok(())
}

/// The folder the icons are written to: the user's cache.
fn folder() -> PathBuf {
    glib::user_cache_dir().join("daftar").join("icons")
}

/// Puts the icons on [display]'s icon theme, once.
pub fn install(display: &gdk::Display) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let folder = folder();
    if write_icons(&folder).is_ok() {
        gtk::IconTheme::for_display(display).add_search_path(&folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_icon_is_a_small_symbolic_svg() {
        let folder = tempfile::tempdir().unwrap();
        write_icons(folder.path()).unwrap();
        for (name, svg) in BUNDLED {
            assert!(name.ends_with("-symbolic"), "{name}");
            assert!(svg.starts_with("<svg") && svg.contains("viewBox=\"0 0 16 16\""), "{name}");
            assert_eq!(std::fs::read_to_string(folder.path().join(format!("{name}.svg"))).unwrap(), svg);
        }
    }

    /// Every icon the places and the empty states name is found, by the
    /// theme or among the app's own (spec 11.3): none draws as a broken
    /// picture. Needs a display: `xvfb-run -a cargo test -p daftar --
    /// --ignored every_place_icon`.
    #[test]
    #[ignore = "needs a display"]
    fn every_place_icon_is_found() {
        gtk::init().unwrap();
        let display = gdk::Display::default().unwrap();
        install(&display);
        let theme = gtk::IconTheme::for_display(&display);
        for key in
            ["inbox", "today", "upcoming", "calendar", "ready", "waiting", "board", "epics", "jobs", "cards", "updates", "search", "vault"]
        {
            let name = crate::empty_state::icon_name(key);
            assert!(theme.has_icon(name), "{key}: {name}");
        }
        for name in ["emblem-synchronizing-symbolic", "emblem-important-symbolic", "briefcase-symbolic"] {
            assert!(theme.has_icon(name), "{name}");
        }
    }
}
