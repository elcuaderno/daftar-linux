//! The quick switcher (Ctrl+P), the vault's search (Ctrl+Shift+F) and the
//! command palette (Ctrl+Shift+P): a field and a list under it, as on the
//! Mac. Up and Down move in the list, Enter opens or runs, Escape closes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use daftar_core::{Candidate, Fuzzy, QuickSwitcher, Vault};

use crate::store::VaultStore;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Files by name.
    Files,
    /// Notes by their text.
    Text,
}

/// One row: what it opens or runs, and how it shows, as markup.
struct Row {
    path: String,
    title: String,
    subtitle: String,
}

/// A command of the palette: its id in the command table, the action it
/// runs (`win.sync`), how it shows, and the words it is found by.
#[derive(Debug, Clone, Default)]
pub struct Command {
    pub id: String,
    pub title: String,
    pub group: String,
    pub action: String,
    /// Its first key, as a person reads it; empty with none.
    pub keys: String,
    pub aliases: Vec<String>,
    /// A toggle's state: the row says "On" or "Off"; `None` for any other command.
    pub on: Option<bool>,
}

/// Words a query may carry that name nothing.
const SMALL_WORDS: [&str; 5] = ["the", "a", "an", "of", "to"];

/// How well [command] answers [query]: its title first, then its aliases,
/// then every word of the query starting a word of either. `None` when it
/// does not; the title's match is the positions to mark.
fn command_match(query: &str, command: &Command) -> Option<(i64, Vec<usize>)> {
    if let Some(hit) = Fuzzy::matches(query, &command.title) {
        return Some((hit.score, hit.positions));
    }
    if let Some(score) = command.aliases.iter().filter_map(|alias| Fuzzy::matches(query, alias)).map(|hit| hit.score).max() {
        return Some((score - 2, vec![]));
    }
    let fold = |text: &str| daftar_core::text::slugs::search(text);
    let known: Vec<String> = std::iter::once(command.title.as_str())
        .chain(command.aliases.iter().map(String::as_str))
        .flat_map(|text| fold(text).split_whitespace().map(String::from).collect::<Vec<_>>())
        .collect();
    let words: Vec<String> = fold(query).split_whitespace().filter(|w| !SMALL_WORDS.contains(w)).map(String::from).collect();
    (!words.is_empty() && words.iter().all(|word| known.iter().any(|k| k.starts_with(word.as_str())))).then_some((0, vec![]))
}

/// The commands [query] finds, the best first, as indexes into [commands]:
/// with nothing typed, the [recent] ones (by id, the last run first) come
/// first; a recent one ranks a little higher.
pub fn rank_commands(query: &str, commands: &[Command], recent: &[String]) -> Vec<usize> {
    let mut found: Vec<(i64, usize)> = commands
        .iter()
        .enumerate()
        .filter_map(|(at, command)| {
            let (score, _) = command_match(query, command)?;
            let used = recent.iter().position(|id| *id == command.id);
            let score = match used {
                Some(order) if query.trim().is_empty() => i64::MAX - order as i64,
                Some(_) => score + 3,
                None => score,
            };
            Some((score, at))
        })
        .collect();
    // The best match first; with no query, the palette's own order.
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|(_, at)| at).collect()
}

const LIMIT: usize = 50;

/// The row under the results of a search narrowed by the focus: it shows
/// the notes the focus leaves out.
const MORE: &str = "\u{0}more";

/// The hits of a search under a focus (`docs/specs/redesign.md`, 6.2): the
/// first [limit] that [holds], and how many it left out, which the line
/// `N more in other areas` names.
fn narrowed<T>(hits: Vec<T>, path: impl Fn(&T) -> &str, holds: impl Fn(&str) -> bool, limit: usize) -> (Vec<T>, usize) {
    let (kept, others): (Vec<T>, Vec<T>) = hits.into_iter().partition(|hit| holds(path(hit)));
    (kept.into_iter().take(limit).collect(), others.len())
}

/// Every file of the vault as the quick switcher ranks it.
fn candidates(store: &VaultStore) -> Vec<Candidate> {
    let index = store.index();
    index
        .files
        .iter()
        .filter(|path| !store.is_hidden(path))
        .map(|path| {
            let note = index.notes.get(path);
            let aliases = note.map_or_default(|n| n.parsed.aliases.clone());
            let deprecated = note.is_some_and(|n| daftar_core::Okf::is_deprecated(path, &n.parsed.properties));
            Candidate::new(path, &Vault::title(path), &aliases).deprecated(deprecated)
        })
        .collect()
}

/// [title], a row's markup, dimmed when the note at [path] is a deprecated
/// concept (`docs/specs/open-knowledge-format.md`).
fn dimmed(store: &VaultStore, path: &str, title: String) -> String {
    if store.is_deprecated(path) { format!("<span alpha=\"55%\">{title}</span>") } else { title }
}

