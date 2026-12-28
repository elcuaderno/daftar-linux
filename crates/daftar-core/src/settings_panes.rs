//! Where each setting has its place in Settings (`docs/specs/redesign.md`,
//! section 14), the port of `SettingsPanes.swift` grown by a group: two
//! groups (App, This Vault), their pages, the sections under a title, the
//! key, the row's title and the words a search also finds it by. The window,
//! its search and the tests read this table; a control is placed by its row.
//! A key of the template is either given a row here or named in [FILE_ONLY]
//! with the reason it has none.

use crate::config::ConfigFile;
use crate::settings::{Platform, Settings};

/// The two groups, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// How Daftar looks and behaves on this device.
    App,
    /// The open vault's own rules, kept in its `.daftar.toml`.
    Vault,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::App => "App",
            Group::Vault => "This Vault",
        }
    }
}

/// The pages, in the window's order: App's, then This Vault's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Reading,
    Editor,
    Notifications,
    Capture,
    Terminal,
    Privacy,
    Vaults,
    Sync,
    Tasks,
    Calendar,
    Files,
    Home,
    Concepts,
}

impl Page {
    pub const ALL: [Page; 15] = [
        Page::General,
        Page::Appearance,
        Page::Reading,
        Page::Editor,
        Page::Notifications,
        Page::Capture,
        Page::Terminal,
        Page::Privacy,
        Page::Vaults,
        Page::Sync,
        Page::Tasks,
        Page::Calendar,
        Page::Files,
        Page::Home,
        Page::Concepts,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Appearance => "Appearance",
            Page::Reading => "Reading",
            Page::Editor => "Editor",
            Page::Notifications => "Notifications",
            Page::Capture => "Capture",
            Page::Terminal => "Terminal",
            Page::Privacy => "Privacy",
            Page::Vaults => "Vaults",
            Page::Sync => "Sync",
            Page::Tasks => "Tasks",
            Page::Calendar => "Calendar",
            Page::Files => "Files",
            Page::Home => "Home",
            Page::Concepts => "Concepts",
        }
    }

    pub fn group(self) -> Group {
        match self {
            Page::General
            | Page::Appearance
            | Page::Reading
            | Page::Editor
            | Page::Notifications
            | Page::Capture
            | Page::Terminal
            | Page::Privacy => Group::App,
            Page::Vaults | Page::Sync | Page::Tasks | Page::Calendar | Page::Files | Page::Home | Page::Concepts => Group::Vault,
        }
    }

    /// Its symbolic icon on Linux.
    pub fn icon(self) -> &'static str {
        match self {
            Page::General => "preferences-system-symbolic",
            Page::Appearance => "preferences-desktop-appearance-symbolic",
            Page::Reading => "accessories-dictionary-symbolic",
            Page::Editor => "document-edit-symbolic",
            Page::Notifications => "preferences-system-notifications-symbolic",
            Page::Capture => "document-new-symbolic",
            Page::Terminal => "utilities-terminal-symbolic",
            Page::Privacy => "security-medium-symbolic",
            Page::Vaults => "folder-symbolic",
            Page::Sync => "emblem-synchronizing-symbolic",
            Page::Tasks => "checkbox-checked-symbolic",
            Page::Calendar => "x-office-calendar-symbolic",
            Page::Files => "folder-documents-symbolic",
            Page::Home => "go-home-symbolic",
            Page::Concepts => "x-office-document-symbolic",
        }
    }
}

/// Which apps have a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    All,
    Desktop,
    Mac,
    Linux,
    Android,
    MacAndAndroid,
}

impl On {
    fn has(self, platform: Platform) -> bool {
        match self {
            On::All => true,
            On::Desktop => platform != Platform::Android,
            On::Mac => platform == Platform::Macos,
            On::Linux => platform == Platform::Linux,
            On::Android => platform == Platform::Android,
            On::MacAndAndroid => platform != Platform::Linux,
        }
    }
}

/// What a row holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A control that changes the key.
    Control,
    /// No control: the value as the file writes it, and Open .daftar.toml.
    Listed,
    /// A button or a line that is no key of the file (the shortcuts sheet,
    /// the settings file's path, the clone's git config).
    Other,
}

