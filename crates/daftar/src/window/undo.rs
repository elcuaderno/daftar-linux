//! Undo of an edit made outside an editor (`docs/specs/redesign.md`,
//! section 13): a tick, a status, a postpone, a board drop, the task form,
//! a new task, Sort Tasks, an epic's move, a move or a rename of a note or
//! a folder, or a note sent to the Trash writes at once, and a toast says
//! what it did with Undo. Undo, or Ctrl+Z while no text has the focus, takes
//! back the newest edit, when its lines are still where it wrote them.

use adw::prelude::*;
use gtk::gio;

use daftar_core::{EditUndo, ToastOffer, edit_undo};

use super::Window;

/// A toast's timeout, in whole seconds, as `edit_undo::seconds` reads its words.
fn timeout(text: &str, failure: bool, offer: ToastOffer) -> u32 {
    edit_undo::seconds(text, failure, offer).ceil() as u32
}

/// Whether [widget] takes Ctrl+Z itself: a field, a text view, the terminal.
fn takes_undo(widget: Option<&gtk::Widget>) -> bool {
    widget.is_some_and(|widget| widget.is::<gtk::Text>() || widget.is::<gtk::TextView>() || widget.type_().name().starts_with("Vte"))
}

impl Window {
    /// The toast of [receipt], the edit just written, with Undo. A new one
    /// takes the place of the one shown, so they do not queue.
    pub(super) fn offer_undo(&self, receipt: Option<EditUndo>) {
        if let Some(receipt) = receipt {
            self.offer(&receipt.said);
        }
    }

    /// The toast of the edit just kept, which [said] names, with Undo.
    pub(super) fn offer(&self, said: &str) {
        if let Some(shown) = self.undo_toast.borrow_mut().take() {
            shown.dismiss();
        }
        let toast = adw::Toast::builder()
            .title(said)
            .use_markup(false)
            .button_label("_Undo")
            .timeout(timeout(said, false, ToastOffer::Undo))
            .build();
        let this = self.clone();
        toast.connect_button_clicked(move |_| this.undo_edit());
        self.toasts.add_toast(toast.clone());
        *self.undo_toast.borrow_mut() = Some(toast);
    }

    /// Takes back the newest edit, after the editors save, and says so.
    pub(super) fn undo_edit(&self) {
        let Some(store) = self.store.borrow().clone() else { return };
        self.save_editors();
        let Some(result) = store.undo() else { return };
        if let Some(shown) = self.undo_toast.borrow_mut().take() {
            shown.dismiss();
        }
        let (text, failure) = match result {
            Ok(undone) => {
                // A move or a trash taken back: the tree, the tabs and the marks follow.
                if let Some(files) = undone.files {
                    self.files_done(files);
                }
                (undone.said, false)
            }
            Err(text) => (text, true),
        };
        let toast = adw::Toast::builder().title(&text).use_markup(false).timeout(timeout(&text, failure, ToastOffer::None)).build();
        self.toasts.add_toast(toast);
        self.redraw_page();
    }

    /// `win.undo-edit`, and its Ctrl+Z only while no text has the focus.
    pub(super) fn add_undo_actions(&self) {
        let undo = gio::SimpleAction::new("undo-edit", None);
        let this = self.clone();
        undo.connect_activate(move |_, _| this.undo_edit());
        self.window.add_action(&undo);
        let this = self.clone();
        self.window.connect_focus_widget_notify(move |_| this.refresh_undo_key());
        // The accelerator is the application's, so the active window sets
        // it: one that becomes active sets it from its own focus.
        let this = self.clone();
        self.window.connect_is_active_notify(move |_| this.refresh_undo_key());
        self.refresh_undo_key();
    }

    fn refresh_undo_key(&self) {
        let Some(app) = self.window.application() else { return };
        if !self.window.is_active() && app.active_window().is_some_and(|active| active != *self.window.upcast_ref::<gtk::Window>()) {
            return;
        }
        let focus = GtkWindowExt::focus(&self.window);
        let keys: &[&str] = if takes_undo(focus.as_ref()) { &[] } else { &["<Ctrl>z"] };
        app.set_accels_for_action("win.undo-edit", keys);
    }
}
