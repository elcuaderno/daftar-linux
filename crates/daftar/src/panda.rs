//! The panda of an empty page (`docs/specs/look.md`, "Empty pages"): one
//! line drawing, the same file in the three apps, in the colour the page
//! gives its icon. It is a paintable and not one more symbolic icon
//! (`icons.rs`): GTK before 4.20 fills every path of a symbolic SVG, and
//! this one is strokes.

use gtk::glib;

/// The drawing, a square of `SIDE` units.
const SVG: &str = include_str!("../../../data/panda-empty.svg");
const SIDE: f64 = 96.0;
/// The width of its lines, in the same units.
const LINE: f32 = 3.0;

/// The `d` of each path of [svg].
fn paths(svg: &str) -> impl Iterator<Item = &str> {
    svg.split("<path d=\"").skip(1).filter_map(|rest| rest.split('"').next())
}

mod imp {
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;
    use gtk::{gdk, glib, graphene, gsk};

    use super::{LINE, SIDE, SVG, paths};

    #[derive(Default)]
    pub struct Panda;

    #[glib::object_subclass]
    impl ObjectSubclass for Panda {
        const NAME: &'static str = "DaftarPanda";
        type Type = super::Panda;
        type Interfaces = (gdk::Paintable, gtk::SymbolicPaintable);
    }

    impl ObjectImpl for Panda {}

    impl PaintableImpl for Panda {
        fn intrinsic_width(&self) -> i32 {
            SIDE as i32
        }

        fn intrinsic_height(&self) -> i32 {
            SIDE as i32
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            self.snapshot_symbolic(snapshot, width, height, &[gdk::RGBA::BLACK]);
        }
    }

    impl SymbolicPaintableImpl for Panda {
        /// Drawn in the first colour, the widget's own.
        fn snapshot_symbolic(&self, snapshot: &gdk::Snapshot, width: f64, height: f64, colors: &[gdk::RGBA]) {
            let (Some(snapshot), Some(color)) = (snapshot.downcast_ref::<gtk::Snapshot>(), colors.first()) else { return };
            let stroke = gsk::Stroke::builder(LINE).line_cap(gsk::LineCap::Round).line_join(gsk::LineJoin::Round).build();
            let side = width.min(height);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(((width - side) / 2.0) as f32, ((height - side) / 2.0) as f32));
            let scale = (side / SIDE) as f32;
            snapshot.scale(scale, scale);
            for path in paths(SVG).filter_map(|path| gsk::Path::parse(path).ok()) {
                snapshot.append_stroke(&path, &stroke, color);
            }
            snapshot.restore();
        }
    }
}

glib::wrapper! {
    pub struct Panda(ObjectSubclass<imp::Panda>)
        @implements gtk::gdk::Paintable, gtk::SymbolicPaintable;
}

impl Panda {
    pub fn new() -> Panda {
        glib::Object::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The widths drawn here are the file's: one that changes there changes here.
    #[test]
    fn the_drawing_is_strokes_in_one_colour() {
        assert!(SVG.contains(&format!("viewBox=\"0 0 {SIDE} {SIDE}\"")));
        assert!(SVG.contains(&format!("stroke-width=\"{LINE}\"")));
        assert!(SVG.contains("fill=\"none\"") && !SVG.contains("Gradient"));
        // Every shape of the file is a path that is drawn.
        assert_eq!(paths(SVG).count(), SVG.matches("d=\"").count() - SVG.matches("id=\"").count());
        assert_eq!(SVG.matches('<').count(), paths(SVG).count() + 2);
    }

    /// Needs a display: `xvfb-run -a cargo test -p daftar -- --ignored gtk_reads_every_path`.
    #[test]
    #[ignore = "needs a display"]
    fn gtk_reads_every_path() {
        gtk::init().unwrap();
        for path in paths(SVG) {
            assert!(gtk::gsk::Path::parse(path).is_ok(), "{path}");
        }
    }
}