/// The file the quick switcher ranks first for [query], as the home page's
/// field opens it.
pub fn best(store: &VaultStore, query: &str, recent: &[String]) -> Option<String> {
    QuickSwitcher::rank(query, &candidates(store), recent, 1).into_iter().next()
}

/// Shows the palette over [parent], with [query] in its field; [on_open]
/// gets the path picked.
pub fn present(
    parent: &impl IsA<gtk::Widget>,
    mode: Mode,
    store: Rc<VaultStore>,
    recent: Vec<String>,
    query: &str,
    on_open: impl Fn(&str) + 'static,
) {
    let candidates: Vec<Candidate> = match mode {
        Mode::Files => candidates(&store),
        Mode::Text => vec![],
    };
    let placeholder = match mode {
        Mode::Files => "Open a note or a file",
        Mode::Text => "Search the notes",
    };
    // The full-text search shows the focus's notes, until the line under them widens it.
    let focus = if mode == Mode::Text { store.in_focus() } else { None };
    let widened = Rc::new(Cell::new(false));
    let widen = focus.is_some().then(|| widened.clone());
    let find = move |query: &str| -> Vec<Row> {
        match mode {
            Mode::Files => QuickSwitcher::rank(query, &candidates, &recent, LIMIT)
                .into_iter()
                .map(|path| {
                    let folder = QuickSwitcher::folder(&path);
                    let title = Vault::title(&path);
                    let (in_title, in_folder) = QuickSwitcher::highlights(query, &title, &folder);
                    Row { title: dimmed(&store, &path, marked(&title, &in_title)), subtitle: marked(&folder, &in_folder), path }
                })
                .collect(),
            // `#tag`: the notes with the tag or one under it, as the Mac's search lists them.
            Mode::Text if query.trim().len() > 1 && query.trim().starts_with('#') && !query.trim().contains(' ') => store
                .notes_tagged(query.trim().trim_start_matches('#'))
                .into_iter()
                .filter(|path| !store.is_hidden(path))
                .take(LIMIT)
                .map(|path| Row {
                    title: dimmed(&store, &path, glib::markup_escape_text(&Vault::title(&path)).into()),
                    subtitle: glib::markup_escape_text(&QuickSwitcher::folder(&path)).into(),
                    path,
                })
                .collect(),
            Mode::Text => {
                let hits: Vec<_> = store
                    .search
                    .search(query, if focus.is_some() { LIMIT * 10 } else { LIMIT })
                    .into_iter()
                    .filter(|hit| !store.is_hidden(&hit.path))
                    .collect();
                let (hits, others) = match focus.as_ref().filter(|_| !widened.get()) {
                    Some(holds) => narrowed(hits, |hit| hit.path.as_str(), holds, LIMIT),
                    None => (hits.into_iter().take(LIMIT).collect(), 0),
                };
                let mut rows: Vec<Row> = hits
                    .into_iter()
                    .map(|hit| Row {
                        title: dimmed(&store, &hit.path, glib::markup_escape_text(&Vault::title(&hit.path)).into()),
                        subtitle: snippet(&hit.snippet),
                        path: hit.path,
                    })
                    .collect();
                if others > 0 {
                    rows.push(Row {
                        title: glib::markup_escape_text(&format!("{others} more in other areas")).into(),
                        subtitle: "Shows the notes the focus leaves out".into(),
                        path: MORE.into(),
                    });
                }
                rows
            }
        }
    };
    // A search that finds no note offers a new one by that name.
    let empty = move |query: &str| (mode == Mode::Text && !query.trim().is_empty()).then(|| daftar_core::EmptyStates::search(query, false));
    show(parent, placeholder, query, find, empty, widen, on_open);
}

/// The command palette: [commands] ranked by how well their names match,
/// as the Mac ranks them. [on_run] gets the command picked.
pub fn present_commands(parent: &impl IsA<gtk::Widget>, commands: Vec<Command>, recent: Vec<String>, on_run: impl Fn(&Command) + 'static) {
    let commands = Rc::new(commands);
    let find = {
        let commands = commands.clone();
        move |query: &str| -> Vec<Row> {
            rank_commands(query, &commands, &recent)
                .into_iter()
                .map(|at| {
                    let command = &commands[at];
                    let positions = command_match(query, command).map_or_default(|(_, p)| p).into_iter().collect();
                    let group = if recent.contains(&command.id) { "Recent" } else { command.group.as_str() };
                    let mut subtitle = if command.keys.is_empty() { group.to_string() } else { format!("{group} · {}", command.keys) };
                    if let Some(on) = command.on {
                        subtitle.push_str(if on { " · On" } else { " · Off" });
                    }
                    Row {
                        title: marked(&command.title, &positions),
                        subtitle: glib::markup_escape_text(&subtitle).into(),
                        path: at.to_string(),
                    }
                })
                .collect()
        }
    };
    show(
        parent,
        "Run a command",
        "",
        find,
        |_| None,
        None,
        move |at| {
            if let Some(command) = at.parse::<usize>().ok().and_then(|at| commands.get(at)) {
                on_run(command);
            }
        },
    );
}

