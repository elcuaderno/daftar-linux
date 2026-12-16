//! Settings (Ctrl+,): the keys of `~/.config/daftar/config.toml` and the
//! vault's `.daftar.toml` this app has, each written back on its own line as
//! it changes, so the file keeps the person's comments and the keys only the
//! Mac has. The pages are `daftar_core::settings_panes`' table: App's, then
//! This Vault's, each section a group with its title, and a search page of
//! its own (Ctrl+F) that finds a row by its title, section, key or aliases
//! (`docs/specs/redesign.md`, section 14).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;

use daftar_core::settings::Platform;
use daftar_core::settings_panes::{self, Group, Kind, Mark, Page, Row};
use daftar_core::{FoldSections, Git, Settings, SidebarPlace as Place, Value};

use crate::settings::AppSettings;

/// What the window does when a setting changes.
pub struct Hooks {
    pub theme: Box<dyn Fn(&str)>,
    pub reader: Box<dyn Fn()>,
    /// The home pages, after a new picture.
    pub home: Box<dyn Fn()>,
    pub git: Box<dyn Fn(bool, u32)>,
    /// The notes being edited, opened again with the editor as now set.
    pub editor: Box<dyn Fn()>,
    /// The lists, after the hidden files changed.
    pub hidden: Box<dyn Fn()>,
    /// The notifications planned again, as now set.
    pub notifications: Box<dyn Fn()>,
    pub notice: Box<dyn Fn(&str)>,
    /// The vault was made read-only, or not any more.
    pub read_only: Box<dyn Fn()>,
    /// Switch Vault: the change to the vault at a folder, in the running app.
    pub switch_vault: Box<dyn Fn(PathBuf)>,
    /// Forget Vault, after a question: the folder as the list writes it, and its name.
    pub forget_vault: Forget,
}

/// Forget Vault: the folder as the list writes it, and the vault's name.
pub type Forget = Box<dyn Fn(&str, &str)>;

/// What a setting the vault holds says in place of its control.
const FROM_VAULT: &str = "From the vault";
const FROM_VAULT_TIP: &str = "The vault's .daftar.toml sets this, and the vault cannot be written here (a read-only clone), so it is not changed. To keep your own, name the key in vault_settings in config.toml, or set vault_settings = false.";

/// A key a vault may hold: when the vault sets it, the row says "From the
/// vault", and its control works where the vault can be written (the
/// change goes to `.daftar.toml`); in a read-only clone it is off. The
/// row's context menu has Keep on This Device, which declines the key in
/// `vault_settings`, and Follow the Vault, which takes it off that list
/// (`docs/specs/vault-config.md`, sections 4 and 5).
fn from_vault(settings: &Rc<RefCell<AppSettings>>, key: &'static str, row: &impl IsA<adw::PreferencesRow>) {
    let row: adw::PreferencesRow = row.as_ref().clone();
    let action = row.clone().downcast::<adw::ActionRow>().ok();
    // What the row said of itself, before the mark.
    let own = action.as_ref().map_or_else(|| row.title().to_string(), |row| row.subtitle().unwrap_or_default().to_string());
    let mark = {
        let (settings, row) = (settings.clone(), row.clone());
        Rc::new(move || {
            let settings = settings.borrow();
            let state = if settings.is_kept_on_device(key) {
                "Kept on this device"
            } else if settings.is_from_vault(key) {
                FROM_VAULT
            } else {
                ""
            };
            let said = match (state.is_empty(), own.is_empty()) {
                (true, _) => own.clone(),
                (false, true) => state.to_string(),
                (false, false) => format!("{state} · {own}"),
            };
            match &action {
                Some(row) => row.set_subtitle(&said),
                // An entry has no second line: its name says it.
                None => row.set_title(&said),
            }
            // Off where the vault sets it and cannot be written; what else turns a row off stays.
            if !settings.can_change(key) {
                row.set_sensitive(false);
                row.set_tooltip_text(Some(FROM_VAULT_TIP));
            }
        })
    };
    mark();
    let click = gtk::GestureClick::builder().button(gtk::gdk::BUTTON_SECONDARY).build();
    let settings = settings.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        let Some(row) = gesture.widget() else { return };
        // A key the vault sets in a clone that cannot be written is the vault's: nothing to choose.
        let kept = settings.borrow().is_kept_on_device(key);
        let button =
            gtk::Button::builder().label(if kept { "Follow the Vault" } else { "Keep on This Device" }).css_classes(["flat"]).build();
        let popover = gtk::Popover::builder().child(&button).has_arrow(true).build();
        popover.set_parent(&row);
        popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        {
            let (settings, mark, popover) = (settings.clone(), mark.clone(), popover.clone());
            button.connect_clicked(move |_| {
                // The window follows `config.toml`, and draws with the value now in use.
                let changed = if kept { settings.borrow_mut().follow_vault(key) } else { settings.borrow_mut().keep_on_device(key) };
                if changed.is_ok() {
                    mark();
                    if settings.borrow().can_change(key) {
                        row.set_sensitive(true);
                        row.set_tooltip_text(None);
                    }
                }
                popover.popdown();
            });
        }
        popover.connect_closed(WidgetExt::unparent);
        popover.popup();
    });
    row.add_controller(click);
}

const THEMES: [(&str, &str); 3] = [("system", "Follow the System"), ("light", "Daylight"), ("dark", "Naz")];

/// `calendar.place`, as `daftar_core::Place` reads it.
const PLACES: [(&str, &str); 4] = [("", "None"), ("spain", "Spain"), ("catalonia", "Catalonia"), ("barcelona", "Barcelona")];

