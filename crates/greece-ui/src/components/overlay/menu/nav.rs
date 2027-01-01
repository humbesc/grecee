//! Pure keyboard navigation for a menu: next row, ends, type-to-search.
//!
//! Responsibility: pick which row a key should land on. It holds no UI state.

use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Point};

/// How long a pause ends a type-to-search word.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(900);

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
