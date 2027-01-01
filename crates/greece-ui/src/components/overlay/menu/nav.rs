//! Pure keyboard navigation for a menu: next row, ends, type-to-search.
//!
//! Responsibility: pick which row a key should land on. It holds no UI state.

use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Point};

/// How long a pause ends a type-to-search word.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(900);

/// The next pickable index after `from`, wrapping. `None` when nothing is pickable.
pub(super) fn step(pickable: &[bool], from: Option<usize>, forward: bool) -> Option<usize> {
    let n = pickable.len();
    if n == 0 {
        return None;
    }
    let start = match (from, forward) {
        (Some(i), _) => i,
        (None, true) => n - 1,
        (None, false) => 0,
    };
    (1..=n)
        .map(|k| {
            if forward {
                (start + k) % n
            } else {
                (start + n - (k % n)) % n
            }
        })
        .find(|&i| pickable[i])
}

/// The first or last pickable index.
pub(super) fn edge(pickable: &[bool], last: bool) -> Option<usize> {
    if last {
        pickable.iter().rposition(|&p| p)
    } else {
        pickable.iter().position(|&p| p)
    }
}

/// The pickable index whose label starts with `typed`, ignoring case. One
/// letter searches after `from`, so repeating it cycles. A longer word
/// searches from `from`, so it keeps the current row when it still matches.
pub(super) fn typeahead(rows: &[(bool, &str)], from: Option<usize>, typed: &str) -> Option<usize> {
    let n = rows.len();
    let typed = typed.to_lowercase();
    let skip = usize::from(typed.chars().count() == 1);
    let start = from.map_or(0, |i| i + skip);
    (0..n)
        .map(|k| (start + k) % n)
        .find(|&i| rows[i].0 && rows[i].1.to_lowercase().starts_with(&typed))
}

/// The pickable row whose painted bounds contain `pointer`.
pub(super) fn row_under(
    bounds: &[Option<Bounds<Pixels>>],
    pickable: &[bool],
    pointer: Point<Pixels>,
) -> Option<usize> {
    bounds
        .iter()
        .zip(pickable)
        .position(|(b, &ok)| ok && b.is_some_and(|b| b.contains(&pointer)))
}

/// The letters typed so far for type-to-search.
#[derive(Default)]
pub(super) struct TypeBuffer {
    text: String,
    at: Option<Instant>,
}

impl TypeBuffer {
    /// Adds `text` to the word, or starts a new word after a pause.
    pub(super) fn push(&mut self, text: &str, now: Instant) -> &str {
        let stale = self
            .at
            .is_none_or(|at| now.saturating_duration_since(at) > TYPEAHEAD_RESET);
        if stale {
            self.text.clear();
        }
        self.text.push_str(text);
        self.at = Some(now);
        &self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_skips_disabled_and_wraps() {
        let p = [true, false, true, true];
        assert_eq!(step(&p, None, true), Some(0));
        assert_eq!(step(&p, None, false), Some(3));
        assert_eq!(step(&p, Some(0), true), Some(2));
        assert_eq!(step(&p, Some(3), true), Some(0));
        assert_eq!(step(&p, Some(0), false), Some(3));
        assert_eq!(step(&p, Some(2), false), Some(0));
    }

    #[test]
    fn step_with_nothing_pickable_stays_none() {
        assert_eq!(step(&[false, false], Some(0), true), None);
        assert_eq!(step(&[], None, true), None);
    }

    #[test]
    fn row_under_finds_the_pickable_row_holding_the_pointer() {
        use gpui::{point, px, size};
        let b = |y: f32| Some(Bounds::new(point(px(0.), px(y)), size(px(100.), px(20.))));
        let bounds = [b(0.), b(20.), None, b(40.)];
        let pickable = [true, false, false, true];
        assert_eq!(
            row_under(&bounds, &pickable, point(px(5.), px(5.))),
            Some(0)
        );
        assert_eq!(row_under(&bounds, &pickable, point(px(5.), px(25.))), None);
        assert_eq!(
            row_under(&bounds, &pickable, point(px(5.), px(45.))),
            Some(3)
        );
        assert_eq!(row_under(&bounds, &pickable, point(px(500.), px(5.))), None);
    }

    #[test]
    fn edges_find_first_and_last() {
        let p = [false, true, true, false];
        assert_eq!(edge(&p, false), Some(1));
        assert_eq!(edge(&p, true), Some(2));
    }

    #[test]
    fn typeahead_cycles_single_letters_and_extends_words() {
        let rows = [
            (true, "Copy"),
            (true, "Cut"),
            (false, "Clear"),
            (true, "Paste"),
        ];
        assert_eq!(typeahead(&rows, None, "c"), Some(0));
        assert_eq!(typeahead(&rows, Some(0), "c"), Some(1));
        assert_eq!(typeahead(&rows, Some(1), "c"), Some(0));
        assert_eq!(typeahead(&rows, Some(0), "cu"), Some(1));
        assert_eq!(typeahead(&rows, Some(0), "co"), Some(0));
        assert_eq!(typeahead(&rows, None, "z"), None);
    }

    #[test]
    fn typed_word_restarts_after_a_pause() {
        let mut b = TypeBuffer::default();
        let t = Instant::now();
        assert_eq!(b.push("a", t), "a");
        assert_eq!(b.push("b", t + Duration::from_millis(100)), "ab");
        assert_eq!(b.push("c", t + Duration::from_secs(5)), "c");
    }
}
