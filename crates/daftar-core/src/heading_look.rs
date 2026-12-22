//! How an editor draws a note's headings, and the faces a note is set in
//! (`docs/specs/look.md`): a heading's size and colour by its level, the
//! face its Latin letters take, and the numbers that keep a line of that
//! face as high as it was in the text's own.

/// A heading of one level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadingLook {
    /// Its size, as a part of the text size.
    pub scale: f64,
    /// Its colour, by the palette's name: the heading 1 colour leads the
    /// eye, and the levels under it are told apart by their size.
    pub colour: &'static str,
}

impl HeadingLook {
    /// The look of a heading of [level], 1 to 6; another level is the nearest.
    pub fn of(level: usize) -> HeadingLook {
        const SCALE: [f64; 6] = [1.6, 1.35, 1.12, 1.0, 1.0, 0.875];
        let level = level.clamp(1, 6);
        let colour = match level {
            1 => "heading1",
            6 => "muted",
            _ => "text",
        };
        HeadingLook { scale: SCALE[level - 1], colour }
    }
}

/// The faces the app ships, by their family names.
pub struct NoteFaces;

impl NoteFaces {
    /// The title and the headings, while no font is chosen.
    pub const HEADING: &'static str = "Literata";
    /// Persian and Arabic letters, in headings and in text. Never Latin
    /// letters or ASCII digits.
    pub const PERSIAN: &'static str = "Vazirmatn";

    /// Whether `appearance.font` names the system's own face, which is what
    /// no setting means. The macOS names come from a config file kept in
    /// dotfiles for both desktops.
    pub fn is_system(font: &str) -> bool {
        matches!(font.trim().to_lowercase().as_str(), "" | "system" | "sf pro" | "-apple-system")
    }

    /// The face headings take with `appearance.font` at [font]: a font the
    /// person or the vault chose is the headings' too, so there is none.
    pub fn heading(font: Option<&str>) -> Option<&'static str> {
        Self::is_system(font.unwrap_or_default()).then_some(Self::HEADING)
    }

    /// Literata's optical size for letters [px] high, as a browser sets it
    /// by itself: the size, inside the axis.
    pub fn optical_size(px: f64) -> f64 {
        px.clamp(7.0, 72.0)
    }

    /// The part of its own height a line in the heading face is drawn at,
    /// so it stays as high as a line in the text's face: Literata's own
    /// lines are taller, and the lines under a heading would move down.
    /// Both heights are at one size; 1 when either is not known.
    pub fn line(heading: f64, text: f64) -> f64 {
        if heading > 0.0 && text > 0.0 { text / heading } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_heading_has_a_colour_of_its_own() {
        let colours: Vec<_> = (1..=6).map(|level| HeadingLook::of(level).colour).collect();
        assert_eq!(colours, ["heading1", "text", "text", "text", "text", "muted"]);
    }

    #[test]
    fn a_headings_size_is_its_levels() {
        let sizes: Vec<_> = (1..=6).map(|level| HeadingLook::of(level).scale).collect();
        assert_eq!(sizes, [1.6, 1.35, 1.12, 1.0, 1.0, 0.875]);
        assert_eq!(HeadingLook::of(0), HeadingLook::of(1));
        assert_eq!(HeadingLook::of(9), HeadingLook::of(6));
    }

    #[test]
    fn a_chosen_font_wins_over_the_heading_face() {
        for system in [None, Some(""), Some(" "), Some("system"), Some("SF Pro"), Some("-apple-system")] {
            assert_eq!(NoteFaces::heading(system), Some("Literata"), "{system:?}");
        }
        for chosen in ["Inter", "serif", "New York", "Vazirmatn"] {
            assert_eq!(NoteFaces::heading(Some(chosen)), None, "{chosen}");
        }
    }

    #[test]
    fn a_line_in_the_heading_face_keeps_the_texts_height() {
        // Literata's line is 1.5 em; a system face's about 1.2 em.
        assert!((1.5 * NoteFaces::line(1.5, 1.2) - 1.2).abs() < 1e-9);
        assert_eq!(NoteFaces::line(0.0, 1.2), 1.0);
        assert_eq!(NoteFaces::line(1.5, 0.0), 1.0);
        assert_eq!((NoteFaces::optical_size(25.6), NoteFaces::optical_size(5.0), NoteFaces::optical_size(90.0)), (25.6, 7.0, 72.0));
    }
}
