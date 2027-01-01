//! Behavior block `Step`: index math over a list with disabled items.
//!
//! Responsibility: the next index for a key intent, the tab stop of a set and
//! the window of a long list. Pure: no gpui types.

use std::ops::Range;

use super::KeyIntent;

/// What happens at the ends of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    /// Past the last comes the first (menu, radio).
    #[default]
    Wrap,
    /// The ends stop the move (tabs, table, page dots).
    Clamp,
}

/// Moves an index over `enabled` items.
#[derive(Clone, Copy, Debug)]
pub struct Stepper<'a> {
    pub enabled: &'a [bool],
    pub edge: Edge,
    /// Items moved by `PagePrev` and `PageNext`. Paging never wraps.
    pub page: usize,
}

impl Stepper<'_> {
    /// The index after `intent`. `from: None` means "nothing active yet": Next
    /// gives the first enabled item, Prev the last, a page key the first.
    /// When no other item can be reached, the result is `from` itself (if it is
    /// enabled), so the caller compares with `from` to know whether it moved.
    /// `None` only when nothing is enabled. Intents that do not move give `None`.
    pub fn apply(&self, from: Option<usize>, intent: KeyIntent) -> Option<usize> {
        let n = self.enabled.len();
        let on = |i: usize| self.enabled.get(i).copied().unwrap_or(false);
        let stay = from.filter(|&i| on(i));
        let first = self.enabled.iter().position(|&e| e);
        let last = self.enabled.iter().rposition(|&e| e);
        let Some(from) = from else {
            return match intent {
                KeyIntent::Next | KeyIntent::First | KeyIntent::PageNext | KeyIntent::PagePrev => first,
                KeyIntent::Prev | KeyIntent::Last => last,
                _ => None,
            };
        };
        match intent {
            KeyIntent::First => first,
            KeyIntent::Last => last,
            KeyIntent::Next | KeyIntent::Prev => {
                let forward = intent == KeyIntent::Next;
                let found = match self.edge {
                    Edge::Wrap => (1..n)
                        .map(|k| if forward { (from + k) % n } else { (from + n - k) % n })
                        .find(|&i| on(i)),
                    Edge::Clamp if forward => (from + 1..n).find(|&i| on(i)),
                    Edge::Clamp => (0..from.min(n)).rev().find(|&i| on(i)),
                };
                found.or(stay)
            }
            KeyIntent::PageNext | KeyIntent::PagePrev if n > 0 => {
                let page = self.page.max(1);
                let found = if intent == KeyIntent::PageNext {
                    let target = (from + page).min(n - 1);
                    (from..=target).rev().find(|&i| on(i))
                } else {
                    let target = from.saturating_sub(page);
                    (target..=from.min(n - 1)).find(|&i| on(i))
                };
                found.or(stay)
            }
            _ => None,
        }
    }

    /// The index that receives Tab: `chosen` if enabled, else the first enabled.
    pub fn tab_stop(&self, chosen: Option<usize>) -> Option<usize> {
        chosen
            .filter(|&i| self.enabled.get(i).copied().unwrap_or(false))
            .or_else(|| self.enabled.iter().position(|&e| e))
    }
}

/// How a long list is cut down around the current item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    /// The current item sits in the middle (page dots).
    Centered,
    /// The first `max` items stay until the current item falls outside; then it
    /// is the last one shown (tabs: the chosen tab stays in the strip).
    KeepChosen,
}

