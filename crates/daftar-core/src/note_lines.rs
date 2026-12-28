//! Where a line goes in a note, for an edit that adds one: a tracker's day
//! or an item of the shopping list. A line put inside fenced code is read by
//! nothing, and one put in the middle of a list item takes its lines.

use std::collections::HashSet;

/// The lines of fenced code among [lines] from [start] on, the fences too.
pub(crate) fn fenced(lines: &[&str], start: usize) -> HashSet<usize> {
    let mut open: Option<String> = None;
    let inside = lines.iter().enumerate().skip(start).filter(|(_, line)| {
        let was = open.is_some();
        crate::note_parser::fenced(line, &mut open);
        was || open.is_some()
    });
    inside.map(|(at, _)| at).collect()
}

/// The last line of the list item on [at], before [end]: its indented lines
/// are its own, and the rest of a code block that starts in them.
pub(crate) fn end_of_item(lines: &[&str], at: usize, end: usize, fenced: &HashSet<usize>) -> usize {
    let mut last = at;
    for (next, line) in lines.iter().enumerate().take(end).skip(at + 1) {
        if line.trim().is_empty() {
            continue;
        }
        let in_code = last > at && (last..=next).all(|at| fenced.contains(&at));
        if !line.starts_with([' ', '\t']) && !in_code {
            break;
        }
        last = next;
    }
    last
}
