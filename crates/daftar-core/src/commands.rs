//! The command table: every command of the three apps, with its title, its
//! keys on each desktop and where the phone has it, read from
//! `docs/specs/commands.json` (`docs/specs/redesign.md`, section 8). The
//! menus, the palette, the shortcuts sheet and the tooltips take their words
//! and keys from it, and its checks keep the keys of each platform apart.
//! Linux reads the file where the spec keeps it; macOS and Android keep a
//! copy of it.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde_json::Value;

use crate::periodic_notes::Period;
use crate::settings::Platform;

/// The table as the spec holds it, built into the binary.
const SHIPPED: &str = include_str!("../../../docs/specs/commands.json");

static TABLE: LazyLock<CommandTable> = LazyLock::new(|| CommandTable::parse(SHIPPED).expect("docs/specs/commands.json is a command table"));

/// The words a title may start with, outside the Format group, which names a
/// style (`Bold`, `Heading 2`) as Format menus do.
const VERBS: &[&str] = &[
    "Review",
    "Go",
    "Clear",
    "Show",
    "Open",
    "New",
    "Capture",
    "Reopen",
    "Close",
    "Clip",
    "Save",
    "Forget",
    "Sync",
    "Pull",
    "Resolve",
    "Edit",
    "Bookmark",
    "Rename",
    "Move",
    "Extract",
    "Set",
    "Copy",
    "Export",
    "Share",
    "Mark",
    "Add",
    "Pin",
    "Find",
    "Search",
    "Replace",
    "Select",
    "Paste",
    "Format",
    "Fix",
    "Translate",
    "Read",
    "Ask",
    "Sort",
    "Split",
    "Focus",
    "Use",
    "Check",
    "Zoom",
    "Merge",
    "About",
    "Quit",
    "Plan",
];

/// The commands whose keys are the places' numbers, from 1 to 9.
pub const PLACE_KEYS: [&str; 9] =
    ["go.inbox", "go.today", "go.upcoming", "go.tasks", "go.job-search", "go.review", "go.waiting", "go.board", "go.epics"];

/// A platform's name in the table: `mac`, `linux` or `android`.
pub fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Macos => "mac",
        Platform::Linux => "linux",
        Platform::Android => "android",
    }
}

fn platform_named(name: &str) -> Option<Platform> {
    Platform::ALL.into_iter().find(|p| platform_name(*p) == name)
}

/// A key no command may take, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reserved {
    pub key: String,
    pub why: String,
}

/// One row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// `<group in lower case>.<name>`; it never changes.
    pub id: String,
    pub title: String,
    /// A platform's own title, where it names its own app (`Show in Finder`).
    pub titles: Vec<(Platform, String)>,
    /// `go.periodic-note`'s title for a vault whose period is not a day.
    pub titles_by_period: Vec<(String, String)>,
    /// It turns something on and off: a check mark in a menu, "On" or "Off" in the palette.
    pub toggle: bool,
    pub group: String,
    /// The macOS keys as its menus write them; `None` where macOS has no such command.
    pub mac: Option<Vec<String>>,
    /// The Linux keys as GTK accelerators; `None` where Linux has no such command.
    pub linux: Option<Vec<String>>,
    /// Where the phone has it; `None` where it does not.
    pub android: Option<Vec<String>>,
    /// The platforms that will have it but do not yet.
    pub later: Vec<Platform>,
    /// The platforms where the system or a widget gives it.
    pub builtin: Vec<Platform>,
    /// Words the palette matches too.
    pub aliases: Vec<String>,
}

impl Command {
    /// The platform's field: its keys on a desktop, its places on Android;
    /// `None` when the platform does not have the command.
    pub fn field(&self, platform: Platform) -> Option<&[String]> {
        match platform {
            Platform::Macos => self.mac.as_deref(),
            Platform::Linux => self.linux.as_deref(),
            Platform::Android => self.android.as_deref(),
        }
    }

    /// The desktop keys of [platform], the first one shown; none on Android.
    pub fn keys(&self, platform: Platform) -> &[String] {
        match platform {
            Platform::Android => &[],
            _ => self.field(platform).unwrap_or(&[]),
        }
    }