/// [root] is the open vault's folder: a picture in it is kept as its path in the vault.
pub fn present(parent: &impl IsA<gtk::Widget>, settings: Rc<RefCell<AppSettings>>, root: Option<PathBuf>, hooks: Rc<Hooks>) {
    let dialog = adw::PreferencesDialog::builder().title("Settings").search_enabled(false).build();
    let place = Placer::default();
    let write = {
        let (settings, hooks) = (settings.clone(), hooks.clone());
        move |key: &str, value: Value| {
            // The borrow ends before the notice, which may read the settings.
            let result = settings.borrow_mut().set(key, value);
            if let Err(error) = result {
                (hooks.notice)(&format!("The settings were not saved: {error}"));
            }
        }
    };

    let theme = adw::ComboRow::builder()
        .title("Theme")
        .model(&gtk::StringList::new(&THEMES.map(|(_, name)| name)))
        .selected(THEMES.iter().position(|(key, _)| *key == settings.borrow().theme()).unwrap_or(0) as u32)
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        theme.connect_selected_notify(move |row| {
            let key = THEMES[row.selected() as usize].0;
            write("appearance.theme", Value::String(key.into()));
            (hooks.theme)(key);
        });
    }
    place.put("appearance.theme", &theme);
    from_vault(&settings, "appearance.theme", &theme);
    let soft = adw::SwitchRow::builder()
        .title("Soft dark palette")
        .subtitle("naz with its colour strength capped, for long sessions")
        .active(settings.borrow().soft_palette())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        soft.connect_active_notify(move |row| {
            write("appearance.dark_palette", Value::String(if row.is_active() { "naz-soft" } else { "naz" }.into()));
            (hooks.reader)();
            (hooks.editor)();
        });
    }
    place.put("appearance.dark_palette", &soft);
    from_vault(&settings, "appearance.dark_palette", &soft);
    let size = adw::SpinRow::with_range(10.0, 28.0, 1.0);
    size.set_title("Text size");
    size.set_value(settings.borrow().text_size() as f64);
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        size.connect_value_notify(move |row| {
            write("appearance.text_size", Value::Int(row.value() as i64));
            (hooks.reader)();
        });
    }
    place.put("appearance.text_size", &size);
    from_vault(&settings, "appearance.text_size", &size);
    let band = adw::SpinRow::with_range(0.0, 100.0, 1.0);
    band.set_title("Reading line");
    band.set_subtitle("The band on the line being read in a long paragraph, in percent; 0 is none");
    band.set_value(settings.borrow().reading_line() as f64);
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        band.connect_value_notify(move |row| {
            write("appearance.reading_line", Value::Int(row.value() as i64));
            (hooks.reader)();
        });
    }
    place.put("appearance.reading_line", &band);
    from_vault(&settings, "appearance.reading_line", &band);
    for (key, title) in [("appearance.font", "Font"), ("appearance.code_font", "Code font")] {
        let row = adw::EntryRow::builder().title(title).show_apply_button(true).build();
        row.set_text(&settings.borrow().file.string(key).unwrap_or_default());
        let (write, hooks) = (write.clone(), hooks.clone());
        row.connect_apply(move |row| {
            write(key, Value::String(row.text().trim().to_string()));
            (hooks.reader)();
        });
        place.put(key, &row);
        from_vault(&settings, key, &row);
    }
    let persian = adw::SwitchRow::builder()
        .title("Persian calendar")
        .subtitle("The Solar Hijri date beside the Gregorian one, and Jalali days typed in a task's dates")
        .active(settings.borrow().file.bool("appearance.persian_calendar").unwrap_or(false))
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        persian.connect_active_notify(move |row| {
            write("appearance.persian_calendar", Value::Bool(row.is_active()));
            (hooks.home)();
            (hooks.reader)();
        });
    }
    place.put("appearance.persian_calendar", &persian);
    from_vault(&settings, "appearance.persian_calendar", &persian);
    let remote = adw::SwitchRow::builder()
        .title("Pictures from the web")
        .subtitle("Off asks no site for a picture until you click it, so opening a note tells no one")
        .active(settings.borrow().remote_images())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        remote.connect_active_notify(move |row| {
            write("appearance.remote_images", Value::Bool(row.is_active()));
            (hooks.reader)();
        });
    }
    place.put("appearance.remote_images", &remote);
    from_vault(&settings, "appearance.remote_images", &remote);
    let folds = adw::ComboRow::builder()
        .title("Notes open folded")
        .subtitle("Each heading says what is under it; a note you fold or open yourself stays as you left it")
        .model(&gtk::StringList::new(&["As the vault says", "Always", "Never"]))
        .selected(FoldSections::ALL.iter().position(|choice| *choice == settings.borrow().fold_sections()).unwrap_or(0) as u32)
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        folds.connect_selected_notify(move |row| {
            write("appearance.fold_sections", Value::String(FoldSections::ALL[row.selected() as usize].name().into()));
            (hooks.reader)();
        });
    }
    place.put("appearance.fold_sections", &folds);
    from_vault(&settings, "appearance.fold_sections", &folds);
    let card = adw::SwitchRow::builder()
        .title("Link preview")
        .subtitle("Resting the pointer on a link to a note shows the note's first lines in a small card")
        .active(settings.borrow().link_preview())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        card.connect_active_notify(move |row| {
            write("appearance.link_preview", Value::Bool(row.is_active()));
            (hooks.reader)();
        });
    }
    place.put("appearance.link_preview", &card);
    from_vault(&settings, "appearance.link_preview", &card);
    let bar = adw::SwitchRow::builder()
        .title("Section bar")
        .subtitle("The heading path of the place being read, at the top of the note")
        .active(settings.borrow().section_bar())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        bar.connect_active_notify(move |row| {
            write("appearance.section_bar", Value::Bool(row.is_active()));
            (hooks.reader)();
        });
    }
    place.put("appearance.section_bar", &bar);
    from_vault(&settings, "appearance.section_bar", &bar);
    let caret = adw::SwitchRow::builder()
        .title("Reading caret")
        .subtitle("A caret on one letter of the line being read: h and l move it a letter at a time, w and b a word, j and k a line")
        .active(settings.borrow().reading_caret())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        caret.connect_active_notify(move |row| {
            write("appearance.reading_caret", Value::Bool(row.is_active()));
            (hooks.reader)();
        });
    }
    place.put("appearance.reading_caret", &caret);
    from_vault(&settings, "appearance.reading_caret", &caret);
    let place_row = adw::ComboRow::builder()
        .title("Holidays")
        .subtitle("The public holidays and feasts of where you live, on Today, home and the day picker")
        .model(&gtk::StringList::new(&PLACES.map(|(_, name)| name)))
        .selected(
            PLACES
                .iter()
                .position(|(key, _)| *key == settings.borrow().file.string("calendar.place").unwrap_or_default().trim().to_lowercase())
                .unwrap_or(0) as u32,
        )
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        place_row.connect_selected_notify(move |row| {
            write("calendar.place", Value::String(PLACES[row.selected() as usize].0.into()));
            (hooks.home)();
        });
    }
    place.put("calendar.place", &place_row);
    from_vault(&settings, "calendar.place", &place_row);
    home_group(&place, &settings, root.clone(), write.clone(), hooks.clone());
    editor_group(&place, &settings, write.clone(), hooks.clone());

    let pull = adw::SwitchRow::builder()
        .title("Pull when Daftar starts")
        .active(settings.borrow().file.bool("git.pull_on_launch").unwrap_or(true))
        .build();
    let interval = adw::SpinRow::with_range(0.0, 1440.0, 5.0);
    interval.set_title("Sync every");
    interval.set_subtitle("Minutes between commit, pull and push; 0 is off. Keep it off while Obsidian's git plugin syncs the same folder");
    interval.set_value(settings.borrow().file.int("git.sync_interval").unwrap_or(0).max(0) as f64);
    let changed = {
        let (pull, interval, write, hooks) = (pull.clone(), interval.clone(), write.clone(), hooks.clone());
        Rc::new(move || {
            write("git.pull_on_launch", Value::Bool(pull.is_active()));
            write("git.sync_interval", Value::Int(interval.value() as i64));
            (hooks.git)(pull.is_active(), interval.value() as u32);
        })
    };
    {
        let changed = changed.clone();
        pull.connect_active_notify(move |_| changed());
    }
    interval.connect_value_notify(move |_| changed());
    place.put("git.pull_on_launch", &pull);
    place.put("git.sync_interval", &interval);
    from_vault(&settings, "git.pull_on_launch", &pull);
    from_vault(&settings, "git.sync_interval", &interval);
    // Settings › Vaults: the vaults this computer knows, then this clone's git.
    vaults_group(&place, &settings, &dialog, &hooks);
    if let Some(root) = root.as_deref() {
        vault_git_group(&place, root, &hooks);
    }
    files_group(&place, &settings, write.clone(), hooks.clone());
    notifications_group(&place, &settings, write.clone(), hooks.clone());
    capture_group(&place, &settings, write.clone());
    wakatime_group(&place, &settings, write.clone());
    more_rows(&place, &settings, write.clone(), &hooks);

    let path = settings.borrow().path.clone();
    let open = adw::ActionRow::builder()
        .title("This device's settings")
        .subtitle(gtk::glib::markup_escape_text(&path.to_string_lossy()))
        .activatable(true)
        .build();
    open.add_suffix(&gtk::Image::from_icon_name("document-open-symbolic"));
    open.connect_activated(move |row| {
        let launcher = gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(&path)));
        launcher.launch(row.root().and_downcast::<gtk::Window>().as_ref(), gtk::gio::Cancellable::NONE, |_| {});
    });
    place.put("config", &open);

    layout(&dialog, &place, root.as_deref());
    dialog.present(Some(parent));
}

