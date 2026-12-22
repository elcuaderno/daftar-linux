//! The fonts the app ships (`docs/specs/look.md`, "Typeface"): Literata for
//! a note's title and headings, Vazirmatn for Persian. They come with the
//! reader page (`web/src/fonts`) and so are in the binary: every way the app comes (a release archive, the AUR, `cargo
//! run`) has them, and the person installs nothing.
//!
//! Pango and fontconfig load a font from a file only, so the fonts are
//! written to the user's cache and added to this app's font map; no other
//! app sees them. WebKit draws the reader in another process, which this
//! font map does not reach: the page loads the same files from
//! `daftar://reader/fonts/`.

use std::path::{Path, PathBuf};

use gtk::glib;
use gtk::pango::prelude::*;

/// Each font's file in the reader's bundle.
const FONTS: [&str; 3] = ["literata/Literata.ttf", "literata/Literata-Italic.ttf", "vazirmatn/Vazirmatn.ttf"];

/// The licence that goes with each font, wherever its file does.
const LICENCES: [&str; 2] = ["literata/OFL.txt", "vazirmatn/OFL.txt"];

/// The bytes of [file] of the bundle's fonts.
fn data(file: &str) -> std::io::Result<&'static [u8]> {
    crate::reader::bundled(&format!("fonts/{file}")).ok_or_else(|| std::io::Error::other(format!("{file} is not in the reader's bundle")))
}

/// Writes the fonts and their licences in [folder] where they differ, and
/// answers the fonts' files. Each is put in place whole: a Daftar that
/// runs already may have the old one mapped.
fn write_fonts(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    for name in FONTS.iter().chain(&LICENCES) {
        let (file, data) = (folder.join(name), data(name)?);
        if std::fs::read(&file).ok().as_deref() != Some(data) {
            std::fs::create_dir_all(file.parent().unwrap_or(folder))?;
            let temporary = folder.join(format!("{}.daftar-tmp", std::process::id()));
            std::fs::write(&temporary, data)?;
            std::fs::rename(&temporary, &file)?;
        }
    }
    Ok(FONTS.iter().map(|name| folder.join(name)).collect())
}

/// Adds the fonts to the font map every widget draws with, once. Without
/// them (a cache that cannot be written) the text is in the system's face.
pub fn install() {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let files = match write_fonts(&glib::user_cache_dir().join("daftar").join("fonts")) {
        Ok(files) => files,
        Err(error) => {
            eprintln!("daftar: the fonts were not written: {error}");
            return;
        }
    };
    let map = pangocairo::FontMap::default();
    for file in files {
        if let Err(error) = map.add_font_file(&file) {
            eprintln!("daftar: {}: {error}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daftar_core::NoteFaces;
    use gtk::pango;

    /// `web/build.mjs` puts them in the bundle, for the page and for this.
    #[test]
    fn the_fonts_are_written_with_their_licences() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("fonts");
        assert_eq!(write_fonts(&folder).unwrap().len(), FONTS.len());
        for name in FONTS.iter().chain(&LICENCES) {
            assert_eq!(std::fs::read(folder.join(name)).unwrap(), data(name).unwrap(), "{name}");
        }
        // One that was cut short is written again, and nothing else is left there.
        std::fs::write(folder.join(FONTS[2]), b"half").unwrap();
        write_fonts(&folder).unwrap();
        assert_eq!(std::fs::read(folder.join(FONTS[2])).unwrap(), data(FONTS[2]).unwrap());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        for licence in LICENCES {
            assert!(String::from_utf8_lossy(data(licence).unwrap()).contains("SIL Open Font License, Version 1.1"), "{licence}");
        }
    }

    /// The files have the families the styles name, in the weight and the
    /// slant a heading asks for.
    #[test]
    fn pango_finds_the_faces_by_name() {
        let folder = tempfile::tempdir().unwrap();
        let Some(map) = pangocairo::FontMap::for_font_type(gtk::cairo::FontType::FontTypeFt) else { return };
        for file in write_fonts(folder.path()).unwrap() {
            map.add_font_file(file).unwrap();
        }
        let context = map.create_context();
        for (family, style) in [
            (NoteFaces::HEADING, pango::Style::Normal),
            (NoteFaces::HEADING, pango::Style::Italic),
            (NoteFaces::PERSIAN, pango::Style::Normal),
        ] {
            let mut wanted = pango::FontDescription::new();
            wanted.set_family(family);
            wanted.set_style(style);
            wanted.set_weight(pango::Weight::Semibold);
            wanted.set_absolute_size(f64::from(24 * pango::SCALE));
            let found = map.load_font(&context, &wanted).unwrap().describe();
            assert_eq!(found.family().as_deref(), Some(family));
            assert_eq!((found.style(), found.weight()), (style, pango::Weight::Semibold), "{family}");
        }
    }
}