/// The dialog: a field, and the rows [find] gives for what is typed in it;
/// with none, the empty state [empty] gives for it, if any.
fn show(
    parent: &impl IsA<gtk::Widget>,
    placeholder: &str,
    query: &str,
    find: impl Fn(&str) -> Vec<Row> + 'static,
    empty: impl Fn(&str) -> Option<daftar_core::EmptyState> + 'static,
    widen: Option<Rc<Cell<bool>>>,
    on_open: impl Fn(&str) + 'static,
) {
    let entry = gtk::SearchEntry::builder().placeholder_text(placeholder).hexpand(true).build();
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).css_classes(["navigation-sidebar"]).build();
    let scroller = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(12)
        .margin_bottom(6)
        .margin_start(12)
        .margin_end(12)
        .build();
    let nothing = adw::Bin::new();
    let results = gtk::Stack::builder().vexpand(true).build();
    results.add_named(&scroller, Some("rows"));
    results.add_named(&nothing, Some("empty"));
    content.append(&entry);
    content.append(&results);
    let dialog = adw::Dialog::builder().content_width(640).content_height(460).child(&content).title(placeholder).build();

    let rows: Rc<RefCell<Vec<Row>>> = Rc::new(RefCell::new(Vec::new()));
    let fill = {
        let (list, rows, dialog) = (list.clone(), rows.clone(), dialog.clone());
        Rc::new(move |query: &str| {
            let found = find(query);
            list.remove_all();
            for row in &found {
                let title =
                    gtk::Label::builder().use_markup(true).label(&row.title).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
                let subtitle = gtk::Label::builder()
                    .use_markup(true)
                    .label(&row.subtitle)
                    .xalign(0.0)
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .css_classes(["dim-label", "caption"])
                    .build();
                let lines = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).margin_top(4).margin_bottom(4).build();
                lines.append(&title);
                if !row.subtitle.is_empty() {
                    lines.append(&subtitle);
                }
                list.append(&lines);
            }
            list.select_row(list.row_at_index(0).as_ref());
            match empty(query).filter(|_| found.is_empty()) {
                Some(state) => {
                    let status = crate::empty_state::empty_state(&state, true, None);
                    // Its button acts on the window: the dialog makes way for it.
                    if let Some(button) = status.child().and_downcast::<gtk::Button>() {
                        let dialog = dialog.clone();
                        button.connect_clicked(move |_| {
                            dialog.close();
                        });
                    }
                    nothing.set_child(Some(&status));
                    results.set_visible_child_name("empty");
                }
                None => results.set_visible_child_name("rows"),
            }
            *rows.borrow_mut() = found;
        })
    };
    entry.set_text(query);
    entry.set_position(-1);
    fill(query);

    // The note opens once the dialog is gone: WebKit draws no frame for a
    // page that changes while the closing dialog still covers it.
    let chosen: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    {
        let chosen = chosen.clone();
        dialog.connect_closed(move |_| {
            if let Some(path) = chosen.take() {
                on_open(&path);
            }
        });
    }
    let pick = {
        let (dialog, rows, entry, fill) = (dialog.clone(), rows, entry.clone(), fill.clone());
        move |at: i32| {
            let path = rows.borrow().get(at as usize).map(|row| row.path.clone());
            // `N more in other areas`: the list widens, and stays open.
            if path.as_deref() == Some(MORE) {
                if let Some(widen) = &widen {
                    widen.set(true);
                }
                fill(&entry.text());
                return;
            }
            if path.is_some() {
                *chosen.borrow_mut() = path;
                dialog.close();
            }
        }
    };
    {
        let pick = pick.clone();
        list.connect_row_activated(move |_, row| pick(row.index()));
    }
    {
        let list = list.clone();
        entry.connect_activate(move |_| {
            if let Some(row) = list.selected_row() {
                pick(row.index());
            }
        });
    }
    entry.connect_search_changed(move |entry| fill(&entry.text()));
    {
        let dialog = dialog.clone();
        entry.connect_stop_search(move |_| {
            dialog.close();
        });
    }
    // Up and Down move in the list while the field keeps the keyboard.
    let keys = gtk::EventControllerKey::new();
    {
        let (list, scroller) = (list, scroller);
        keys.connect_key_pressed(move |_, key, _, _| {
            let step = match key {
                gtk::gdk::Key::Down => 1,
                gtk::gdk::Key::Up => -1,
                _ => return glib::Propagation::Proceed,
            };
            let at = list.selected_row().map_or(-1, |row| row.index()) + step;
            if let Some(row) = list.row_at_index(at.max(0)) {
                list.select_row(Some(&row));
                // A list box does not scroll to its selection by itself.
                if let Some(bounds) = row.compute_bounds(&list) {
                    let adjustment = scroller.vadjustment();
                    let (top, bottom) = (f64::from(bounds.y()), f64::from(bounds.y() + bounds.height()));
                    if top < adjustment.value() {
                        adjustment.set_value(top);
                    } else if bottom > adjustment.value() + adjustment.page_size() {
                        adjustment.set_value(bottom - adjustment.page_size());
                    }
                }
            }
            glib::Propagation::Stop
        });
    }
    entry.add_controller(keys);
    dialog.present(Some(parent));
    entry.grab_focus();
}