/// The rows Settings made, by the key of the table (`daftar_core::settings_panes`)
/// they belong to, in the order made; `layout` puts each in its page and section.
#[derive(Default)]
struct Placer {
    rows: RefCell<Vec<(String, gtk::Widget)>>,
}

impl Placer {
    fn put(&self, key: &str, row: &impl IsA<gtk::Widget>) {
        self.rows.borrow_mut().push((key.to_string(), row.as_ref().clone()));
    }

    fn of(&self, key: &str) -> Vec<gtk::Widget> {
        self.rows.borrow().iter().filter(|(k, _)| k == key).map(|(_, row)| row.clone()).collect()
    }
}

/// A row of a key the device keeps alone, never the vault: it says so.
fn device_only(row: &impl IsA<adw::PreferencesRow>) {
    if let Some(action) = row.as_ref().downcast_ref::<adw::ActionRow>() {
        let own = action.subtitle().unwrap_or_default();
        let mark = Mark::DeviceOnly.words();
        action.set_subtitle(&if own.is_empty() { mark.to_string() } else { format!("{mark} · {own}") });
    } else {
        row.as_ref().set_tooltip_text(Some(Mark::DeviceOnly.words()));
    }
}

/// The rows of the keys Settings had no control for before the table:
/// the widths, the PDF's choices, the terminal, the scratchpad, the vault's
/// author, the concepts' actor, Today's layout, the sidebar and the
/// shortcuts sheet.
fn more_rows(place: &Placer, settings: &Rc<RefCell<AppSettings>>, write: impl Fn(&str, Value) + Clone + 'static, hooks: &Rc<Hooks>) {
    let file = settings.borrow().file.clone();
    for (key, title, low, high, default) in [
        ("appearance.text_width", "Line width", 0.0, 400.0, 0),
        ("appearance.block_width", "Wide block width", 0.0, 400.0, 0),
        ("terminal.font_size", "Text size", 9.0, 24.0, 13),
    ] {
        let row = adw::SpinRow::with_range(low, high, 1.0);
        row.set_title(title);
        row.set_value(file.int(key).unwrap_or(default) as f64);
        let (write, hooks) = (write.clone(), hooks.clone());
        row.connect_value_notify(move |row| {
            write(key, Value::Int(row.value() as i64));
            (hooks.reader)();
        });
        place.put(key, &row);
        from_vault(settings, key, &row);
    }
    for (key, title, default) in [
        ("export.contents", "Table of contents", false),
        ("export.landscape", "Landscape pages", false),
        ("sidebar.tags_folded", "Tags start folded", true),
    ] {
        let row = adw::SwitchRow::builder().title(title).active(file.bool(key).unwrap_or(default)).build();
        let write = write.clone();
        row.connect_active_notify(move |row| write(key, Value::Bool(row.is_active())));
        place.put(key, &row);
        from_vault(settings, key, &row);
    }
    let layout = adw::SwitchRow::builder()
        .title("Today: Show every section")
        .subtitle("Each part of Today its own card, as before the shorter Today")
        .active(file.string("today.layout").as_deref() == Some("full"))
        .build();
    {
        let write = write.clone();
        layout
            .connect_active_notify(move |row| write("today.layout", Value::String(if row.is_active() { "full" } else { "short" }.into())));
    }
    place.put("today.layout", &layout);
    from_vault(settings, "today.layout", &layout);
    for (key, title) in [
        ("terminal.shell", "Shell (empty is $SHELL)"),
        ("scratchpad.note", "Inbox note (empty is Scratchpad.md)"),
        ("scratchpad.folder", "Scratchpad folder"),
        ("git.name", "Name of the commits"),
        ("git.email", "Email of the commits"),
        ("okf.actor", "You, when you verify a concept"),
    ] {
        let row = adw::EntryRow::builder().title(title).show_apply_button(true).build();
        row.set_text(&file.string(key).unwrap_or_default());
        let write = write.clone();
        row.connect_apply(move |row| write(key, Value::String(row.text().trim().to_string())));
        place.put(key, &row);
        if Settings::is_device_only(key) {
            device_only(&row);
        } else {
            from_vault(settings, key, &row);
        }
    }
    let follows = adw::SwitchRow::builder()
        .title("Follow the vault's settings")
        .subtitle("The vault's .daftar.toml may set the app's settings; a key named in vault_settings stays this device's")
        .active(file.bool("vault_settings").unwrap_or(true))
        .build();
    {
        let write = write.clone();
        follows.connect_active_notify(move |row| write("vault_settings", Value::Bool(row.is_active())));
    }
    place.put("vault_settings", &follows);
    device_only(&follows);
    // The sidebar's rows, each with a switch: off hides it (`sidebar.hidden`).
    let areas = settings.borrow().vault().map_or_default(|root| daftar_core::Areas::in_vault(&root));
    let mut places: Vec<(String, String)> = Place::FIXED
        .iter()
        .filter(|place| place.is_built(Platform::Linux, daftar_core::CommandTable::shipped()))
        .map(|place| (place.id(), place.title().to_string()))
        .collect();
    places.extend(areas.list().iter().map(|area| (format!("area:{}", area.id), area.name.clone())));
    if !areas.is_empty() {
        places.push(("area:none".into(), "No area".into()));
    }
    for (id, title) in places {
        let hidden = daftar_core::Sidebar::of(&settings.borrow().file).hidden.contains(&id);
        let row = adw::SwitchRow::builder().title(&title).active(!hidden).build();
        let (settings, write) = (settings.clone(), write.clone());
        row.connect_active_notify(move |row| {
            let mut hidden = daftar_core::Sidebar::of(&settings.borrow().file).hidden;
            hidden.retain(|other| *other != id);
            if !row.is_active() {
                hidden.push(id.clone());
            }
            write("sidebar.hidden", Value::Strings(hidden));
        });
        place.put("sidebar.hidden", &row);
    }
    let shortcuts = adw::ButtonRow::builder().title("Keyboard Shortcuts").action_name("win.shortcuts").build();
    place.put("shortcuts", &shortcuts);
}

