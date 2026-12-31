//! A text shared from another app as items to buy, one a line: a list
//! written to oneself in a chat, or copied from a note
//! (`docs/specs/shopping-list.md`, section 2.1). What is not certain is kept.

use std::sync::LazyLock;

use regex::Regex;

use crate::TaskMetadata;

const EDITED: &str = "<This message was edited>";
const NO_MEDIA: &str = "<Media omitted>";

const D: &str = "[0-9۰-۹٠-٩]";

fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap()
}

/// How a chat writes the time of a message.
struct Stamp {
    /// A date and a time, in either order.
    full: String,
    /// In square brackets, where the date may have no year: `30/12` alone
    /// is as well a share.
    bracketed: String,
}

static STAMP: LazyLock<Stamp> = LazyLock::new(|| {
    let date = format!(
        r"(?:{D}{{4}}(?:/{D}{{1,2}}/|\.{D}{{1,2}}\.|-{D}{{1,2}}-){D}{{1,2}}|{D}{{1,2}}(?:/{D}{{1,2}}/|\.{D}{{1,2}}\.|-{D}{{1,2}}-)(?:{D}{{4}}|{D}{{2}}))"
    );
    let time = format!(r"{D}{{1,2}}:{D}{{2}}(?::{D}{{2}})?(?: ?(?:[AaPp]\.? ?[Mm]\.?|[قب]\.ظ\.?))?");
    let between = "(?: *[,،] *| +)";
    let short = format!("{D}{{1,2}}[/.-]{D}{{1,2}}");
    let full = format!("(?:{date}{between}{time}|{time}{between}{date})");
    let bracketed = format!(r"\[ *(?:{full}|{short}{between}{time}|{time}{between}{short}) *\]");
    Stamp { full, bracketed }
});

/// What is taken off the start of a line: a quote's marks, a chat's stamp
/// and sender, a list's mark, an empty box.
static STARTS: LazyLock<[Regex; 5]> = LazyLock::new(|| {
    // The sender, up to the first colon, which ends the line or has a space after it.
    let sender = r"(?:[^:\s][^:]{0,59}:(?:\s+|$))?";
    let Stamp { full, bracketed } = &*STAMP;
    [
        pattern("^>+"),
        pattern(&format!(r"^{bracketed}\s*{sender}")),
        pattern(&format!(r"^{full} +[-–](?:\s+|$){sender}")),
        pattern(&format!(r"^(?:[-*+•‣◦·–—]|{D}{{1,3}}[.)])\s+")),
        pattern("^(?:\\[ \\]|[☐▢]\u{fe0f}?)"),
    ]
});

/// A box that is ticked: bought already.
static TICKED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:\[[xX]\](?:\s|$)|[☑✅✔])"));
/// `Sara, [30/12/2026 11:58]`, which some chats write over a message.
static SENDER_ABOVE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^[^:\[\]]{{1,60}}[,،] *{}$", STAMP.bracketed)));
static HEADING: LazyLock<Regex> = LazyLock::new(|| pattern(r"^#{1,6}(?:\s|$)"));
static LETTER_OR_DIGIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"[\p{L}\p{Nd}]"));

pub struct SharedItems;

impl SharedItems {
    /// The items of [text], in its order. Read again, they are the same items.
    pub fn of(text: &str) -> Vec<String> {
        text.split(['\n', '\r', '\u{2028}', '\u{2029}']).filter_map(item).collect()
    }
}

/// What [line] asks to buy, or none when it is no item.
fn item(line: &str) -> Option<String> {
    // The marks that only set a direction, and the byte order mark, go.
    let direction = |c: &char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    let line: String = line.chars().filter(|c| !direction(c)).map(|c| if matches!(c, '\u{a0}' | '\u{202f}') { ' ' } else { c }).collect();
    let mut rest = line.trim().to_string();
    loop {
        if SENDER_ABOVE.is_match(&rest) || TICKED.is_match(&rest) {
            return None;
        }
        let next = without_end(without_start(&rest));
        if next == rest {
            break;
        }
        rest = next;
    }
    (!is_left_out(&rest)).then_some(rest)
}

/// [line] without the first quote mark, chat's prefix, list mark or empty
/// box it starts with.
fn without_start(line: &str) -> &str {
    STARTS.iter().find_map(|start| start.find(line)).map_or(line, |found| line[found.end()..].trim())
}

/// [line] without a chat's note that it was edited, and without a task's
/// own marks.
fn without_end(line: &str) -> String {
    let said = line.strip_suffix(EDITED).unwrap_or(line).trim_end();
    let (text, _) = TaskMetadata::split(said);
    // A mark with nothing in front of it is all the line says.
    if text.is_empty() { said.to_string() } else { text }
}