/// The items drawn when there are `count`, `current` is chosen and at most `max` fit.
pub fn window(count: usize, current: usize, max: usize, mode: WindowMode) -> Range<usize> {
    let max = max.max(1);
    if count <= max {
        return 0..count;
    }
    let start = match mode {
        WindowMode::Centered => current.saturating_sub(max / 2),
        WindowMode::KeepChosen => (current + 1).saturating_sub(max),
    };
    let start = start.min(count - max);
    start..start + max
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyIntent::*;

    fn wrap(e: &[bool]) -> Stepper<'_> {
        Stepper { enabled: e, edge: Edge::Wrap, page: 1 }
    }
    fn clamp(e: &[bool], page: usize) -> Stepper<'_> {
        Stepper { enabled: e, edge: Edge::Clamp, page }
    }

    // menu/nav.rs step_skips_disabled_and_wraps
    #[test]
    fn menu_wraps_and_skips_disabled() {
        let s = wrap(&[true, false, true, true]);
        assert_eq!(s.apply(None, Next), Some(0));
        assert_eq!(s.apply(None, Prev), Some(3));
        assert_eq!(s.apply(Some(0), Next), Some(2));
        assert_eq!(s.apply(Some(3), Next), Some(0));
        assert_eq!(s.apply(Some(0), Prev), Some(3));
        assert_eq!(s.apply(Some(2), Prev), Some(0));
    }

    // menu/nav.rs step_with_nothing_pickable_stays_none, edges_find_first_and_last
    #[test]
    fn nothing_enabled_gives_none_and_ends_are_found() {
        assert_eq!(wrap(&[false, false]).apply(Some(0), Next), None);
        assert_eq!(wrap(&[]).apply(None, Next), None);
        assert_eq!(wrap(&[]).apply(Some(0), Prev), None);
        let s = wrap(&[false, true, true, false]);
        assert_eq!(s.apply(Some(2), First), Some(1));
        assert_eq!(s.apply(Some(1), Last), Some(2));
    }

    // radio.rs step_wraps_and_skips_disabled, step_finds_nothing_when_alone
    #[test]
    fn radio_wraps_and_an_only_item_stays() {
        let s = wrap(&[true, false, true, true]);
        assert_eq!(s.apply(Some(0), Next), Some(2));
        assert_eq!(s.apply(Some(3), Next), Some(0));
        assert_eq!(s.apply(Some(0), Prev), Some(3));
        assert_eq!(s.apply(Some(2), Prev), Some(0));
        // Old code gave None when alone; the stepper gives `from` (no move).
        assert_eq!(wrap(&[true]).apply(Some(0), Next), Some(0));
        assert_eq!(wrap(&[true, false]).apply(Some(0), Next), Some(0));
    }

    // radio.rs tab_stop_prefers_selected_enabled
    #[test]
    fn tab_stop_prefers_chosen_enabled() {
        assert_eq!(wrap(&[true, true, true]).tab_stop(Some(2)), Some(2));
        assert_eq!(wrap(&[true, false, true]).tab_stop(Some(1)), Some(0));
        assert_eq!(wrap(&[false, true]).tab_stop(None), Some(1));
        assert_eq!(wrap(&[false]).tab_stop(None), None);
        assert_eq!(wrap(&[true]).tab_stop(Some(5)), Some(0));
    }

    // tabs.rs step_skips_disabled_and_stops_at_the_ends (old code: disabled flags)
    #[test]
    fn tabs_clamp_and_skip_disabled() {
        let s = clamp(&[true, false, true], 1);
        assert_eq!(s.apply(Some(0), Next), Some(2));
        assert_eq!(s.apply(Some(2), Prev), Some(0));
        // Old code gave None at the ends; the stepper gives `from`.
        assert_eq!(s.apply(Some(0), Prev), Some(0));
        assert_eq!(s.apply(Some(2), Next), Some(2));
    }

    // page_dots.rs keys_pick_neighbor_first_and_last
    #[test]
    fn page_dots_clamp_neighbor_first_last() {
        let all = [true; 5];
        let s = clamp(&all, 1);
        assert_eq!(s.apply(Some(0), Prev), Some(0));
        assert_eq!(s.apply(Some(4), Next), Some(4));
        assert_eq!(s.apply(Some(1), Next), Some(2));
        assert_eq!(s.apply(Some(3), First), Some(0));
        assert_eq!(s.apply(Some(3), Last), Some(4));
        assert_eq!(s.apply(Some(3), Activate), None);
        assert_eq!(clamp(&[], 1).apply(Some(0), Last), None);
    }

    // selection.rs arrows_clamp_and_start_from_the_ends (count 10, page 4)
    #[test]
    fn table_clamps_and_pages() {
        let all = [true; 10];
        let s = clamp(&all, 4);
        assert_eq!(s.apply(None, Next), Some(0));
        assert_eq!(s.apply(None, Prev), Some(9));
        assert_eq!(s.apply(Some(0), Prev), Some(0));
        assert_eq!(s.apply(Some(9), Next), Some(9));
        assert_eq!(s.apply(Some(8), PageNext), Some(9));
        assert_eq!(s.apply(Some(5), PagePrev), Some(1));
        assert_eq!(s.apply(Some(2), PagePrev), Some(0));
        assert_eq!(s.apply(None, PageNext), Some(0));
        assert_eq!(s.apply(None, PagePrev), Some(0));
        assert_eq!(s.apply(Some(5), First), Some(0));
        assert_eq!(s.apply(Some(5), Last), Some(9));
    }

    #[test]
    fn paging_skips_disabled_and_never_wraps() {
        let s = Stepper { enabled: &[true, true, false, false, true], edge: Edge::Wrap, page: 3 };
        assert_eq!(s.apply(Some(0), PageNext), Some(1));
        assert_eq!(s.apply(Some(1), PageNext), Some(4));
        assert_eq!(s.apply(Some(4), PageNext), Some(4));
        assert_eq!(s.apply(Some(0), PagePrev), Some(0));
    }

    // page_dots.rs window_centers_on_current_and_stays_inside
    #[test]
    fn centered_window() {
        let c = WindowMode::Centered;
        assert_eq!(window(3, 1, 7, c), 0..3);
        assert_eq!(window(20, 0, 7, c), 0..7);
        assert_eq!(window(20, 10, 7, c), 7..14);
        assert_eq!(window(20, 19, 7, c), 13..20);
        assert_eq!(window(20, 5, 0, c), 5..6);
    }

    // tabs.rs split_keeps_the_chosen_tab_in_the_strip
    #[test]
    fn keep_chosen_window_shows_the_chosen_item() {
        let k = WindowMode::KeepChosen;
        assert_eq!(window(3, 0, 5, k), 0..3);
        assert_eq!(window(6, 1, 3, k), 0..3);
        assert_eq!(window(6, 5, 3, k), 3..6);
        assert_eq!(window(6, 3, 3, k), 1..4);
    }
}