    /// Whether [platform] has the command, now or later.
    pub fn is_on(&self, platform: Platform) -> bool {
        self.field(platform).is_some()
    }

    pub fn is_later(&self, platform: Platform) -> bool {
        self.later.contains(&platform)
    }

    pub fn is_builtin(&self, platform: Platform) -> bool {
        self.builtin.contains(&platform)
    }

    /// Whether the app of [platform] maps the command to an action of its
    /// own: it has it, it is not for later, and no widget gives it.
    pub fn is_wired(&self, platform: Platform) -> bool {
        self.is_on(platform) && !self.is_later(platform) && !self.is_builtin(platform)
    }

    /// The title [platform] shows.
    pub fn title_on(&self, platform: Platform) -> &str {
        self.titles.iter().find(|(p, _)| *p == platform).map_or(&self.title, |(_, title)| title)
    }

    /// The title in a vault whose periodic notes are by [period]
    /// (`Open This Week's Note`); the title for any other command.
    pub fn title_for(&self, period: Period) -> &str {
        let name = match period {
            Period::Day => return &self.title,
            Period::Week => "week",
            Period::Month => "month",
            Period::Quarter => "quarter",
            Period::Year => "year",
        };
        self.titles_by_period.iter().find(|(p, _)| p == name).map_or(&self.title, |(_, title)| title)
    }
}

/// The table: its groups in order, the phone's places, the reserved keys
/// and the commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandTable {
    pub version: u64,
    pub groups: Vec<String>,
    pub android_places: Vec<String>,
    pub reserved: Vec<(Platform, Reserved)>,
    pub commands: Vec<Command>,
}