/// One row of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub page: Page,
    /// The title of the section it is under.
    pub section: &'static str,
    /// The key, as `section.key` of the settings file, or the start of a
    /// section of rules (`tasks.statuses`).
    pub key: &'static str,
    pub title: &'static str,
    /// Words a search also finds it by.
    pub aliases: &'static [&'static str],
    pub kind: Kind,
    pub on: On,
}

const fn row(page: Page, section: &'static str, key: &'static str, title: &'static str, aliases: &'static [&'static str]) -> Row {
    Row { page, section, key, title, aliases, kind: Kind::Control, on: On::All }
}

const fn listed(page: Page, section: &'static str, key: &'static str, title: &'static str) -> Row {
    Row { page, section, key, title, aliases: &[], kind: Kind::Listed, on: On::All }
}

impl Row {
    const fn on(mut self, on: On) -> Row {
        self.on = on;
        self
    }

    const fn other(mut self) -> Row {
        self.kind = Kind::Other;
        self
    }

    /// Where it is, as a search result names it: `Sync › Sync`.
    pub fn place(&self) -> String {
        format!("{} › {}", self.page.title(), self.section)
    }
}

/// Every row, in the window's order.
pub const ROWS: &[Row] = &[
    row(Page::General, "Window", "window.restore_tabs", "Reopen the tabs of the last session", &["restore", "session"]).on(On::Mac),
    row(Page::General, "Window", "appearance.dock_badge", "Dock badge", &[]).on(On::Mac),
    row(Page::General, "Window", "appearance.hide_menu_bar", "Hide the menu bar icon", &[]).on(On::Mac),
    row(Page::General, "Window", "appearance.spotlight", "Notes in Spotlight", &[]).on(On::Mac),
    row(Page::General, "Window", "android.start_screen", "Open on", &[]).on(On::Android),
    row(Page::General, "Keyboard", "shortcuts", "Keyboard shortcuts", &["keys", "hotkeys", "cheat sheet"]).on(On::Desktop).other(),
    row(Page::General, "This device", "config", "This device's settings", &["config.toml", "settings file"]).on(On::Linux).other(),
    row(Page::General, "About and storage", "about", "About and storage", &[]).on(On::Android).other(),
    row(Page::Appearance, "Theme", "appearance.theme", "Theme", &["dark mode", "light", "colour", "color"]),
    row(Page::Appearance, "Theme", "appearance.dark_palette", "Soft dark palette", &["naz"]),
    row(
        Page::Appearance,
        "Theme",
        "appearance.light_palette",
        "Light palette",
        &["Daylight", "Albero", "Nítido", "nitido", "contrast", "sepia"],
    )
    .on(On::MacAndAndroid),
    row(Page::Appearance, "Text", "appearance.font", "Font", &["typeface"]),
    row(Page::Appearance, "Text", "appearance.code_font", "Code font", &["monospace"]),
    row(Page::Appearance, "Text", "appearance.text_size", "Text size", &["font size", "zoom"]),
    row(Page::Appearance, "Text", "appearance.text_width", "Line width", &["measure", "column"]),
    row(Page::Appearance, "Text", "appearance.block_width", "Wide block width", &["tables", "code blocks"]),
    row(Page::Appearance, "Text", "appearance.reading_line", "Reading line", &["band", "cursor"]),
    row(Page::Reading, "Notes", "appearance.fold_sections", "Notes open folded", &["fold", "collapse"]),
    row(Page::Reading, "Notes", "appearance.section_bar", "Section bar", &[]),
    row(Page::Reading, "Notes", "appearance.reading_caret", "Reading caret", &["cursor", "letter", "caret browsing"]),
    row(Page::Reading, "Notes", "appearance.link_preview", "Link preview", &["hover", "card"]),
    row(Page::Reading, "Notes", "appearance.remote_images", "Pictures from the web", &["images", "remote"]),
    row(Page::Reading, "Export as PDF", "export.contents", "Table of contents", &["pdf"]),
    row(Page::Reading, "Export as PDF", "export.landscape", "Landscape pages", &["pdf"]),
    row(Page::Editor, "Writing", "editor.live_preview", "Live preview", &["wysiwyg"]),
    row(Page::Editor, "Writing", "editor.format_bar", "Format bar", &["toolbar"]),
    row(Page::Editor, "Writing", "editor.slash_menu", "Slash bar", &["slash menu"]),
    row(Page::Editor, "Writing", "editor.properties_form", "Properties as a form", &["front matter"]).on(On::Mac),
    row(Page::Editor, "Writing", "editor.spell_check", "Check spelling", &["spelling"]).on(On::Mac),
    row(Page::Editor, "Writing", "editor.format_on_save", "Format on leaving", &["prettier", "format on save"]),
    row(Page::Editor, "Modes", "editor.typewriter", "Typewriter mode", &[]).on(On::Mac),
    row(Page::Editor, "Modes", "editor.focus", "Focus mode", &["dim"]),
    row(Page::Editor, "Neovim", "editor.vim_mode", "Edit with Neovim", &["vim"]).on(On::Desktop),
    row(Page::Editor, "Neovim", "editor.nvim", "nvim", &["vim", "path"]).on(On::Desktop),
    row(Page::Editor, "Neovim", "editor.nvim_config", "Configuration", &["vim", "init.lua"]).on(On::Desktop),
    row(Page::Editor, "Neovim", "editor.neovide", "Edit in Neovide", &["vim"]).on(On::Linux),
    row(Page::Notifications, "Meetings", "notifications.meetings", "Before a meeting", &["alert"]),
    row(Page::Notifications, "Meetings", "notifications.meeting_lead", "Minutes before", &["lead"]),
    row(Page::Notifications, "Tasks", "notifications.digest", "Morning digest", &["morning", "summary"]),
    row(Page::Notifications, "Tasks", "notifications.digest_time", "Digest at", &["morning", "time"]),
    listed(Page::Notifications, "Rules", "notifications.rules", "Notification rules"),
    row(Page::Capture, "Capture", "capture.hotkey", "Hotkey", &[]).on(On::Mac),
    row(Page::Capture, "Capture", "capture.target", "Note", &["quick capture", "target"]),
    row(Page::Capture, "Capture", "capture.heading", "Under the heading", &["quick capture"]),
    row(Page::Capture, "Scratchpad", "scratchpad.note", "Inbox note", &["inbox", "scratchpad"]),
    row(Page::Capture, "Scratchpad", "scratchpad.folder", "Scratchpad folder", &["inbox"]).on(On::Linux),
    row(Page::Terminal, "Terminal", "terminal.shell", "Shell", &["bash", "zsh"]).on(On::Desktop),
    row(Page::Terminal, "Terminal", "terminal.font_size", "Text size", &["font size"]).on(On::Desktop),
    row(Page::Privacy, "Lock", "android.lock", "App lock", &[]).on(On::Android),
    row(Page::Privacy, "WakaTime", "wakatime.enabled", "Send reading and writing time to WakaTime", &["time tracking"]).on(On::Desktop),
    row(Page::Privacy, "WakaTime", "wakatime.cli", "wakatime-cli", &["time tracking"]).on(On::Desktop),
    row(Page::Vaults, "Vaults", "vault", "Vault", &["folder", "switch"]),
    row(Page::Vaults, "Vaults", "vaults", "Other vaults", &["switch"]).on(On::Desktop),
    row(Page::Vaults, "This clone", "git.read_only", "Read-only", &["pull only"]).other(),
    row(Page::Vaults, "This clone", "git.address", "Address", &["remote", "origin", "ssh key"]).other(),
    row(Page::Vaults, "Settings from the vault", "vault_settings", "Follow the vault's settings", &["daftar.toml"]),
    row(Page::Sync, "Sync", "git.sync_interval", "Sync every", &["commit", "push", "pull", "automatic"]),
    row(Page::Sync, "Sync", "git.pull_on_launch", "Pull when Daftar starts", &["fetch"]),
    row(Page::Sync, "Author", "git.name", "Name", &["author", "commit"]),
    row(Page::Sync, "Author", "git.email", "Email", &["author", "commit"]),
    listed(Page::Tasks, "Tasks", "tasks.default_scheduled", "A new task is scheduled in"),
    listed(Page::Tasks, "Tasks", "tasks.statuses", "Task statuses"),
    row(Page::Tasks, "Today", "today.layout", "Today: Show every section", &["full today", "sections"]),
    listed(Page::Tasks, "Areas", "areas", "Areas"),
    listed(Page::Tasks, "Work", "work", "Work items"),
    listed(Page::Tasks, "Digest", "notifications.digest_filter", "Digest filter"),
    listed(Page::Tasks, "Job search", "jobs.waiting", "Stages waiting for an answer"),
    listed(Page::Tasks, "Job search", "jobs.closed", "Stages that are over"),
    listed(Page::Tasks, "Tasks", "shopping", "Shopping list"),
    row(Page::Calendar, "Days", "appearance.persian_calendar", "Persian calendar", &["jalali", "shamsi"]),
    row(Page::Calendar, "Days", "calendar.place", "Holidays", &["country", "feasts"]),
    listed(Page::Calendar, "Days", "calendar.working_day", "Working day"),
    listed(Page::Calendar, "Plan Day", "plan", "Planning the day"),
    row(Page::Files, "Files", "files.hidden", "Hidden files", &["ignore", "exclude"]),
    row(Page::Files, "Files", "files.show_hidden", "Show hidden files", &["dotfiles"]),
    listed(Page::Files, "Files", "files.attachments", "Pictures go to"),
    listed(Page::Files, "Files", "files.ignore", "Files left out"),
    listed(Page::Files, "Notes", "daily", "Daily notes"),
    listed(Page::Files, "Notes", "templates", "Templates"),
    listed(Page::Files, "Notes", "folders", "Folder rules"),
    row(Page::Files, "Search by meaning", "meaning.search", "Search by meaning", &["semantic"]).on(On::Mac),
    row(Page::Files, "Search by meaning", "meaning.refresh_minutes", "Refresh every", &["semantic"]).on(On::Mac),
    row(Page::Home, "Home page", "home.image", "Picture", &["background", "wallpaper"]),
    listed(Page::Home, "Home page", "home.greeting", "Greeting"),
    listed(Page::Home, "Home page", "home.clock", "Clock"),
    listed(Page::Home, "Home page", "home.show", "Parts shown"),
    listed(Page::Home, "Home page", "tonight", "Tonight's read"),
    listed(Page::Home, "Home page", "trackers", "Trackers"),
    listed(Page::Home, "Home page", "ahead", "Dates ahead"),
    row(Page::Home, "Tabs", "home.new_tab", "A new tab shows Home", &[]).on(On::Mac),
    row(Page::Home, "Sidebar", "sidebar.hidden", "Shown in the sidebar", &["hide", "places"]),
    row(Page::Home, "Sidebar", "sidebar.tags_folded", "Tags start folded", &["tags"]),
    row(Page::Concepts, "Concepts", "okf.actor", "You, when you verify a concept", &["okf", "verified"]),
];

/// The keys of the template that are set in the file only, each with why
/// no app has a control for it.
pub const FILE_ONLY: &[(&str, &str)] = &[
    ("export.logo", "daftar-cli export's own setting; the app reads it not"),
    ("export.footer", "daftar-cli export's own setting; the app reads it not"),
    ("git.tracked_hooks_note", "daftar-cli doctor's own setting; the app reads it not"),
    ("tasks.folders", "a rule of the vault: the folders of its task files"),
];

/// The rows [platform] shows, in order.
pub fn rows(platform: Platform) -> Vec<&'static Row> {
    ROWS.iter().filter(|r| r.on.has(platform)).collect()
}

