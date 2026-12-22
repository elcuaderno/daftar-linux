//! The symbolic icons the app ships (`docs/specs/redesign.md`, 11.3): the
//! names its places use that Adwaita 49 no longer has, drawn here and put
//! in a `hicolor` folder on the icon theme's search path. Every theme
//! inherits hicolor, so a theme that has its own still wins, and one that
//! has none draws these rather than a broken picture or the colored
//! legacy icon of the same name without `-symbolic`, which GTK falls back
//! to before an unthemed icon.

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

/// The symbolic icon of a place's icon key (section 11.3).
pub fn icon_name(key: &str) -> &'static str {
    match key {
        "inbox" => "mail-inbox-symbolic",
        "today" | "ready" => "emblem-ok-symbolic",
        "upcoming" | "calendar" => "x-office-calendar-symbolic",
        "waiting" => "avatar-default-symbolic",
        "board" => "checkbox-checked-symbolic",
        "epics" => "emoji-flags-symbolic",
        "jobs" => "briefcase-symbolic",
        "cards" => "view-paged-symbolic",
        "updates" => "starred-symbolic",
        "search" => "system-search-symbolic",
        _ => "folder-symbolic",
    }
}

/// Where in a search path's folder hicolor finds an icon.
const PLACE: &str = "hicolor/scalable/actions";

/// Writes the icons under [folder] where they differ.
fn write_icons(folder: &Path) -> std::io::Result<()> {
    let place = folder.join(PLACE);
    std::fs::create_dir_all(&place)?;
    for (name, svg) in BUNDLED {
        let file = place.join(format!("{name}.svg"));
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
            assert_eq!(std::fs::read_to_string(folder.path().join(PLACE).join(format!("{name}.svg"))).unwrap(), svg);
        }
    }

    /// Every icon the places name is found, by the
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
            let name = icon_name(key);
            assert!(theme.has_icon(name), "{key}: {name}");
        }
        // Settings' pages too, which name Adwaita's own.
        for (page, _) in daftar_core::settings_panes::pages(daftar_core::settings::Platform::Linux) {
            let icon = theme.lookup_icon(page.icon(), &[], 16, 1, gtk::TextDirection::Ltr, gtk::IconLookupFlags::empty());
            assert!(theme.has_icon(page.icon()) && icon.is_symbolic(), "{}", page.icon());
        }
        // Ours, not the colored legacy icon without `-symbolic`: it is drawn in the text's color.
        for (name, _) in BUNDLED {
            let icon = theme.lookup_icon(name, &[], 16, 1, gtk::TextDirection::Ltr, gtk::IconLookupFlags::empty());
            assert!(icon.is_symbolic(), "{name}: {:?}", icon.file().map(|f| gtk::prelude::FileExt::uri(&f)));
        }
    }
}