impl CommandTable {
    /// The table this build carries, `docs/specs/commands.json`.
    pub fn shipped() -> &'static CommandTable {
        &TABLE
    }

    /// The table written in [text]; a field of the wrong type is an error
    /// that names the command.
    pub fn parse(text: &str) -> Result<CommandTable, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| format!("commands.json: {e}"))?;
        let version = root.get("version").and_then(Value::as_u64).ok_or("commands.json: no version")?;
        let groups = strings(root.get("groups")).ok_or("commands.json: no groups")?;
        let android_places = strings(root.get("android_places")).ok_or("commands.json: no android_places")?;
        let mut reserved = Vec::new();
        if let Some(Value::Object(by_platform)) = root.get("reserved") {
            for (name, keys) in by_platform {
                let platform = platform_named(name).ok_or_else(|| format!("commands.json: reserved for no platform “{name}”"))?;
                for entry in keys.as_array().ok_or("commands.json: reserved keys are a list")? {
                    let text = |field: &str| entry.get(field).and_then(Value::as_str).map(str::to_string);
                    let (Some(key), Some(why)) = (text("key"), text("why")) else {
                        return Err(format!("commands.json: a reserved key of {name} lacks its key or why"));
                    };
                    reserved.push((platform, Reserved { key, why }));
                }
            }
        }
        let rows = root.get("commands").and_then(Value::as_array).ok_or("commands.json: no commands")?;
        let commands = rows.iter().map(command).collect::<Result<Vec<_>, _>>()?;
        Ok(CommandTable { version, groups, android_places, reserved, commands })
    }

    pub fn get(&self, id: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.id == id)
    }

    /// The ids the app of [platform] maps to an action, in the table's order.
    pub fn wired(&self, platform: Platform) -> Vec<&str> {
        self.commands.iter().filter(|c| c.is_wired(platform)).map(|c| c.id.as_str()).collect()
    }

    /// The rows of the shortcuts sheet of [platform]: each group in the
    /// table's order, with its commands that have a key there and are not
    /// for later, in the table's order. A group with none is left out.
    pub fn sheet(&self, platform: Platform) -> Vec<(&str, Vec<&Command>)> {
        self.groups
            .iter()
            .map(|group| {
                let rows = self
                    .commands
                    .iter()
                    .filter(|c| &c.group == group && !c.keys(platform).is_empty() && !c.is_later(platform))
                    .collect::<Vec<_>>();
                (group.as_str(), rows)
            })
            .filter(|(_, rows)| !rows.is_empty())
            .collect()
    }

    /// The reserved keys of [platform].
    pub fn reserved_on(&self, platform: Platform) -> impl Iterator<Item = &Reserved> {
        self.reserved.iter().filter(move |(p, _)| *p == platform).map(|(_, r)| r)
    }

    /// What breaks the table's own rules: ids, titles, groups, the phone's
    /// places, `later` and the first word of a title. Empty when none.
    pub fn malformed(&self) -> Vec<String> {
        let mut found = Vec::new();
        let (mut ids, mut titles) = (HashSet::new(), HashSet::new());
        for c in &self.commands {
            let (group, name) = c.id.split_once('.').unwrap_or(("", ""));
            let well_named = !group.is_empty()
                && group.bytes().all(|b| b.is_ascii_lowercase())
                && !name.is_empty()
                && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !well_named {
                found.push(format!("{} is not written <group>.<name>", c.id));
            }
            if group != c.group.to_lowercase() {
                found.push(format!("{} does not start with its group, {}", c.id, c.group));
            }
            if !ids.insert(c.id.as_str()) {
                found.push(format!("{} is in the table twice", c.id));
            }
            if !titles.insert(c.title.as_str()) {
                found.push(format!("{} has the title of another command, “{}”", c.id, c.title));
            }
            if !self.groups.contains(&c.group) {
                found.push(format!("{} is in no group of the table: {}", c.id, c.group));
            }
            for place in c.android.iter().flatten() {
                if !self.android_places.contains(place) {
                    found.push(format!("{} is in no place of the phone: {place}", c.id));
                }
            }
            for platform in &c.later {
                if !c.is_on(*platform) {
                    found.push(format!("{} is for {} later but has no field for it", c.id, platform_name(*platform)));
                }
            }
            let first = c.title.split(' ').next().unwrap_or("").trim_end_matches('…');
            if c.group != "Format" && !VERBS.contains(&first) {
                found.push(format!("{} starts its title with “{first}”, which is no verb of the table", c.id));
            }
        }
        found
    }

    /// The keys of [platform] that two commands take, each said as
    /// `<Ctrl><Shift>h is format.highlight and edit.replace-vault`: the key as
    /// the later row writes it, that row, and the row that took it first.
    /// The rows for later and the built-in ones count too.
    pub fn shared_keys(&self, platform: Platform) -> Vec<String> {
        let mut taken: HashMap<Combo, &str> = HashMap::new();
        let mut found = Vec::new();
        for c in &self.commands {
            for key in c.keys(platform) {
                let Some(combo) = Combo::parse(platform, key) else {
                    found.push(format!("{key} of {} is no key", c.id));
                    continue;
                };
                match taken.get(&combo) {
                    Some(other) if *other != c.id => found.push(format!("{key} is {} and {other}", c.id)),
                    Some(_) => {}
                    None => {
                        taken.insert(combo, &c.id);
                    }
                }
            }
        }
        found
    }

    /// The commands that take a reserved key of [platform], each said as
    /// `⌘L is reserved (why) and go.periodic-note`.
    pub fn reserved_taken(&self, platform: Platform) -> Vec<String> {
        let reserved: Vec<(Combo, &Reserved)> =
            self.reserved_on(platform).filter_map(|r| Some((Combo::parse(platform, &r.key)?, r))).collect();
        let mut found = Vec::new();
        for c in &self.commands {
            for key in c.keys(platform) {
                let Some(combo) = Combo::parse(platform, key) else { continue };
                if let Some((_, r)) = reserved.iter().find(|(taken, _)| *taken == combo) {
                    found.push(format!("{key} is reserved ({}) and {}", r.why, c.id));
                }
            }
        }
        found
    }

    /// The keys of [platform] not written as its menus write them: macOS
    /// with its modifiers in the order ⌃⌥⇧⌘ and a letter in capitals; Linux
    /// as `<Ctrl><Alt><Shift><Super>` and the key's name, a letter in either
    /// case.
    pub fn miswritten(&self, platform: Platform) -> Vec<String> {
        let mut found = Vec::new();
        for c in &self.commands {
            for key in c.keys(platform) {
                let written = Combo::parse(platform, key).map(|combo| combo.text(platform));
                // GTK reads a letter in either case as the same key.
                let name = key.rsplit('>').next().unwrap_or(key);
                let key_as_read = match platform {
                    Platform::Linux => format!("{}{}", &key[..key.len() - name.len()], letter_case(name, false)),
                    _ => key.clone(),
                };
                if written.as_deref() != Some(key_as_read.as_str()) {
                    found.push(format!("{key} of {} is written {}", c.id, written.as_deref().unwrap_or("as no key")));
                }
            }
        }
        found
    }

    /// Where the place keys break their rule: `PLACE_KEYS` have ⌘1 to ⌘9 and
    /// Ctrl+1 to Ctrl+9 in that order, and no other command has a bare ⌘ or
    /// Ctrl with a digit from 1 to 9.
    pub fn place_keys(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (n, id) in PLACE_KEYS.iter().enumerate() {
            let Some(c) = self.get(id) else {
                found.push(format!("{id} is not in the table"));
                continue;
            };
            let (mac, linux) = (format!("⌘{}", n + 1), format!("<Ctrl>{}", n + 1));
            if c.keys(Platform::Macos) != [mac.clone()] {
                found.push(format!("{id} is not {mac} on macOS"));
            }
            if c.keys(Platform::Linux) != [linux.clone()] {
                found.push(format!("{id} is not {linux} on Linux"));
            }
        }
        for c in self.commands.iter().filter(|c| !PLACE_KEYS.contains(&c.id.as_str())) {
            for platform in [Platform::Macos, Platform::Linux] {
                for key in c.keys(platform) {
                    if Combo::parse(platform, key).is_some_and(|combo| combo.is_place_digit()) {
                        found.push(format!("{key} of {} is a place's number", c.id));
                    }
                }
            }
        }
        found
    }
}