/// A key Settings has no control for: its value as the vault's file
/// writes it, read-only, with Open .daftar.toml.
fn listed_row(row: &Row, vault: &str) -> adw::ActionRow {
    let values = settings_panes::listed_value(row, vault);
    let subtitle = if values.is_empty() { "Not set in .daftar.toml".to_string() } else { values.join("\n") };
    let line = adw::ActionRow::builder().title(row.title).subtitle(gtk::glib::markup_escape_text(&subtitle)).subtitle_lines(6).build();
    line.add_suffix(
        &gtk::Button::builder()
            .icon_name("document-edit-symbolic")
            .tooltip_text("Open .daftar.toml")
            .valign(gtk::Align::Center)
            .action_name("win.open-daftar-toml")
            .css_classes(["flat"])
            .build(),
    );
    line
}

/// The pages of the table, App's then This Vault's, each section a group
/// with its title; the first group of a This Vault page says where its
/// settings are kept. Then the search page, Ctrl+F in the dialog.
fn layout(dialog: &adw::PreferencesDialog, place: &Placer, root: Option<&Path>) {
    let vault_text = root.and_then(|root| std::fs::read_to_string(root.join(daftar_core::VaultSettings::FILE)).ok());
    let header = root.map(|root| {
        let name = root.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        settings_panes::vault_header(&name, Git::read_only(root), vault_text.is_some())
    });
    let vault_text = vault_text.unwrap_or_default();
    let mut pages: Vec<(Page, adw::PreferencesPage)> = Vec::new();
    for (page, sections) in settings_panes::pages(Platform::Linux) {
        let shown = adw::PreferencesPage::builder().title(page.title()).icon_name(page.icon()).build();
        let mut first = true;
        for section in sections {
            let group = adw::PreferencesGroup::builder().title(section).build();
            let mut filled = false;
            if page.group() == Group::Vault && first {
                if let Some(header) = &header {
                    group.set_description(Some(header));
                    group.add(&adw::ButtonRow::builder().title("Open .daftar.toml").action_name("win.open-daftar-toml").build());
                    filled = true;
                }
                first = false;
            }
            for row in settings_panes::rows(Platform::Linux).into_iter().filter(|r| r.page == page && r.section == section) {
                if row.kind == Kind::Listed {
                    let listed = listed_row(row, &vault_text);
                    place.put(row.key, &listed);
                    group.add(&listed);
                    filled = true;
                    continue;
                }
                for widget in place.of(row.key) {
                    group.add(&widget);
                    filled = true;
                }
            }
            if filled {
                shown.add(&group);
            }
        }
        dialog.add(&shown);
        pages.push((page, shown));
    }
    search_page(dialog, place, pages);
}

/// Settings' own search (section 14.4): every word of the query in a row's
/// title, section, page, key or aliases, as `settings_panes::find` reads
/// them; a result opens its page and gives its row the focus.
fn search_page(dialog: &adw::PreferencesDialog, place: &Placer, pages: Vec<(Page, adw::PreferencesPage)>) {
    let page = adw::PreferencesPage::builder().title("Search").icon_name("system-search-symbolic").build();
    let entry = gtk::SearchEntry::builder().placeholder_text("Search Settings").hexpand(true).build();
    let top = adw::PreferencesGroup::new();
    top.add(&entry);
    page.add(&top);
    let results = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).visible(false).build();
    // No match is the empty state on the page, not a row of the list.
    let nothing = adw::Bin::new();
    let holder = adw::PreferencesGroup::new();
    holder.add(&results);
    holder.add(&nothing);
    page.add(&holder);
    dialog.add(&page);
    let widgets: Vec<(String, gtk::Widget)> = place.rows.borrow().clone();
    let results_weak = results.downgrade();
    let (dialog_weak, pages) = (dialog.downgrade(), Rc::new(pages));
    entry.connect_search_changed(move |entry| {
        results.remove_all();
        nothing.set_child(gtk::Widget::NONE);
        let query = entry.text().to_string();
        let found = if query.trim().is_empty() { vec![] } else { settings_panes::find(&query, Platform::Linux) };
        results.set_visible(!found.is_empty());
        if found.is_empty() && !query.trim().is_empty() {
            let state = daftar_core::EmptyStates::settings_search(&query);
            nothing.set_child(Some(&crate::empty_state::empty_state(&state, true, None)));
        }
        for row in found {
            let line = adw::ActionRow::builder().title(row.title).subtitle(row.place()).activatable(true).build();
            let (dialog, pages, key, at) = (dialog_weak.clone(), pages.clone(), row.key, row.page);
            let target = widgets.iter().find(|(k, _)| k == key).map(|(_, w)| w.clone());
            line.connect_activated(move |_| {
                let Some(dialog) = dialog.upgrade() else { return };
                if let Some((_, shown)) = pages.iter().find(|(page, _)| *page == at) {
                    dialog.set_visible_page(shown);
                }
                if let Some(target) = target.clone() {
                    reveal(target);
                }
            });
            results.append(&line);
        }
    });
    // Enter opens the first result, Down goes into the list.
    {
        let results = results_weak.clone();
        entry.connect_activate(move |_| {
            if let Some(first) = results.upgrade().and_then(|list| list.row_at_index(0)) {
                first.activate();
            }
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key != gtk::gdk::Key::Down {
            return gtk::glib::Propagation::Proceed;
        }
        match results_weak.upgrade().and_then(|list| list.row_at_index(0)) {
            Some(first) => {
                first.grab_focus();
                gtk::glib::Propagation::Stop
            }
            None => gtk::glib::Propagation::Proceed,
        }
    });
    entry.add_controller(keys);
    let controller = gtk::ShortcutController::new();
    controller.set_scope(gtk::ShortcutScope::Managed);
    let (dialog_weak, page_weak, entry_weak) = (dialog.downgrade(), page.downgrade(), entry.downgrade());
    controller.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("<Control>f"),
        Some(gtk::CallbackAction::new(move |_, _| {
            if let (Some(dialog), Some(page), Some(entry)) = (dialog_weak.upgrade(), page_weak.upgrade(), entry_weak.upgrade()) {
                dialog.set_visible_page(&page);
                entry.grab_focus();
            }
            gtk::glib::Propagation::Stop
        })),
    ));
    dialog.add_controller(controller);
}

