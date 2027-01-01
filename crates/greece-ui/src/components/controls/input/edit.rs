//! The pure text model: a selection over a string and the edits on it.
//!
//! Responsibility: hold the text selection model and apply edits to it.
//!
//! Offsets are byte offsets on `char` boundaries. The model is controlled:
//! [`apply`] returns the next text and selection and changes nothing itself.

use std::ops::Range;

/// A selection: `anchor` stays put, `head` is the caret and moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    /// A caret past the end of any text. [`Selection::clamp`] puts it at the end.
    pub const END: Selection = Selection {
        anchor: usize::MAX,
        head: usize::MAX,
    };

    /// A caret at `at`.
    pub fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }

    /// The same selection, kept inside `text` and on `char` boundaries.
    pub fn clamp(self, text: &str) -> Self {
        let fix = |mut at: usize| {
            at = at.min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            at
        };
        Self {
            anchor: fix(self.anchor),
            head: fix(self.head),
        }
    }

    /// The selected byte range, low to high.
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// Whether nothing is selected.
    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

/// Where the caret goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    DocStart,
    DocEnd,
}

/// An edit that needs no clipboard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Command {
    /// Move the caret. `true` extends the selection.
    Move(Motion, bool),
    SelectAll,
    /// Replace the selection with text.
    Insert(String),
    Backspace,
    Delete,
    DeleteWordBack,
    DeleteWordForward,
}

/// Applies `command` and returns the next text and selection.
///
/// Without `multiline`, line breaks in inserted text are dropped.
pub(crate) fn apply(
    text: &str,
    selection: Selection,
    command: &Command,
    multiline: bool,
) -> (String, Selection) {
    let sel = selection.clamp(text);
    match command {
        Command::Move(motion, extend) => (text.to_owned(), moved(text, sel, *motion, *extend)),
        Command::SelectAll => (
            text.to_owned(),
            Selection {
                anchor: 0,
                head: text.len(),
            },
        ),
        Command::Insert(inserted) => {
            let clean: String = if multiline {
                inserted.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                inserted
                    .chars()
                    .filter(|c| !matches!(c, '\n' | '\r'))
                    .collect()
            };
            replace(text, sel.range(), &clean)
        }
        Command::Backspace => delete_by(text, sel, |at| prev_char(text, at)),
        Command::Delete => delete_by(text, sel, |at| next_char(text, at)),
        Command::DeleteWordBack => delete_by(text, sel, |at| word_left(text, at)),
        Command::DeleteWordForward => delete_by(text, sel, |at| word_right(text, at)),
    }
}

fn replace(text: &str, range: Range<usize>, with: &str) -> (String, Selection) {
    let mut next = String::with_capacity(text.len() + with.len());
    next.push_str(&text[..range.start]);
    next.push_str(with);
    next.push_str(&text[range.end..]);
    (next, Selection::caret(range.start + with.len()))
}

/// Deletes the selection, or else the span from the caret to `target(caret)`.
fn delete_by(text: &str, sel: Selection, target: impl Fn(usize) -> usize) -> (String, Selection) {
    let range = if sel.is_empty() {
        let other = target(sel.head);
        other.min(sel.head)..other.max(sel.head)
    } else {
        sel.range()
    };
    replace(text, range, "")
}

fn moved(text: &str, sel: Selection, motion: Motion, extend: bool) -> Selection {
    if !extend && !sel.is_empty() {
        // A plain arrow key collapses a selection to its near edge.
        match motion {
            Motion::Left => return Selection::caret(sel.range().start),
            Motion::Right => return Selection::caret(sel.range().end),
            _ => {}
        }
    }
    let head = match motion {
        Motion::Left => prev_char(text, sel.head),
        Motion::Right => next_char(text, sel.head),
        Motion::WordLeft => word_left(text, sel.head),
        Motion::WordRight => word_right(text, sel.head),
        Motion::LineStart => line_start(text, sel.head),
        Motion::LineEnd => line_end(text, sel.head),
        Motion::Up => vertical(text, sel.head, false),
        Motion::Down => vertical(text, sel.head, true),
        Motion::DocStart => 0,
        Motion::DocEnd => text.len(),
    };
    Selection {
        anchor: if extend { sel.anchor } else { head },
        head,
    }
}

fn prev_char(text: &str, at: usize) -> usize {
    text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
}