fn strings(value: Option<&Value>) -> Option<Vec<String>> {
    value?.as_array()?.iter().map(|v| v.as_str().map(str::to_string)).collect()
}

fn platforms(value: Option<&Value>, id: &str, field: &str) -> Result<Vec<Platform>, String> {
    let Some(value) = value else { return Ok(Vec::new()) };
    let names = strings(Some(value)).ok_or_else(|| format!("{id}: {field} is a list of platforms"))?;
    names.iter().map(|name| platform_named(name).ok_or_else(|| format!("{id}: {field} names no platform “{name}”"))).collect()
}

fn command(row: &Value) -> Result<Command, String> {
    let text = |field: &str| row.get(field).and_then(Value::as_str).map(str::to_string);
    let id = text("id").ok_or("commands.json: a command with no id")?;
    let title = text("title").ok_or_else(|| format!("{id}: no title"))?;
    let group = text("group").ok_or_else(|| format!("{id}: no group"))?;
    // `null` (or no field) is a platform without the command; a list its keys or places.
    let field = |name: &str| -> Result<Option<Vec<String>>, String> {
        match row.get(name) {
            None | Some(Value::Null) => Ok(None),
            value => strings(value).map(Some).ok_or_else(|| format!("{id}: {name} is a list of strings or null")),
        }
    };
    let pairs = |name: &str| -> Result<Vec<(String, String)>, String> {
        match row.get(name) {
            None => Ok(Vec::new()),
            Some(Value::Object(map)) => map
                .iter()
                .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())).ok_or_else(|| format!("{id}: {name}.{k} is no text")))
                .collect(),
            Some(_) => Err(format!("{id}: {name} is an object")),
        }
    };
    let titles = pairs("titles")?
        .into_iter()
        .map(|(platform, title)| {
            platform_named(&platform).map(|p| (p, title)).ok_or_else(|| format!("{id}: titles for no platform “{platform}”"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Command {
        titles,
        titles_by_period: pairs("titles_by_period")?,
        toggle: row.get("toggle").and_then(Value::as_bool).unwrap_or(false),
        mac: field("mac")?,
        linux: field("linux")?,
        android: field("android")?,
        later: platforms(row.get("later"), &id, "later")?,
        builtin: platforms(row.get("builtin"), &id, "builtin")?,
        aliases: strings(row.get("aliases")).unwrap_or_default(),
        id,
        title,
        group,
    })
}

const CTRL: u8 = 1;
const ALT: u8 = 2;
const SHIFT: u8 = 4;
const SUPER: u8 = 8;
const META: u8 = 16;
const HYPER: u8 = 32;

/// A key and its modifiers, compared as a combination whatever the order
/// they are written in, and a letter whatever its case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Combo {
    modifiers: u8,
    key: String,
}

impl Combo {
    /// A key of [platform] as the table writes it: `⌥⇧⌘N` on macOS,
    /// `<Ctrl><Alt><Shift>n` on Linux. `None` when it is no key.
    pub fn parse(platform: Platform, text: &str) -> Option<Combo> {
        match platform {
            Platform::Macos => Self::parse_mac(text),
            Platform::Linux => Self::parse_linux(text),
            Platform::Android => None,
        }
    }

    fn parse_mac(text: &str) -> Option<Combo> {
        let mut modifiers = 0;
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let bit = match c {
                '⌃' => CTRL,
                '⌥' => ALT,
                '⇧' => SHIFT,
                '⌘' => SUPER,
                _ => break,
            };
            modifiers |= bit;
            rest = &rest[c.len_utf8()..];
        }
        if rest.is_empty() {
            return None;
        }
        Some(Combo { modifiers, key: letter_case(rest, true) })
    }

    fn parse_linux(text: &str) -> Option<Combo> {
        let mut modifiers = 0;
        let mut rest = text;
        while let Some(inner) = rest.strip_prefix('<') {
            let (name, after) = inner.split_once('>')?;
            modifiers |= match name.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "primary" | "ctl" => CTRL,
                "alt" | "mod1" => ALT,
                "shift" | "shft" => SHIFT,
                "super" => SUPER,
                "meta" => META,
                "hyper" => HYPER,
                _ => return None,
            };
            rest = after;
        }
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        Some(Combo { modifiers, key: letter_case(rest, false) })
    }

    /// The combination as [platform]'s menus write it.
    pub fn text(&self, platform: Platform) -> String {
        let has = |bit: u8| self.modifiers & bit != 0;
        let mut text = String::new();
        if platform == Platform::Macos {
            for (bit, mark) in [(CTRL, '⌃'), (ALT, '⌥'), (SHIFT, '⇧'), (SUPER, '⌘')] {
                if has(bit) {
                    text.push(mark);
                }
            }
        } else {
            for (bit, name) in
                [(CTRL, "<Ctrl>"), (ALT, "<Alt>"), (SHIFT, "<Shift>"), (SUPER, "<Super>"), (META, "<Meta>"), (HYPER, "<Hyper>")]
            {
                if has(bit) {
                    text.push_str(name);
                }
            }
        }
        text.push_str(&self.key);
        text
    }

    /// ⌘ or Ctrl alone with a digit from 1 to 9: a place's key.
    fn is_place_digit(&self) -> bool {
        let digit = self.key.len() == 1 && self.key.as_bytes()[0].is_ascii_digit() && self.key != "0";
        digit && (self.modifiers == CTRL || self.modifiers == SUPER)
    }
}