fn is_left_out(line: &str) -> bool {
    line == NO_MEDIA || (line.starts_with("On ") && line.ends_with("wrote:")) || HEADING.is_match(line) || !LETTER_OR_DIGIT.is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = "[11:58, 30/12/2026] Sara Example: Eggs\nSoap (jabón)\n[11:59, 30/12/2026] Sara Example: Milk: 2 bottles";
    /// One message of one item, as the chats write them.
    const MESSAGES: [&str; 8] = [
        "[30/12/2026, 11:58:03] Sara: Eggs",
        "30/12/2026, 11:58 - Sara: Eggs",
        "12/30/26, 11:58\u{202f}PM - Sara: Eggs",
        "[۱۱:۵۸، ۱۴۰۵/۱۰/۰۹] سارا: Eggs",
        "[30/12, 11:58] Sara: Eggs",
        "[12/30, 11:58 AM] Sara: Eggs",
        "[۱۱:۵۸، ۱۰/۰۹] سارا: Eggs",
        "Sara, [30/12/2026 11:58]\nEggs",
    ];
    const MARKED: &str = "- Eggs\n* Milk\n• Rice\n1. Bread\n2) Soap\n- [ ] Lamp ➕ 2026-12-20 ⏳ 2026-12-30\n- [x] Tea ✅ 2026-12-01\n☐ Rope\n☑ Paint\n## Food\n---\n> Tape";
    const AS_THEY_ARE: [&str; 14] = [
        "[big] onions: 2",
        "[2 kg] rice",
        "Milk: 2 bottles",
        "11:58 train ticket",
        "30/12 party cups",
        "12:30 - 2 lemons",
        "1.5 L juice",
        "2 kg rice",
        "7up",
        "3 eggs",
        "-5 bags",
        "salt, pepper",
        "half-fat milk",
        "Soap (jabón)",
    ];

    #[test]
    fn a_chat_is_its_items() {
        assert_eq!(SharedItems::of(CHAT), ["Eggs", "Soap (jabón)", "Milk: 2 bottles"]);
        for message in MESSAGES {
            assert_eq!(SharedItems::of(message), ["Eggs"], "{message}");
        }
    }

    #[test]
    fn the_other_shapes_of_a_stamp() {
        for message in [
            "[2026-12-30, 9:05 a.m.] Sara: Eggs",
            "30.12.26 9:05 p. m. – Sara: Eggs",
            "[۱۴۰۵/۱۰/۰۹، ۱۱:۵۸ ق.ظ] سارا: Eggs",
            "\u{200e}[30/12/2026, 11:58] ~\u{a0}Sara:\u{200e} Eggs <This message was edited>",
            "> [30/12/2026, 11:58] Sara: - [ ] Eggs",
            "[30/12/2026, 11:58] Eggs",
            "[30/12/2026, 11:58] Sara:\nEggs",
        ] {
            assert_eq!(SharedItems::of(message), ["Eggs"], "{message}");
        }
        // The name ends at a colon with a space after it, and is no longer than a name.
        assert_eq!(SharedItems::of("[30/12/2026, 11:58] ratio 1:2 glue"), ["ratio 1:2 glue"]);
        let long = "a".repeat(61) + ": b";
        assert_eq!(SharedItems::of(&format!("[30/12/2026, 11:58] {long}")), [long]);
    }

    #[test]
    fn list_marks_are_taken_off() {
        assert_eq!(SharedItems::of(MARKED), ["Eggs", "Milk", "Rice", "Bread", "Soap", "Lamp", "Rope", "Tape"]);
        assert!(SharedItems::of("☑\u{fe0f} Tea\n✅ Rice\n✔ Milk\n[X] Lamp\n- [ ]\n-").is_empty());
    }

    #[test]
    fn what_only_looks_like_a_prefix_stays() {
        assert_eq!(SharedItems::of(&AS_THEY_ARE.join("\n")), AS_THEY_ARE);
        // A date with no year is a stamp only in square brackets and with a time.
        let short = ["30/12, 11:58 - Sara: Eggs", "[30/12] party cups", "[1/2] lemon", "[11:58] train ticket"];
        assert_eq!(SharedItems::of(&short.join("\n")), short);
        // A task's mark that is all the line says is what it says.
        assert_eq!(SharedItems::of("🔁 batteries"), ["🔁 batteries"]);
    }

    #[test]
    fn shared_items_are_read_once() {
        let twice = "Eggs ⏳ 2026-12-30 ⏳ 2026-12-31 <This message was edited>";
        for text in MESSAGES.iter().chain(&AS_THEY_ARE).chain(&[CHAT, MARKED, twice]) {
            let items = SharedItems::of(text);
            assert_eq!(SharedItems::of(&items.join("\n")), items, "{text}");
        }
        assert_eq!(SharedItems::of(twice), ["Eggs"]);
    }

    #[test]
    fn a_line_ends_at_any_break() {
        for end in ["\n", "\r\n", "\r", "\u{2028}", "\u{2029}", "\n\n"] {
            assert_eq!(SharedItems::of(&format!("Eggs{end}half\u{a0}fat milk{end}")), ["Eggs", "half fat milk"]);
        }
        assert_eq!(SharedItems::of("نیم\u{200c}کره"), ["نیم\u{200c}کره"]);
    }

    #[test]
    fn what_a_chat_or_a_mail_adds_is_left_out() {
        let text = "[30/12/2026, 11:58] Sara: <Media omitted>\nOn Wed, 30 Dec 2026 at 11:58, Sara Example wrote:\n> Eggs\n<Media omitted> <This message was edited>\n🛒";
        assert_eq!(SharedItems::of(text), ["Eggs"]);
    }
}