/// [text] as Pango markup, with the characters at [marks] in bold.
fn marked(text: &str, marks: &BTreeSet<usize>) -> String {
    let mut out = String::new();
    for (at, character) in text.chars().enumerate() {
        let escaped = glib::markup_escape_text(character.encode_utf8(&mut [0; 4]));
        if marks.contains(&at) {
            out.push_str(&format!("<b>{escaped}</b>"));
        } else {
            out.push_str(&escaped);
        }
    }
    out
}

/// A search snippet, its matches between `\u{1}` and `\u{2}`, as markup.
fn snippet(text: &str) -> String {
    let mut out = String::new();
    for (at, piece) in text.replace('\n', " ").split(['\u{1}', '\u{2}']).enumerate() {
        let escaped = glib::markup_escape_text(piece);
        if at % 2 == 1 {
            out.push_str(&format!("<b>{escaped}</b>"));
        } else {
            out.push_str(&escaped);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_commands() -> Vec<Command> {
        let table = crate::command_table::table();
        table
            .wired(daftar_core::settings::Platform::Linux)
            .into_iter()
            .map(|id| {
                let row = table.get(id).unwrap();
                Command {
                    id: id.to_string(),
                    title: crate::command_table::title(id, daftar_core::Period::Day),
                    group: row.group.clone(),
                    action: crate::command_table::action_of(id).unwrap().to_string(),
                    aliases: row.aliases.clone(),
                    on: row.toggle.then_some(false),
                    ..Command::default()
                }
            })
            .collect()
    }

    #[test]
    fn the_palette_finds_by_title_and_alias() {
        let commands = table_commands();
        let first = |query: &str, n: usize| -> Vec<String> {
            rank_commands(query, &commands, &[]).into_iter().take(n).map(|at| commands[at].id.clone()).collect()
        };
        assert_eq!(first("sync", 1), ["file.sync"]);
        assert_eq!(first("pull", 2), ["file.pull", "file.sync"]);
        assert_eq!(first("bigger text", 1), ["view.zoom-in"]);
        assert_eq!(first("show the graph", 1), ["note.graph"]);
        let mut titles: Vec<&str> = commands.iter().map(|c| c.title.as_str()).collect();
        titles.sort_unstable();
        let count = titles.len();
        titles.dedup();
        assert_eq!(titles.len(), count, "two rows have one title");
        // A toggle's title is the same on and off; its row says which.
        let edit = commands.iter().find(|c| c.id == "note.edit").unwrap();
        assert_eq!((edit.title.as_str(), edit.on), ("Edit Note", Some(false)));
        // A recent command comes first with nothing typed.
        assert_eq!(rank_commands("", &commands, &["go.board".to_string()]).first().map(|at| commands[*at].id.as_str()), Some("go.board"));
    }

    #[test]
    fn matches_are_bold_and_the_rest_escaped() {
        assert_eq!(marked("A&B", &[0, 2].into()), "<b>A</b>&amp;<b>B</b>");
        assert_eq!(snippet("a \u{1}plan\u{2} <x>"), "a <b>plan</b> &lt;x&gt;");
    }

    /// docs/specs/redesign.md, 6.2: under a focus the search lists the
    /// area's notes, in their order, and counts the rest.
    #[test]
    fn a_focus_narrows_the_search_and_counts_the_rest() {
        let hits = vec!["Clients/Acme/a.md", "Notes/b.md", "Clients/Acme/c.md", "Notes/d.md", "Clients/Acme/e.md"];
        let holds = |path: &str| path.starts_with("Clients/Acme/");
        let (kept, others) = narrowed(hits.clone(), |hit| hit, holds, 2);
        assert_eq!((kept, others), (vec!["Clients/Acme/a.md", "Clients/Acme/c.md"], 2));
        assert_eq!(narrowed(hits, |hit| hit, |_| true, 50).1, 0);
    }
}