/// 0 for space, 1 for word characters, 2 for anything else.
fn class(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || c == '_' {
        1
    } else {
        2
    }
}

fn word_left(text: &str, at: usize) -> usize {
    let trimmed = text[..at].trim_end_matches(|c| class(c) == 0);
    let Some(last) = trimmed.chars().next_back() else {
        return 0;
    };
    trimmed.trim_end_matches(|c| class(c) == class(last)).len()
}

fn word_right(text: &str, at: usize) -> usize {
    let rest = &text[at..];
    let Some(first) = rest.chars().next() else {
        return at;
    };
    let after = if class(first) == 0 {
        rest
    } else {
        rest.trim_start_matches(|c| class(c) == class(first))
    };
    text.len() - after.trim_start_matches(|c| class(c) == 0).len()
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// Moves to the same column (in chars) of the previous or next line.
fn vertical(text: &str, at: usize, down: bool) -> usize {
    let start = line_start(text, at);
    let column = text[start..at].chars().count();
    let target_start = if down {
        match text[at..].find('\n') {
            Some(i) => at + i + 1,
            None => return text.len(),
        }
    } else {
        if start == 0 {
            return 0;
        }
        line_start(text, start - 1)
    };
    let target_end = line_end(text, target_start);
    text[target_start..target_end]
        .char_indices()
        .nth(column)
        .map_or(target_end, |(i, _)| target_start + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, sel: (usize, usize), command: Command) -> (String, (usize, usize)) {
        let (text, sel) = apply(
            text,
            Selection {
                anchor: sel.0,
                head: sel.1,
            },
            &command,
            true,
        );
        (text, (sel.anchor, sel.head))
    }

    #[test]
    fn insert_replaces_selection() {
        assert_eq!(
            run("hello", (1, 4), Command::Insert("a".into())),
            ("hao".into(), (2, 2))
        );
    }

    #[test]
    fn single_line_drops_breaks() {
        let (text, _) = apply("", Selection::END, &Command::Insert("a\nb".into()), false);
        assert_eq!(text, "ab");
    }

    #[test]
    fn backspace_and_delete_respect_chars() {
        assert_eq!(run("aé", (3, 3), Command::Backspace), ("a".into(), (1, 1)));
        assert_eq!(run("éa", (0, 0), Command::Delete), ("a".into(), (0, 0)));
        assert_eq!(run("a", (0, 0), Command::Backspace), ("a".into(), (0, 0)));
    }

    #[test]
    fn words() {
        let t = "foo  bar.baz";
        assert_eq!(word_right(t, 0), 5);
        assert_eq!(word_right(t, 5), 8);
        assert_eq!(word_left(t, 12), 9);
        assert_eq!(word_left(t, 9), 8);
        assert_eq!(word_left(t, 5), 0);
        assert_eq!(word_left(t, 0), 0);
        assert_eq!(run(t, (5, 5), Command::DeleteWordBack).0, "bar.baz");
        assert_eq!(run(t, (0, 0), Command::DeleteWordForward).0, "bar.baz");
    }

    #[test]
    fn selection_extends_and_collapses() {
        let (_, sel) = run("abc", (1, 1), Command::Move(Motion::Right, true));
        assert_eq!(sel, (1, 2));
        let (_, sel) = run("abc", (1, 3), Command::Move(Motion::Left, false));
        assert_eq!(sel, (1, 1));
        let (_, sel) = run("abc", (1, 3), Command::Move(Motion::Right, false));
        assert_eq!(sel, (3, 3));
        assert_eq!(run("abc", (1, 1), Command::SelectAll).1, (0, 3));
    }

    #[test]
    fn lines_and_columns() {
        let t = "ab\ncdef\ng";
        assert_eq!(line_start(t, 5), 3);
        assert_eq!(line_end(t, 5), 7);
        assert_eq!(vertical(t, 5, true), 9);
        assert_eq!(vertical(t, 5, false), 2);
        assert_eq!(vertical(t, 1, true), 4);
        assert_eq!(vertical(t, 8, true), 9);
        assert_eq!(vertical(t, 1, false), 0);
    }

    #[test]
    fn clamp_keeps_boundaries() {
        let sel = Selection {
            anchor: 2,
            head: 99,
        }
        .clamp("aé");
        assert_eq!((sel.anchor, sel.head), (1, 3));
        assert_eq!(Selection::END.clamp("ab"), Selection::caret(2));
    }
}
