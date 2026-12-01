//! The one empty-state component (`docs/specs/redesign.md`, section 11): an
//! `adw::StatusPage` with the place's icon, the title, one line and at most
//! one button, the words from `daftar_core::EmptyStates`. A page whose whole
//! content is empty shows it; Today's Do today shows it compact.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use daftar_core::{EmptyAction, EmptyState};

/// What a page does for an action that is its own: Show All Notes, Clear Filter, …
pub type PageAction = Rc<dyn Fn(&EmptyAction)>;

/// The symbolic icon of an icon key (section 11.3).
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

/// [line] as Pango markup: escaped, and each span between backticks as code.
pub fn line_markup(line: &str) -> String {
    line.split('`')
        .enumerate()
        .map(|(at, part)| {
            let escaped = glib::markup_escape_text(part);
            if at % 2 == 1 { format!("<tt>{escaped}</tt>") } else { escaped.to_string() }
        })
        .collect()
}

/// The window's action that runs [action], with its target; `None` for an
/// action the page runs itself or that Linux does not have yet.
pub fn action_of(action: &EmptyAction) -> Option<(&'static str, Option<glib::Variant>)> {
    Some(match action {
        EmptyAction::Capture => ("app.capture", None),
        EmptyAction::NewTask => ("win.new-task", None),
        EmptyAction::NewNote { folder, name, text } => ("win.new-note-from", Some(new_note_target(folder, name, text).to_variant())),
        EmptyAction::NewEpicNote { folder, text } => ("win.new-note-from", Some(new_note_target(folder, "", text).to_variant())),
        EmptyAction::ShowUpcoming => ("win.upcoming", None),
        EmptyAction::SyncNow => ("win.sync", None),
        EmptyAction::OpenVault => ("win.open-vault", None),
        EmptyAction::ClearFocus => ("win.clear-focus", None),
        EmptyAction::OpenDaftarToml => ("win.open-daftar-toml", None),
        _ => return None,
    })
}

/// `win.new-note-from`'s target: the folder, the name and the starting text, by tabs.
pub fn new_note_target(folder: &str, name: &str, text: &str) -> String {
    format!("{folder}\t{name}\t{text}")
}

/// The folder, the name and the starting text of a `win.new-note-from` target.
pub fn read_new_note_target(target: &str) -> (String, String, String) {
    let mut parts = target.splitn(3, '\t');
    let mut next = || parts.next().unwrap_or("").to_string();
    (next(), next(), next())
}

/// The component for [state]; [compact] in a card or a narrow pane. A
/// page's own action goes to [page]; with none for it, the button is left out.
pub fn empty_state(state: &EmptyState, compact: bool, page: Option<PageAction>) -> adw::StatusPage {
    let status = adw::StatusPage::builder()
        .icon_name(icon_name(state.icon))
        // The title is plain text; only the description is markup.
        .title(state.title.as_str())
        .description(line_markup(&state.line))
        .build();
    if compact {
        status.add_css_class("compact");
    }
    // In a card or a page's column it is as tall as its words, not cut to
    // what its own scroller asks for.
    let mut child = status.first_child();
    while let Some(widget) = child {
        if let Some(scroller) = widget.downcast_ref::<gtk::ScrolledWindow>() {
            scroller.set_vscrollbar_policy(gtk::PolicyType::Never);
        }
        child = widget.next_sibling();
    }
    let Some(action) = &state.action else { return status };
    let button = gtk::Button::builder().label(action.label()).halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
    match (action_of(action), page) {
        (Some((name, target)), _) => {
            button.set_action_name(Some(name));
            button.set_action_target_value(target.as_ref());
        }
        (None, Some(page)) => {
            let action = action.clone();
            button.connect_clicked(move |_| page(&action));
        }
        (None, None) => return status,
    }
    status.set_child(Some(&button));
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_in_a_line_is_drawn_as_code() {
        assert_eq!(line_markup("A task is `- [ ] <a>` here."), "A task is <tt>- [ ] &lt;a&gt;</tt> here.");
        assert_eq!(line_markup("Plain & simple."), "Plain &amp; simple.");
    }

    #[test]
    fn a_new_note_carries_its_folder_name_and_text() {
        let target = new_note_target("Companies", "", "---\njob_stage: applied\n---\n");
        assert_eq!(read_new_note_target(&target), ("Companies".into(), String::new(), "---\njob_stage: applied\n---\n".into()));
        assert_eq!(action_of(&EmptyAction::ShowUpcoming).map(|(name, _)| name), Some("win.upcoming"));
        assert!(action_of(&EmptyAction::ClearFilter).is_none());
        assert_eq!(icon_name("cards"), "view-paged-symbolic");
    }
}