/// Takes the eye to [target] once its page is on screen (section 14.4):
/// scrolled into view, given the focus, and marked for two seconds.
fn reveal(target: gtk::Widget) {
    let mut tries = 0;
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
        tries += 1;
        if !target.is_mapped() && tries < 40 {
            return gtk::glib::ControlFlow::Continue;
        }
        if let Some(viewport) = target.ancestor(gtk::Viewport::static_type()).and_downcast::<gtk::Viewport>() {
            viewport.scroll_to(&target, None);
        }
        target.grab_focus();
        target.add_css_class("daftar-found");
        let marked = target.downgrade();
        gtk::glib::timeout_add_local_once(FOUND_MARK, move || {
            if let Some(target) = marked.upgrade() {
                target.remove_css_class("daftar-found");
            }
        });
        gtk::glib::ControlFlow::Break
    });
}

/// How long a setting found by the search stays marked.
const FOUND_MARK: std::time::Duration = std::time::Duration::from_secs(2);

/// Settings › Files: the names hidden in any folder, and showing them anyway.
fn files_group(place: &Placer, settings: &Rc<RefCell<AppSettings>>, write: impl Fn(&str, Value) + Clone + 'static, hooks: Rc<Hooks>) {
    let file = &settings.borrow().file;
    let names = file.strings("files.hidden").unwrap_or_else(|| daftar_core::HIDDEN_NAMES.map(String::from).to_vec());
    let row = adw::EntryRow::builder().title("Hidden files, with commas between them").show_apply_button(true).build();
    row.set_text(&names.join(", "));
    let show = adw::SwitchRow::builder().title("Show hidden files").active(file.bool("files.show_hidden").unwrap_or(false)).build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        row.connect_apply(move |row| {
            let names: Vec<String> = row.text().split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
            write("files.hidden", Value::Strings(names));
            (hooks.hidden)();
        });
    }
    show.connect_active_notify(move |row| {
        write("files.show_hidden", Value::Bool(row.is_active()));
        (hooks.hidden)();
    });
    row.set_tooltip_text(Some("Files with these names, in any folder, and the excluded files are not in the file tree, quick open, search or the graph. A link to one still opens it."));
    place.put("files.hidden", &row);
    place.put("files.show_hidden", &show);
    from_vault(settings, "files.hidden", &row);
    from_vault(settings, "files.show_hidden", &show);
}

/// What `editor.nvim_config` may be, and how each reads.
const NVIM_CONFIGS: [(&str, &str); 2] = [("user", "Mine (init.lua)"), ("clean", "None (--clean)")];

/// Settings › Editor: Neovim mode, the nvim it runs and the config it loads,
/// as the Mac's Settings › Editor has them.
fn editor_group(place: &Placer, settings: &Rc<RefCell<AppSettings>>, write: impl Fn(&str, Value) + Clone + 'static, hooks: Rc<Hooks>) {
    let file = &settings.borrow().file;
    let live = adw::SwitchRow::builder()
        .title("Live preview")
        .subtitle("Away from the cursor's line the marks hide, so the note reads as it will look")
        .active(file.bool("editor.live_preview").unwrap_or(true))
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        live.connect_active_notify(move |row| {
            write("editor.live_preview", Value::Bool(row.is_active()));
            (hooks.editor)();
        });
    }
    place.put("editor.live_preview", &live);
    from_vault(settings, "editor.live_preview", &live);
    let bar = adw::SwitchRow::builder()
        .title("Format bar")
        .subtitle("Bold, italic, highlight, code, strike and link, over the selected text")
        .active(file.bool("editor.format_bar").unwrap_or(true))
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        bar.connect_active_notify(move |row| {
            write("editor.format_bar", Value::Bool(row.is_active()));
            (hooks.editor)();
        });
    }
    place.put("editor.format_bar", &bar);
    from_vault(settings, "editor.format_bar", &bar);
    let slash = adw::SwitchRow::builder()
        .title("Slash bar")
        .subtitle("A / at the start of a line or after a space lists things to insert, filtered as you type")
        .active(settings.borrow().slash_menu())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        slash.connect_active_notify(move |row| {
            write("editor.slash_menu", Value::Bool(row.is_active()));
            (hooks.editor)();
        });
    }
    place.put("editor.slash_menu", &slash);
    from_vault(settings, "editor.slash_menu", &slash);
    let focus = adw::SwitchRow::builder()
        .title("Focus mode")
        .subtitle("Every paragraph but the cursor's is dimmed")
        .active(settings.borrow().focus())
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        focus.connect_active_notify(move |row| {
            write("editor.focus", Value::Bool(row.is_active()));
            (hooks.editor)();
        });
    }
    place.put("editor.focus", &focus);
    from_vault(settings, "editor.focus", &focus);
    let format = adw::SwitchRow::builder()
        .title("Format on leaving")
        .subtitle("A note you typed in is formatted with daftar-cli fmt when you leave the editor, never while you type")
        .active(file.bool("editor.format_on_save").unwrap_or(true))
        .build();
    {
        let write = write.clone();
        format.connect_active_notify(move |row| write("editor.format_on_save", Value::Bool(row.is_active())));
    }
    place.put("editor.format_on_save", &format);
    from_vault(settings, "editor.format_on_save", &format);
    let neovide = adw::SwitchRow::builder()
        .title("Edit in Neovide")
        .subtitle("Ctrl+E opens the note in Neovide's own window; the page follows what it writes")
        .active(file.bool("editor.neovide").unwrap_or(false))
        .build();
    {
        let write = write.clone();
        neovide.connect_active_notify(move |row| write("editor.neovide", Value::Bool(row.is_active())));
    }
    place.put("editor.neovide", &neovide);
    let vim = adw::SwitchRow::builder().title("Edit with Neovim").active(file.bool("editor.vim_mode").unwrap_or(false)).build();
    let path = adw::EntryRow::builder().title("nvim (empty finds it on $PATH)").show_apply_button(true).build();
    path.set_text(&file.string("editor.nvim").unwrap_or_default());
    let found = adw::ActionRow::builder().title("Runs").build();
    let show_found = {
        let found = found.clone();
        move |configured: &str| {
            if let Some(nvim) = daftar_core::NeovimClient::locate(configured) {
                found.set_subtitle(&nvim.to_string_lossy());
                found.remove_css_class("error");
            } else {
                found.set_subtitle("nvim is not found: pacman -S neovim");
                found.add_css_class("error");
            }
        }
    };
    show_found(&path.text());
    // A path of the person's own, as the file may name, is kept as a third choice.
    let configured = file.string("editor.nvim_config").unwrap_or_else(|| "user".into());
    let mut choices: Vec<(String, String)> = NVIM_CONFIGS.iter().map(|(key, name)| (key.to_string(), name.to_string())).collect();
    if !NVIM_CONFIGS.iter().any(|(key, _)| *key == configured) {
        choices.push((configured.clone(), configured.clone()));
    }
    let names: Vec<&str> = choices.iter().map(|(_, name)| name.as_str()).collect();
    let config = adw::ComboRow::builder()
        .title("Configuration")
        .model(&gtk::StringList::new(&names))
        .selected(choices.iter().position(|(key, _)| *key == configured).unwrap_or(0) as u32)
        .build();
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        vim.connect_active_notify(move |row| {
            write("editor.vim_mode", Value::Bool(row.is_active()));
            (hooks.editor)();
        });
    }
    {
        let (write, hooks) = (write.clone(), hooks.clone());
        path.connect_apply(move |row| {
            let text = row.text().trim().to_string();
            show_found(&text);
            write("editor.nvim", Value::String(text));
            (hooks.editor)();
        });
    }
    config.connect_selected_notify(move |row| {
        let Some((key, _)) = choices.get(row.selected() as usize) else { return };
        write("editor.nvim_config", Value::String(key.clone()));
        (hooks.editor)();
    });
    vim.set_subtitle(
        "Your Neovim owns the buffer and writes the file; your config sees g:daftar = 1, and Ctrl shortcuts stay with the app",
    );
    place.put("editor.vim_mode", &vim);
    place.put("editor.nvim", &path);
    place.put("editor.nvim", &found);
    place.put("editor.nvim_config", &config);
}