/// A key that is one letter, in capitals on macOS and small letters on
/// Linux, so `<Ctrl>N` and `<Ctrl>n` are one key; any other name as it is.
fn letter_case(key: &str, capital: bool) -> String {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => if capital { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() }.to_string(),
        _ => key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> &'static CommandTable {
        CommandTable::shipped()
    }

    #[test]
    fn the_table_is_well_formed() {
        assert_eq!(table().malformed(), Vec::<String>::new());
        assert_eq!(table().groups.first().map(String::as_str), Some("Go"));
        let broken = SHIPPED.replacen("\"id\": \"go.back\"", "\"id\": \"Go.Back\"", 1);
        let broken = CommandTable::parse(&broken).unwrap();
        assert!(broken.malformed().iter().any(|p| p.starts_with("Go.Back is not written")), "{:?}", broken.malformed());
        let twice = SHIPPED.replacen("\"title\": \"Go Forward\"", "\"title\": \"Go Back\"", 1);
        assert!(CommandTable::parse(&twice).unwrap().malformed().iter().any(|p| p.contains("the title of another command")));
        let unverbed = SHIPPED.replacen("\"title\": \"Go Forward\"", "\"title\": \"Forward\"", 1);
        assert!(CommandTable::parse(&unverbed).unwrap().malformed().iter().any(|p| p.contains("“Forward”")));
    }

    #[test]
    fn no_two_commands_share_a_key_on_a_platform() {
        assert_eq!(table().shared_keys(Platform::Macos), Vec::<String>::new());
        assert_eq!(table().shared_keys(Platform::Linux), Vec::<String>::new());
        let keys = |platform| table().commands.iter().map(|c| c.keys(platform).len()).sum::<usize>();
        assert_eq!((keys(Platform::Macos), keys(Platform::Linux)), (88, 103));
        let clash = SHIPPED.replacen("\"linux\": [\"<Ctrl><Alt>f\"]", "\"linux\": [\"<Ctrl><Shift>H\"]", 1);
        assert_eq!(
            CommandTable::parse(&clash).unwrap().shared_keys(Platform::Linux),
            ["<Ctrl><Shift>h is format.highlight and edit.replace-vault"]
        );
    }

    #[test]
    fn no_command_takes_a_reserved_key() {
        assert_eq!(table().reserved_taken(Platform::Macos), Vec::<String>::new());
        assert_eq!(table().reserved_taken(Platform::Linux), Vec::<String>::new());
        for gnome in ["<Ctrl><Alt>t", "<Ctrl><Alt>Left", "<Ctrl><Alt>Right", "<Ctrl><Alt>Up", "<Ctrl><Alt>Down"] {
            let combo = Combo::parse(Platform::Linux, gnome).unwrap();
            assert!(table().reserved_on(Platform::Linux).any(|r| Combo::parse(Platform::Linux, &r.key) == Some(combo.clone())));
            assert!(
                !table()
                    .commands
                    .iter()
                    .any(|c| c.keys(Platform::Linux).iter().any(|k| Combo::parse(Platform::Linux, k) == Some(combo.clone())))
            );
        }
        assert!(!table().commands.iter().any(|c| c.keys(Platform::Macos).iter().any(|k| k == "⌥⌘T")));
        let test = SHIPPED.replacen("\"mac\": [", "\"mac\": [{\"key\": \"⌘L\", \"why\": \"test\"}, ", 1);
        assert_eq!(CommandTable::parse(&test).unwrap().reserved_taken(Platform::Macos), ["⌘L is reserved (test) and go.periodic-note"]);
    }

    #[test]
    fn every_key_is_written_as_its_menu_writes_it() {
        assert_eq!(table().miswritten(Platform::Macos), Vec::<String>::new());
        assert_eq!(table().miswritten(Platform::Linux), Vec::<String>::new());
        assert_eq!(Combo::parse(Platform::Macos, "⌘⇧N").unwrap().text(Platform::Macos), "⇧⌘N");
        assert_eq!(Combo::parse(Platform::Linux, "<Shift><Control>N").unwrap().text(Platform::Linux), "<Ctrl><Shift>n");
        let shifted = SHIPPED.replacen("\"mac\": [\"⇧⌘N\"]", "\"mac\": [\"⌘⇧N\"]", 1);
        assert_eq!(CommandTable::parse(&shifted).unwrap().miswritten(Platform::Macos), ["⌘⇧N of file.new-task is written ⇧⌘N"]);
        // A letter in either case is the same key, and the same writing.
        assert_eq!(Combo::parse(Platform::Linux, "<Ctrl>N"), Combo::parse(Platform::Linux, "<Ctrl>n"));
        let capital = SHIPPED.replacen("\"linux\": [\"<Ctrl>n\"]", "\"linux\": [\"<Ctrl>N\"]", 1);
        assert_eq!(CommandTable::parse(&capital).unwrap().miswritten(Platform::Linux), Vec::<String>::new());
    }

    #[test]
    fn the_place_keys_are_their_numbers() {
        assert_eq!(table().place_keys(), Vec::<String>::new());
        assert_eq!(table().get("view.actual-size").unwrap().keys(Platform::Macos), ["⌘0"]);
        assert_eq!(table().get("view.actual-size").unwrap().keys(Platform::Linux), ["<Ctrl>0"]);
        let moved = SHIPPED.replacen("\"linux\": [\"<Ctrl>l\"]", "\"linux\": [\"<Ctrl>3\"]", 1);
        let found = CommandTable::parse(&moved).unwrap().place_keys();
        assert!(found.contains(&"<Ctrl>3 of go.periodic-note is a place's number".to_string()), "{found:?}");
    }

    #[test]
    fn the_app_wires_every_command_it_has() {
        let linux = table().wired(Platform::Linux);
        // Wave 2: the focus, Updates and the sidebar's F9 are built; the pages of wave 3 are not.
        assert!(linux.contains(&"go.upcoming") && linux.contains(&"go.inbox") && linux.contains(&"file.new-task"));
        for built in ["go.focus", "go.clear-focus", "go.updates", "view.sidebar"] {
            assert!(linux.contains(&built), "{built}");
        }
        for later in ["go.job-search", "go.review", "go.weekly-review", "go.review-cards"] {
            assert!(!linux.contains(&later), "{later}");
        }
        // Linux has no such command, or a widget gives it.
        assert!(!linux.contains(&"note.open-obsidian") && !linux.contains(&"window.next-tab") && !linux.contains(&"app.main-menu"));
        assert!(table().wired(Platform::Android).contains(&"go.inbox"));
        assert!(table().wired(Platform::Macos).contains(&"go.inbox"));
        for c in &table().commands {
            assert_eq!(linux.contains(&c.id.as_str()), c.linux.is_some() && !c.is_later(Platform::Linux) && !c.is_builtin(Platform::Linux));
        }
    }

    #[test]
    fn the_shortcuts_sheet_lists_every_keyed_command() {
        let sheet = table().sheet(Platform::Linux);
        let groups: Vec<&str> = sheet.iter().map(|(group, _)| *group).collect();
        let order: Vec<&str> = table().groups.iter().map(String::as_str).filter(|g| groups.contains(g)).collect();
        assert_eq!(groups, order);
        let rows: Vec<&str> = sheet.iter().flat_map(|(_, rows)| rows.iter().map(|c| c.id.as_str())).collect();
        let keyed = table().commands.iter().filter(|c| !c.keys(Platform::Linux).is_empty() && !c.is_later(Platform::Linux)).count();
        assert_eq!(rows.len(), keyed);
        assert_eq!(rows.first(), Some(&"go.back"));
        // The built-in keys are shown; the ones for later and the commands with no key are not.
        assert!(rows.contains(&"window.next-tab") && rows.contains(&"go.upcoming"));
        assert!(!rows.contains(&"go.job-search") && !rows.contains(&"file.reopen-tab") && !rows.contains(&"go.ready"));
        let mac = table().sheet(Platform::Macos);
        let reveal = mac.iter().flat_map(|(_, rows)| rows.iter()).find(|c| c.id == "go.inbox").unwrap();
        assert_eq!(reveal.title_on(Platform::Macos), "Go to Inbox");
    }

    #[test]
    fn a_platform_and_a_period_name_their_own_title() {
        let reveal = table().get("note.reveal").unwrap();
        assert_eq!((reveal.title_on(Platform::Macos), reveal.title_on(Platform::Linux)), ("Show in Finder", "Show in Files"));
        let periodic = table().get("go.periodic-note").unwrap();
        assert_eq!(periodic.title_for(Period::Day), "Open Today's Note");
        assert_eq!(periodic.title_for(Period::Week), "Open This Week's Note");
        assert!(table().get("view.inspector").unwrap().toggle);
        assert_eq!(table().get("file.sync").unwrap().aliases, ["git", "push", "commit", "pull"]);
    }

    #[test]
    fn a_broken_table_says_where() {
        assert!(CommandTable::parse("{").unwrap_err().starts_with("commands.json:"));
        let row = SHIPPED.replacen("\"mac\": [\"⌘[\"]", "\"mac\": \"⌘[\"", 1);
        assert_eq!(CommandTable::parse(&row).unwrap_err(), "go.back: mac is a list of strings or null");
        let later = SHIPPED.replacen("\"later\": [\"linux\"]", "\"later\": [\"windows\"]", 1);
        assert!(CommandTable::parse(&later).unwrap_err().contains("names no platform “windows”"));
    }
}
