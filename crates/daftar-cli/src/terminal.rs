//! What the command writes on a terminal. A note is text other people can
//! write, and a control character in it is an order to the terminal: an OSC
//! 52 replaces the clipboard, an OSC 8 disguises a link, a cursor move hides
//! a line. On a terminal each is written so it can be read (`\u001b`, as
//! JSON writes it); in a pipe or a file every byte goes out as it is.

use std::borrow::Cow;
use std::io::{self, IsTerminal, Write};

/// The styles the command itself writes (`paint`, the hooks' lines, a
/// search's matches), which pass. In a note they color text and no more.
const STYLES: [&str; 9] =
    ["\x1b[0m", "\x1b[1m", "\x1b[2m", "\x1b[31m", "\x1b[1;31m", "\x1b[1;32m", "\x1b[1;33m", "\x1b[1;35m", "\x1b[1;36m"];

/// [text] with its control characters written out, but for a tab, a line's
/// end and [STYLES]. The joiners and marks of Persian text are none of them.
pub fn printable(text: &str) -> Cow<'_, str> {
    let harmless = |c: char| !c.is_control() || c == '\n' || c == '\t';
    if text.chars().all(harmless) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(style) = STYLES.iter().find(|style| rest.starts_with(**style)) {
            shown.push_str(style);
            rest = &rest[style.len()..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        // A carriage return alone writes over the line; before \n it is a note's CRLF.
        if harmless(c) || (c == '\r' && rest.starts_with('\n')) {
            shown.push(c);
        } else {
            shown.push_str(&format!("\\u{:04x}", u32::from(c)));
        }
    }
    Cow::Owned(shown)
}

/// [text] as it goes to a [terminal], or to a pipe or a file.
fn shown(text: &str, terminal: bool) -> Cow<'_, str> {
    if terminal { printable(text) } else { Cow::Borrowed(text) }
}

/// Writes [text] on stdout.
pub fn print(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    let terminal = stdout.is_terminal();
    stdout.write_all(shown(text, terminal).as_bytes())?;
    stdout.flush()
}

/// Writes [line] and a line's end on stderr; a stderr that is closed hears nothing.
pub fn complain(line: std::fmt::Arguments) {
    let mut stderr = io::stderr().lock();
    let terminal = stderr.is_terminal();
    let _ = stderr.write_all(shown(&format!("{line}\n"), terminal).as_bytes());
}

/// Clears the screen, for a command that draws it again.
pub fn clear() {
    let mut stdout = io::stdout().lock();
    let _ = stdout.write_all(b"\x1b[2J\x1b[H").and_then(|()| stdout.flush());
}

/// Stdout for a walk that asks on a terminal (`drill`, `inbox`): each text
/// written goes out [printable].
pub struct Screen;

impl Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        io::stdout().write_all(printable(&String::from_utf8_lossy(bytes)).as_bytes())?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_character_is_written_out_on_a_terminal() {
        for (text, wanted) in [
            ("T.md:1\t[ ] x\u{1b}]52;c;aGk=\u{7}y", "T.md:1\t[ ] x\\u001b]52;c;aGk=\\u0007y"),
            ("\u{1b}[2J\u{1b}[8mhidden", "\\u001b[2J\\u001b[8mhidden"),
            ("safe\rfake\u{8}\u{7f}\u{9b}2J", "safe\\u000dfake\\u0008\\u007f\\u009b2J"),
            ("one\r\ntwo\n", "one\r\ntwo\n"),
            ("\u{1b}[1mbold\u{1b}[0m \u{1b}[1;35mdaftar\u{1b}[0m", "\u{1b}[1mbold\u{1b}[0m \u{1b}[1;35mdaftar\u{1b}[0m"),
            ("می\u{200c}خواهم \u{200f}✅ 📅", "می\u{200c}خواهم \u{200f}✅ 📅"),
        ] {
            assert_eq!(shown(text, true), wanted);
            // A pipe gets every byte.
            assert_eq!(shown(text, false), text);
        }
    }
}