/// Settings › Notifications: a meeting before it starts, and the morning's
/// digest of the tasks due, as `[notifications]` in the file has them.
fn notifications_group(
    place: &Placer,
    settings: &Rc<RefCell<AppSettings>>,
    write: impl Fn(&str, Value) + Clone + 'static,
    hooks: Rc<Hooks>,
) {
    let file = settings.borrow().file.clone();
    let meetings = adw::SwitchRow::builder().title("Before a meeting").active(file.bool("notifications.meetings").unwrap_or(true)).build();
    let lead = adw::SpinRow::with_range(0.0, 120.0, 1.0);
    lead.set_title("Minutes before");
    lead.set_value(file.int("notifications.meeting_lead").unwrap_or(5).max(0) as f64);
    let digest = adw::SwitchRow::builder().title("Morning digest").active(file.bool("notifications.digest").unwrap_or(true)).build();
    let time = adw::EntryRow::builder().title("Digest at (HH:MM)").show_apply_button(true).build();
    time.set_text(&file.string("notifications.digest_time").unwrap_or_else(|| "09:00".into()));
    let replan = Rc::new(move || (hooks.notifications)());
    {
        let (write, replan, lead) = (write.clone(), replan.clone(), lead.clone());
        meetings.connect_active_notify(move |row| {
            lead.set_sensitive(row.is_active());
            write("notifications.meetings", Value::Bool(row.is_active()));
            replan();
        });
    }
    {
        let (write, replan) = (write.clone(), replan.clone());
        lead.connect_value_notify(move |row| {
            write("notifications.meeting_lead", Value::Int(row.value() as i64));
            replan();
        });
    }
    {
        let (write, replan, time) = (write.clone(), replan.clone(), time.clone());
        digest.connect_active_notify(move |row| {
            time.set_sensitive(row.is_active());
            write("notifications.digest", Value::Bool(row.is_active()));
            replan();
        });
    }
    time.connect_apply(move |row| {
        let text = row.text().trim().to_string();
        if chrono::NaiveTime::parse_from_str(&text, "%H:%M").is_err() {
            row.add_css_class("error");
            return;
        }
        row.remove_css_class("error");
        write("notifications.digest_time", Value::String(text));
        replan();
    });
    lead.set_sensitive(meetings.is_active());
    time.set_sensitive(digest.is_active());
    meetings.set_subtitle("The meetings of the week notes in Calendar/");
    digest.set_subtitle("The tasks due and late, each morning");
    place.put("notifications.meetings", &meetings);
    place.put("notifications.meeting_lead", &lead);
    place.put("notifications.digest", &digest);
    place.put("notifications.digest_time", &time);
    from_vault(settings, "notifications.meetings", &meetings);
    from_vault(settings, "notifications.meeting_lead", &lead);
    from_vault(settings, "notifications.digest", &digest);
    from_vault(settings, "notifications.digest_time", &time);
}

/// Settings › Quick Capture: the note a capture goes to, and the heading.
fn capture_group(place: &Placer, settings: &Rc<RefCell<AppSettings>>, write: impl Fn(&str, Value) + Clone + 'static) {
    let about = format!(
        "daftar --capture opens it from any app: bind it in the compositor, and float the window titled “{}”. “daily” is today's daily note; a path such as Inbox.md names one note. Return adds the line, Ctrl+Return adds it as a task.",
        crate::capture::TITLE
    );
    for (key, title, default) in [("capture.target", "Note", "daily"), ("capture.heading", "Under the heading (empty is the end)", "")] {
        let row = adw::EntryRow::builder().title(title).show_apply_button(true).build();
        row.set_text(&settings.borrow().file.string(key).unwrap_or_else(|| default.into()));
        let write = write.clone();
        row.connect_apply(move |row| write(key, Value::String(row.text().trim().to_string())));
        row.set_tooltip_text(Some(&about));
        place.put(key, &row);
        from_vault(settings, key, &row);
    }
}

/// Settings › WakaTime: off at first, as on the Mac.
fn wakatime_group(place: &Placer, settings: &Rc<RefCell<AppSettings>>, write: impl Fn(&str, Value) + Clone + 'static) {
    let configured = settings.borrow().file.string("wakatime.cli").unwrap_or_default();
    let description = match crate::wakatime::cli(&configured) {
        Some(_) => "Uses wakatime-cli and the key in ~/.wakatime.cfg. The note's path and the vault's name leave this computer.",
        None => {
            "wakatime-cli is not installed: yay -S wakatime, or install a WakaTime editor plugin. The key is read from ~/.wakatime.cfg."
        }
    };
    let send = adw::SwitchRow::builder()
        .title("Send reading and writing time to WakaTime")
        .subtitle(description)
        .active(settings.borrow().file.bool("wakatime.enabled").unwrap_or(false))
        .build();
    {
        let write = write.clone();
        send.connect_active_notify(move |row| write("wakatime.enabled", Value::Bool(row.is_active())));
    }
    place.put("wakatime.enabled", &send);
    let cli = adw::EntryRow::builder().title("wakatime-cli (empty finds it)").show_apply_button(true).build();
    cli.set_text(&configured);
    cli.connect_apply(move |row| write("wakatime.cli", Value::String(row.text().trim().to_string())));
    place.put("wakatime.cli", &cli);
}