/// The row of [key] on [platform]: its own, or the listed row of the
/// section of rules it is in (`tasks.statuses.waiting.symbol`).
pub fn row_of(key: &str, platform: Platform) -> Option<&'static Row> {
    let mine = rows(platform);
    mine.iter().find(|r| r.key == key).copied().or_else(|| {
        mine.into_iter()
            .filter(|r| r.kind == Kind::Listed && key.starts_with(r.key) && key[r.key.len()..].starts_with(['.', '_']))
            .max_by_key(|r| r.key.len())
    })
}

/// The pages of [platform], with their sections in order.
pub fn pages(platform: Platform) -> Vec<(Page, Vec<&'static str>)> {
    let mine = rows(platform);
    Page::ALL
        .into_iter()
        .filter_map(|page| {
            let mut sections: Vec<&'static str> = Vec::new();
            for row in mine.iter().filter(|r| r.page == page) {
                if !sections.contains(&row.section) {
                    sections.push(row.section);
                }
            }
            (!sections.is_empty()).then_some((page, sections))
        })
        .collect()
}

/// The keys [template] sets (commented-out tables too) that have no row on
/// [platform] and no line in [FILE_ONLY]: what a new setting forgot.
pub fn missing(template: &str, platform: Platform) -> Vec<String> {
    let mut keys: Vec<String> = ConfigFile::new(template).keys().into_iter().map(|(key, _)| key).collect();
    // A table the template shows commented out (`# [sidebar]`, `# hidden = []`).
    let setting = |line: &str| {
        line.starts_with('[') || line.split_once(" = ").is_some_and(|(key, _)| key.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
    };
    let uncommented: String =
        template.lines().map(|l| l.trim_start().strip_prefix("# ").filter(|l| setting(l)).unwrap_or(l)).collect::<Vec<_>>().join("\n");
    for (key, _) in ConfigFile::new(uncommented).keys() {
        if ["sidebar.", "today.", "areas."].iter().any(|p| key.starts_with(p)) && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys.into_iter().filter(|key| row_of(key, platform).is_none() && !FILE_ONLY.iter().any(|(k, _)| k == key)).collect()
}

/// The rows of [platform] a search for [query] finds: every word of it,
/// folded as the vault search folds, in the row's title, its section, its
/// page, its key (`.` and `_` read as spaces) or its aliases; in order.
pub fn find(query: &str, platform: Platform) -> Vec<&'static Row> {
    let fold = crate::text::slugs::search;
    let words: Vec<String> = fold(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    rows(platform)
        .into_iter()
        .filter(|r| {
            let mut hay = vec![fold(r.title), fold(r.section), fold(r.page.title()), fold(&r.key.replace(['.', '_'], " ")), fold(r.key)];
            hay.extend(r.aliases.iter().map(|a| fold(a)));
            let hay = hay.join("\n");
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// Where a row's value comes from, as its subtitle says (section 14.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    FromVault,
    KeptOnDevice,
    DeviceOnly,
}

impl Mark {
    pub fn words(self) -> &'static str {
        match self {
            Mark::FromVault => "From the vault",
            Mark::KeptOnDevice => "Kept on this device",
            Mark::DeviceOnly => "This device only",
        }
    }

    /// The mark of [key] under [settings]; `None` for a value of the
    /// device or the default that a change would send to the vault.
    pub fn of(key: &str, settings: &Settings) -> Option<Mark> {
        if Settings::is_device_only(key) {
            Some(Mark::DeviceOnly)
        } else if settings.is_from_vault(key) {
            Some(Mark::FromVault)
        } else if Settings::may_hold(key) && settings.is_kept_on_device(key) {
            Some(Mark::KeptOnDevice)
        } else {
            None
        }
    }
}

/// The This Vault header: where the vault's settings are kept.
pub fn vault_header(name: &str, read_only: bool, has_file: bool) -> String {
    if read_only {
        format!("Read from {name}/.daftar.toml; this clone does not write it.")
    } else if has_file {
        format!("Kept in {name}/.daftar.toml and shared with your other devices at the next sync.")
    } else {
        format!("{name} has no .daftar.toml yet; the first change makes it.")
    }
}

/// What a listed row shows: every `key = value` of [vault] (the text of
/// `.daftar.toml`) under the row's key, as the file writes it; empty when
/// the vault sets none.
pub fn listed_value(row: &Row, vault: &str) -> Vec<String> {
    ConfigFile::new(vault)
        .keys()
        .into_iter()
        .filter(|(key, _)| {
            *key == row.key || key.starts_with(&format!("{}.", row.key)) || (row.key == "home.show" && key.starts_with("home.show_"))
        })
        .map(|(key, value)| format!("{key} = {}", value.map_or_else(|| "…".into(), |v| v.toml())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_key_has_a_row_or_a_reason() {
        assert_eq!(missing(ConfigFile::TEMPLATE, Platform::Linux), Vec::<String>::new());
        for key in ["sidebar.hidden", "sidebar.tags_folded", "today.layout", "areas.hatchup.name", "tasks.statuses.waiting.symbol"] {
            assert!(row_of(key, Platform::Linux).is_some(), "{key}");
        }
        // A key no row has, that the template sets, is found.
        assert_eq!(missing("[editor]\nsparkle = true\n", Platform::Linux), ["editor.sparkle"]);
    }

    #[test]
    fn a_setting_is_found_by_title_section_key_or_alias() {
        let keys = |query: &str| -> Vec<&str> { find(query, Platform::Linux).into_iter().map(|r| r.key).collect() };
        let dark = keys("dark");
        assert!(dark.contains(&"appearance.theme") && dark.contains(&"appearance.dark_palette"), "{dark:?}");
        assert_eq!(keys("sync interval"), ["git.sync_interval"]);
        assert!(keys("font size").contains(&"appearance.text_size"));
        assert!(keys("inbox").contains(&"scratchpad.note"));
        assert!(keys("hide").contains(&"sidebar.hidden"));
        assert!(keys("zzz").is_empty());
        let sync = keys("Sync");
        for key in ["git.sync_interval", "git.pull_on_launch", "git.name", "git.email"] {
            assert!(sync.contains(&key), "{key}");
        }
        // In the table's order.
        let positions: Vec<usize> = sync.iter().map(|k| ROWS.iter().position(|r| r.key == *k).unwrap()).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]));
        let zoom = find("zoom", Platform::Linux);
        assert_eq!(zoom.iter().map(|r| r.key).collect::<Vec<_>>(), ["appearance.text_size"]);
        assert_eq!(zoom[0].place(), "Appearance › Text");
    }

    #[test]
    fn every_section_has_a_title() {
        assert!(ROWS.iter().all(|r| !r.section.is_empty() && !r.title.is_empty()));
    }

    #[test]
    fn the_groups_come_in_order() {
        let groups: Vec<Group> = pages(Platform::Linux).into_iter().map(|(page, _)| page.group()).collect();
        let first_vault = groups.iter().position(|g| *g == Group::Vault).unwrap();
        assert!(groups[..first_vault].iter().all(|g| *g == Group::App) && groups[first_vault..].iter().all(|g| *g == Group::Vault));
        let mut last = 0;
        for row in ROWS {
            let at = Page::ALL.iter().position(|p| *p == row.page).unwrap();
            assert!(at >= last, "{}", row.key);
            last = at;
        }
    }

    #[test]
    fn the_mark_says_where_the_value_comes_from() {
        let vault = "[appearance]\ntheme = \"dark\"\n";
        assert_eq!(Mark::of("appearance.theme", &Settings::resolved(vault, "")), Some(Mark::FromVault));
        let declined = Settings::resolved(vault, "vault_settings = [\"appearance.theme\"]\n");
        assert_eq!(Mark::of("appearance.theme", &declined), Some(Mark::KeptOnDevice));
        assert_eq!(Mark::of("terminal.shell", &Settings::resolved("", "")), Some(Mark::DeviceOnly));
        assert_eq!(Mark::of("vault", &Settings::resolved("", "")), Some(Mark::DeviceOnly));
        assert_eq!(Mark::of("okf.actor", &Settings::resolved("", "")), Some(Mark::DeviceOnly));
        assert_eq!(Mark::of("git.sync_interval", &Settings::resolved("", "")), None);
    }

    #[test]
    fn the_vault_header_says_where_it_is_kept() {
        assert_eq!(vault_header("org", false, true), "Kept in org/.daftar.toml and shared with your other devices at the next sync.");
        assert_eq!(vault_header("org", true, true), "Read from org/.daftar.toml; this clone does not write it.");
        assert_eq!(vault_header("org", false, false), "org has no .daftar.toml yet; the first change makes it.");
    }

    #[test]
    fn a_listed_row_shows_what_the_file_writes() {
        let areas = row_of("areas", Platform::Linux).unwrap();
        assert_eq!(listed_value(areas, "[areas.x]\ntasks = [\"a.md\"]\n[other]\nk = 1\n"), ["areas.x.tasks = [\"a.md\"]"]);
    }
}
