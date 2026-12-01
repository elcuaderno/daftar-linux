//! A long list drawn a batch at a time: what fills the first screens at
//! once, then the rest while the main loop is idle, so a page of thousands
//! of rows changes in one frame and never holds a key or a scroll. A new
//! fill, or `stop`, ends the one before it, so a page drawn again never
//! gets the rows of the last drawing.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::glib;

/// How many items a page adds at once, and in each idle batch after.
pub const FIRST: usize = 60;
pub const BATCH: usize = 40;

#[derive(Default)]
pub struct Feeder {
    source: Rc<RefCell<Option<glib::SourceId>>>,
}

impl Feeder {
    /// Ends the fill under way, if any.
    pub fn stop(&self) {
        if let Some(source) = self.source.borrow_mut().take() {
            source.remove();
        }
    }

    /// Adds [items] with [add]: the first [first] now, the rest [batch] at
    /// a time at idle priority.
    pub fn feed<T: 'static>(&self, items: Vec<T>, first: usize, batch: usize, add: impl Fn(&T) + 'static) {
        self.stop();
        let mut items = items.into_iter();
        for item in items.by_ref().take(first) {
            add(&item);
        }
        let mut rest = items.peekable();
        if rest.peek().is_none() {
            return;
        }
        let kept = self.source.clone();
        let source = glib::idle_add_local_full(glib::Priority::LOW, move || {
            for item in rest.by_ref().take(batch.max(1)) {
                add(&item);
            }
            if rest.peek().is_some() {
                return glib::ControlFlow::Continue;
            }
            // Done: the source goes by itself, and must not be removed again.
            kept.borrow_mut().take();
            glib::ControlFlow::Break
        });
        *self.source.borrow_mut() = Some(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// The first items come at once, the rest only as the loop runs, and a
    /// new fill ends the one before it.
    #[test]
    fn the_first_items_come_at_once_and_the_rest_at_idle() {
        crate::vault_checks::tests::on_a_loop_of_its_own(|context| {
            let feeder = Feeder::default();
            let added = Rc::new(Cell::new(0));
            let counter = added.clone();
            feeder.feed((0..100).collect(), 10, 30, move |_: &i32| counter.set(counter.get() + 1));
            assert_eq!(added.get(), 10);
            while context.iteration(false) {}
            assert_eq!(added.get(), 100);
            let (old, new) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
            let counter = old.clone();
            feeder.feed((0..100).collect(), 5, 5, move |_: &i32| counter.set(counter.get() + 1));
            let counter = new.clone();
            feeder.feed((0..20).collect(), 5, 5, move |_: &i32| counter.set(counter.get() + 1));
            while context.iteration(false) {}
            assert_eq!((old.get(), new.get()), (5, 20));
            feeder.stop();
        });
    }
}