/// Settings › Home: the picture behind the home page, chosen or cleared.
fn home_group(
    place: &Placer,
    settings: &Rc<RefCell<AppSettings>>,
    root: Option<PathBuf>,
    write: impl Fn(&str, Value) + Clone + 'static,
    hooks: Rc<Hooks>,
) {
    let row = adw::ActionRow::builder()
        .title("Picture")
        .tooltip_text("The picture fills the page a tab shows with no note open: PNG, JPEG or WebP; one in the vault is kept as its path in the vault.")
        .build();
    let preview =
        gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).width_request(96).height_request(60).css_classes(["card"]).build();
    preview.set_overflow(gtk::Overflow::Hidden);
    row.add_prefix(&preview);
    let choose = gtk::Button::builder().label("Choose…").valign(gtk::Align::Center).build();
    let clear = gtk::Button::builder().label("Clear").valign(gtk::Align::Center).build();
    row.add_suffix(&choose);
    row.add_suffix(&clear);
    let show = {
        let (row, preview, clear, root) = (row.clone(), preview, clear.clone(), root.clone());
        Rc::new(move |setting: &str| {
            let path = daftar_core::home::picture_path(setting, root.as_deref(), &gtk::glib::home_dir());
            let missing = !setting.is_empty() && !path.as_deref().is_some_and(Path::is_file);
            let text = if setting.is_empty() {
                "None".to_string()
            } else if missing {
                format!("{setting} (not found)")
            } else {
                setting.to_string()
            };
            row.set_subtitle(&gtk::glib::markup_escape_text(&text));
            preview.set_paintable(None::<&gtk::gdk::Paintable>);
            if let Some(path) = path.filter(|p| p.is_file()) {
                let preview = preview.downgrade();
                gtk::glib::spawn_future_local(async move {
                    let texture = crate::home::texture(path).await;
                    if let Some(preview) = preview.upgrade() {
                        preview.set_paintable(texture.as_ref());
                    }
                });
            }
            clear.set_sensitive(!setting.is_empty());
        })
    };
    show(&settings.borrow().file.string("home.image").unwrap_or_default());
    let set = {
        let show = show.clone();
        Rc::new(move |setting: String| {
            write("home.image", Value::String(setting.clone()));
            show(&setting);
            (hooks.home)();
        })
    };
    {
        let set = set.clone();
        clear.connect_clicked(move |_| set(String::new()));
    }
    choose.connect_clicked(move |button| {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Pictures"));
        filter.add_pixbuf_formats();
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder().title("Choose a Picture").modal(true).filters(&filters).build();
        let (set, root) = (set.clone(), root.clone());
        dialog.open(button.root().and_downcast::<gtk::Window>().as_ref(), gtk::gio::Cancellable::NONE, move |result| {
            let Some(path) = result.ok().and_then(|file| file.path()) else { return };
            set(setting_for(&path, root.as_deref(), &gtk::glib::home_dir()));
        });
    });
    place.put("home.image", &row);
    if settings.borrow().is_from_vault("home.image") {
        row.set_subtitle(&gtk::glib::markup_escape_text(&format!("{} · {FROM_VAULT}", row.subtitle().unwrap_or_default())));
        if !settings.borrow().can_change("home.image") {
            row.set_sensitive(false);
            row.set_tooltip_text(Some(FROM_VAULT_TIP));
        }
    }
}

/// Settings › Vault: every vault of the list with Switch and Forget. The
/// vault in use cannot be forgotten, and a missing one is not opened.
fn vaults_group(place: &Placer, settings: &Rc<RefCell<AppSettings>>, dialog: &adw::PreferencesDialog, hooks: &Rc<Hooks>) {
    for entry in settings.borrow().vaults(&gtk::glib::home_dir()).entries() {
        let state = if entry.is_missing() {
            " · missing"
        } else if entry.in_use {
            " · in use"
        } else {
            ""
        };
        let row = adw::ActionRow::builder().title(&entry.name).subtitle(format!("{}{state}", entry.text)).use_markup(false).build();
        let switch =
            gtk::Button::builder().label("Switch").valign(gtk::Align::Center).sensitive(!entry.in_use && !entry.is_missing()).build();
        let forget = gtk::Button::builder().label("Forget").valign(gtk::Align::Center).sensitive(!entry.in_use).build();
        {
            let (hooks, dialog, path) = (hooks.clone(), dialog.clone(), entry.path.clone());
            switch.connect_clicked(move |_| {
                // The page is the old vault's: it closes, and the vault changes.
                dialog.close();
                (hooks.switch_vault)(path.clone());
            });
        }
        {
            let (hooks, dialog, folder, name) = (hooks.clone(), dialog.clone(), entry.text.clone(), entry.name);
            forget.connect_clicked(move |_| {
                dialog.close();
                (hooks.forget_vault)(&folder, &name);
            });
        }
        row.add_suffix(&switch);
        row.add_suffix(&forget);
        row.set_tooltip_text(Some("Switch changes to it at once, with no restart; Open Vault… adds one. Forget takes a vault out of this list and touches no file."));
        place.put("vault", &row);
    }
}

