//! The editor's find and replace bar: Ctrl+F finds in the note being edited,
//! Ctrl+H finds and replaces (GNOME's key), each match lit by GtkSourceView's
//! search context. Return goes to the next match, Shift+Return to the one
//! before, Escape closes the bar and gives the text the focus again. In
//! Neovim mode the buffer is Neovim's, so the bar finds and never replaces.

use std::rc::Rc;

use gtk::glib;
use sourceview5::prelude::*;

pub struct FindBar {
    pub widget: gtk::Revealer,
    entry: gtk::SearchEntry,
    with: gtk::Entry,
    replace_row: gtk::Box,
    count: gtk::Label,
    context: sourceview5::SearchContext,
    view: sourceview5::View,
    buffer: sourceview5::Buffer,
}

impl FindBar {
    pub fn new(view: &sourceview5::View, buffer: &sourceview5::Buffer) -> Rc<FindBar> {
        let settings = sourceview5::SearchSettings::new();
        settings.set_wrap_around(true);
        let context = sourceview5::SearchContext::new(buffer, Some(&settings));
        context.set_highlight(false);
        let entry = gtk::SearchEntry::builder().placeholder_text("Find in Note").hexpand(true).build();
        let previous = gtk::Button::builder().icon_name("go-up-symbolic").tooltip_text("Find Previous").build();
        let next = gtk::Button::builder().icon_name("go-down-symbolic").tooltip_text("Find Next").build();
        let close = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text("Close").css_classes(["flat"]).build();
        let count = gtk::Label::builder().css_classes(["dim-label", "numeric", "caption"]).build();
        let find_row = gtk::Box::builder().spacing(6).build();
        let arrows = gtk::Box::builder().css_classes(["linked"]).build();
        arrows.append(&previous);
        arrows.append(&next);
        find_row.append(&entry);
        find_row.append(&count);
        find_row.append(&arrows);
        find_row.append(&close);
        let with = gtk::Entry::builder().placeholder_text("Replace with").hexpand(true).build();
        let replace = gtk::Button::builder().label("Replace").build();
        let replace_all = gtk::Button::builder().label("Replace All").build();
        let replace_row = gtk::Box::builder().spacing(6).build();
        replace_row.append(&with);
        replace_row.append(&replace);
        replace_row.append(&replace_all);
        let rows = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_start(12)
            .margin_end(12)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        rows.append(&find_row);
        rows.append(&replace_row);
        let widget = gtk::Revealer::builder().child(&rows).reveal_child(false).build();
        let bar = Rc::new(FindBar {
            widget,
            entry: entry.clone(),
            with: with.clone(),
            replace_row,
            count,
            context,
            view: view.clone(),
            buffer: buffer.clone(),
        });
        {
            let bar = Rc::downgrade(&bar);
            entry.connect_search_changed(move |entry| {
                if let Some(bar) = bar.upgrade() {
                    bar.context.settings().set_search_text(Some(entry.text().as_str()).filter(|t| !t.is_empty()));
                    bar.context.set_highlight(!entry.text().is_empty());
                    bar.step(true, true);
                }
            });
        }
        for (button, forward) in [(&next, true), (&previous, false)] {
            let bar = Rc::downgrade(&bar);
            button.connect_clicked(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.step(forward, false);
                }
            });
        }
        {
            let bar = Rc::downgrade(&bar);
            entry.connect_activate(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.step(true, false);
                }
            });
        }
        {
            let bar = Rc::downgrade(&bar);
            entry.connect_previous_match(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.step(false, false);
                }
            });
        }
        for escaping in [entry.upcast_ref::<gtk::Widget>().clone(), with.upcast_ref::<gtk::Widget>().clone()] {
            let keys = gtk::EventControllerKey::new();
            let bar = Rc::downgrade(&bar);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape
                    && let Some(bar) = bar.upgrade()
                {
                    bar.close();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            escaping.add_controller(keys);
        }
        {
            let bar = Rc::downgrade(&bar);
            close.connect_clicked(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.close();
                }
            });
        }
        {
            let bar = Rc::downgrade(&bar);
            replace.connect_clicked(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.replace_one();
                }
            });
        }
        {
            let bar = Rc::downgrade(&bar);
            with.connect_activate(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.replace_one();
                }
            });
        }
        {
            let bar = Rc::downgrade(&bar);
            replace_all.connect_clicked(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.replace_every();
                }
            });
        }
        bar
    }

    /// Opens the bar, with the replace row when [replace] (and the buffer
    /// can be edited), the selection as what to find.
    pub fn open(&self, replace: bool, editable: bool) {
        if let Some((start, end)) = self.buffer.selection_bounds()
            && start.line() == end.line()
        {
            self.entry.set_text(&self.buffer.text(&start, &end, false));
        }
        self.replace_row.set_visible(replace && editable);
        self.widget.set_reveal_child(true);
        self.entry.grab_focus();
        self.entry.select_region(0, -1);
    }

    pub fn is_open(&self) -> bool {
        self.widget.reveals_child()
    }

    pub fn close(&self) {
        self.widget.set_reveal_child(false);
        self.context.set_highlight(false);
        self.view.grab_focus();
    }

    /// The next match after the cursor ([forward]), or the one before it,
    /// selected and scrolled to; [from_start] looks from the selection's start.
    pub fn step(&self, forward: bool, from_start: bool) {
        let (start, end) = self.buffer.selection_bounds().unwrap_or_else(|| {
            let at = self.buffer.iter_at_mark(&self.buffer.get_insert());
            (at, at)
        });
        let found = if forward { self.context.forward(if from_start { &start } else { &end }) } else { self.context.backward(&start) };
        if let Some((from, to, _)) = found {
            self.buffer.select_range(&from, &to);
            self.view.scroll_to_iter(&mut from.clone(), 0.2, false, 0.0, 0.0);
            let total = self.context.occurrences_count();
            let at = self.context.occurrence_position(&from, &to);
            self.count.set_label(&if total > 0 && at > 0 { format!("{at} of {total}") } else { String::new() });
            self.entry.remove_css_class("error");
        } else {
            self.count.set_label(if self.entry.text().is_empty() { "" } else { "No match" });
            if !self.entry.text().is_empty() {
                self.entry.add_css_class("error");
            }
        }
    }

    /// Replaces the match selected, if it is one, and goes to the next.
    fn replace_one(&self) {
        if let Some((mut start, mut end)) = self.buffer.selection_bounds()
            && self.context.occurrence_position(&start, &end) > 0
        {
            let _ = self.context.replace(&mut start, &mut end, self.with.text().as_str());
        }
        self.step(true, false);
    }

    /// Every match replaced, as one step to undo.
    fn replace_every(&self) {
        let with = self.with.text().to_string();
        self.buffer.begin_user_action();
        let mut at = self.buffer.start_iter();
        let mut done = 0;
        while let Some((mut start, mut end, wrapped)) = self.context.forward(&at) {
            if wrapped || self.context.replace(&mut start, &mut end, &with).is_err() {
                break;
            }
            at = end;
            done += 1;
        }
        self.buffer.end_user_action();
        self.count.set_label(&format!("{done} replaced"));
    }
}