/// Settings › Vault › Git, for the vault that is open, only when it is a
/// repository: what this clone is, in its own git config, so it is never
/// committed and a shell reads the same (docs/specs/read-only-vault.md).
/// Each field writes its key with `git config --local`; emptied, it unsets it.
fn vault_git_group(place: &Placer, root: &Path, hooks: &Rc<Hooks>) {
    let git = Rc::new(Git::new(root));
    if !git.is_repository() {
        return;
    }
    let failed = {
        let hooks = hooks.clone();
        move |what: &str, failure: &dyn std::fmt::Display| (hooks.notice)(&format!("{what} was not saved: {failure}"))
    };

    let read_only = adw::SwitchRow::builder()
        .title("Read-only")
        .subtitle("Daftar pulls and never writes: no edit, no commit, no push. Changes this clone already has stay as they are.")
        .active(git.is_read_only())
        .build();
    {
        let (git, hooks, failed) = (git.clone(), hooks.clone(), failed.clone());
        read_only.connect_active_notify(move |row| {
            if let Err(failure) = git.set_read_only(row.is_active()) {
                failed("Read-only", &failure);
            }
            (hooks.read_only)();
        });
    }
    place.put("git.read_only", &read_only);

    let address = adw::EntryRow::builder().title("Address").show_apply_button(true).build();
    address.set_text(&git.address().unwrap_or_default());
    address.set_tooltip_text(Some(
        "Where this clone pulls from and pushes to. Nothing is fetched until the next sync, which says so when the new address does not answer or holds another history.",
    ));
    {
        let (git, hooks, failed) = (git.clone(), hooks.clone(), failed.clone());
        address.connect_apply(move |row| {
            let text = row.text().trim().to_string();
            if text.is_empty() {
                // An empty address is refused, and the old one stays.
                row.set_text(&git.address().unwrap_or_default());
                (hooks.notice)("The address cannot be empty. The old one is kept.");
                return;
            }
            match git.set_address(&text) {
                Ok(()) => (hooks.notice)("The address is set. The next sync uses it."),
                Err(failure) => failed("The address", &failure),
            }
        });
    }
    place.put("git.address", &address);

    for (key, title) in [("user.name", "Name"), ("user.email", "Email")] {
        let row = adw::EntryRow::builder().title(title).show_apply_button(true).build();
        row.set_text(&git.local(key).unwrap_or_default());
        row.set_tooltip_text(Some(
            "The author of this clone's commits. Empty is the vault's git.name and git.email, else this computer's.",
        ));
        let (git, failed) = (git.clone(), failed.clone());
        row.connect_apply(move |row| {
            if let Err(failure) = git.set_local(key, Some(row.text().as_str())) {
                failed(title, &failure);
            }
        });
        place.put("git.address", &row);
    }

    let key = adw::ActionRow::builder().title("SSH key").build();
    let choose = gtk::Button::builder().label("Choose…").valign(gtk::Align::Center).build();
    let generate = gtk::Button::builder()
        .label("Generate")
        .valign(gtk::Align::Center)
        .tooltip_text("A new key for this clone in ~/.ssh, with no passphrase; give its public key to the remote")
        .build();
    let clear = gtk::Button::builder().label("Clear").valign(gtk::Align::Center).build();
    key.add_suffix(&choose);
    key.add_suffix(&generate);
    key.add_suffix(&clear);
    // A command the app did not write is shown as text, and not changed:
    // Choose, Generate and Clear are off for it.
    let show = {
        let (git, key, clear, choose, generate) = (git.clone(), key.clone(), clear.clone(), choose.clone(), generate.clone());
        Rc::new(move || {
            let command = git.local("core.sshCommand");
            let text = match &command {
                None => "None: this computer's own keys".to_string(),
                Some(command) => Git::ssh_key(command).map_or_else(|| command.clone(), |file| file.to_string_lossy().into_owned()),
            };
            key.set_subtitle(&gtk::glib::markup_escape_text(&text));
            let ours = command.as_deref().is_none_or(|command| Git::ssh_key(command).is_some());
            clear.set_sensitive(command.is_some() && ours);
            choose.set_sensitive(ours);
            generate.set_sensitive(ours);
        })
    };
    show();
    let set = {
        let (git, show, failed) = (git.clone(), show, failed.clone());
        Rc::new(move |file: Option<&Path>| {
            let command = file.map(Git::ssh_command_for_key);
            if let Err(failure) = git.set_local("core.sshCommand", command.as_deref()) {
                failed("The SSH key", &failure);
            }
            show();
        })
    };
    {
        let set = set.clone();
        clear.connect_clicked(move |_| set(None));
    }
    {
        let set = set.clone();
        choose.connect_clicked(move |button| {
            let dialog = gtk::FileDialog::builder().title("Choose a Private Key").modal(true).build();
            dialog.set_initial_folder(Some(&gtk::gio::File::for_path(gtk::glib::home_dir().join(".ssh"))));
            let set = set.clone();
            dialog.open(button.root().and_downcast::<gtk::Window>().as_ref(), gtk::gio::Cancellable::NONE, move |result| {
                if let Some(path) = result.ok().and_then(|file| file.path()) {
                    set(Some(&path));
                }
            });
        });
    }
    {
        let hooks = hooks.clone();
        generate.connect_clicked(move |button| match git.generate_key(&gtk::glib::home_dir().join(".ssh"), &Git::host()) {
            Ok((file, public)) => {
                set(Some(&file));
                public_key(button, &file, &public);
            }
            Err(why) => (hooks.notice)(&format!("No key was made: {why}")),
        });
    }
    place.put("git.address", &key);
}

/// The public key of a key just made, to give the remote, with Copy.
fn public_key(over: &impl IsA<gtk::Widget>, file: &Path, public: &str) {
    let alert = adw::AlertDialog::builder()
        .heading("The Key Is Made")
        .body(format!(
            "{} is this clone's key now. Give the remote its public key, as a deploy key; without write access, the remote refuses this clone's pushes.",
            file.display()
        ))
        .build();
    let text = gtk::Label::builder()
        .label(public)
        .selectable(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::Char)
        .css_classes(["monospace"])
        .build();
    alert.set_extra_child(Some(&text));
    alert.add_responses(&[("close", "Close"), ("copy", "Copy")]);
    alert.set_response_appearance("copy", adw::ResponseAppearance::Suggested);
    alert.set_default_response(Some("copy"));
    let public = public.to_string();
    alert.connect_response(Some("copy"), move |alert, _| alert.clipboard().set_text(&public));
    alert.present(Some(over));
}

/// How the config file keeps a chosen picture: its path in the vault, a
/// `~` path, or the absolute path, as the Mac keeps it.
pub fn setting_for(path: &Path, vault: Option<&Path>, home: &Path) -> String {
    if let Some(inside) = vault.and_then(|vault| path.strip_prefix(vault).ok()) {
        return inside.to_string_lossy().into_owned();
    }
    if let Ok(inside) = path.strip_prefix(home) {
        return format!("~/{}", inside.to_string_lossy());
    }
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_kept_in_the_vault_then_home_then_whole() {
        let (vault, home) = (Path::new("/home/x/org"), Path::new("/home/x"));
        assert_eq!(setting_for(Path::new("/home/x/org/Attachments/sea.jpg"), Some(vault), home), "Attachments/sea.jpg");
        assert_eq!(setting_for(Path::new("/home/x/Pictures/a.png"), Some(vault), home), "~/Pictures/a.png");
        assert_eq!(setting_for(Path::new("/srv/a.png"), None, home), "/srv/a.png");
    }

    /// docs/specs/redesign.md, 14.4: a found setting far down its page is
    /// scrolled into view, takes the focus and is marked. Needs a display:
    /// `xvfb-run -a cargo test -p daftar -- --ignored a_found_setting`.
    #[test]
    #[ignore = "needs a display"]
    fn a_found_setting_is_scrolled_to_focused_and_marked() {
        use crate::vault_checks::tests::{on_a_loop_of_its_own, wait};
        on_a_loop_of_its_own(|context| {
            gtk::init().unwrap();
            adw::init().unwrap();
            let page = adw::PreferencesPage::new();
            let group = adw::PreferencesGroup::builder().title("Many").build();
            let rows: Vec<adw::SwitchRow> = (0..60).map(|i| adw::SwitchRow::builder().title(format!("Row {i}")).build()).collect();
            for row in &rows {
                group.add(row);
            }
            page.add(&group);
            let window = gtk::Window::builder().default_width(600).default_height(400).child(&page).build();
            window.present();
            let last = rows.last().unwrap().clone();
            assert!(wait(context, || last.is_mapped() || page.height() > 0));
            reveal(last.clone().upcast());
            assert!(wait(context, || last.has_css_class("daftar-found")));
            assert!(last.has_focus() || last.is_focus(), "the found row has the focus");
            assert!(wait(context, || {
                let bounds = last.compute_bounds(&page).unwrap();
                bounds.y() >= 0.0 && bounds.y() + bounds.height() <= page.height() as f32 + 1.0
            }));
            window.close();
        });
    }
}
