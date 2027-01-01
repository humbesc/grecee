//! The number line of a slider: range, snapping, keys and handle limits.
//!
//! Responsibility: pure value math, with no drawing and no input events, so
//! it can be tested without a window.

/// The range and step sizes of a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Scale {
    pub min: f32,
    pub max: f32,
    /// Smallest change; `0.0` means continuous.
    pub step: f32,
    /// Change for Page Up and Page Down.
    pub page: f32,
}

impl Scale {
    /// A scale with `min <= max`, `step >= 0` and a page of ten steps by default.
    pub fn new(min: f32, max: f32, step: f32, page: Option<f32>) -> Self {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let step = step.max(0.0);
        let span = max - min;
        let page =
            page.filter(|p| *p > 0.0)
                .unwrap_or(if step > 0.0 { step * 10.0 } else { span / 10.0 });
        Self {
            min,
            max,
            step,
            page,
        }
    }

    /// Clamps `value` into the range and rounds it to the nearest step.
    pub fn snap(&self, value: f32) -> f32 {
        let value = if value.is_nan() { self.min } else { value };
        let value = if self.step > 0.0 {
            self.min + ((value - self.min) / self.step).round() * self.step
        } else {
            value
        };
        value.clamp(self.min, self.max)
    }

    /// Where `value` sits in the range, from `0.0` to `1.0`.
    pub fn fraction(&self, value: f32) -> f32 {
        let span = self.max - self.min;
        if span <= 0.0 {
            return 0.0;
        }
        ((value - self.min) / span).clamp(0.0, 1.0)
    }

    /// The snapped value at `fraction` of the range.
    pub fn at_fraction(&self, fraction: f32) -> f32 {
        self.snap(self.min + (self.max - self.min) * fraction.clamp(0.0, 1.0))
    }

    /// The value a key moves `current` to, or `None` if the key does nothing.
    /// Without a step, arrow keys move by a hundredth of the range.
    pub fn key_target(&self, current: f32, key: &str) -> Option<f32> {
        let small = if self.step > 0.0 {
            self.step
        } else {
            (self.max - self.min) / 100.0
        };
        let target = match key {
            "right" | "up" => current + small,
            "left" | "down" => current - small,
            "pageup" => current + self.page,
            "pagedown" => current - self.page,
            "home" => self.min,
            "end" => self.max,
            _ => return None,
        };
        Some(self.snap(target))
    }
}

/// Bounds for handle `index` of `values` so handles never cross.
pub(super) fn limits(scale: &Scale, values: &[f32], index: usize) -> (f32, f32) {
    let low = if index > 0 {
        values[index - 1]
    } else {
        scale.min
    };
    let high = values.get(index + 1).copied().unwrap_or(scale.max);
    (low, high)
}

/// The handle closest to `fraction` of the range. On a tie the handle on the
/// side of the press wins, so two stacked handles can still be pulled apart.
pub(super) fn nearest(scale: &Scale, values: &[f32], fraction: f32) -> usize {
    let mut best = 0;
    for (i, value) in values.iter().enumerate() {
        let d = (scale.fraction(*value) - fraction).abs();
        let best_d = (scale.fraction(values[best]) - fraction).abs();
        let past = fraction > scale.fraction(*value);
        if d < best_d || (d == best_d && past) {
            best = i;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> Scale {
        Scale::new(0.0, 100.0, 5.0, None)
    }

    #[test]
    fn snap_rounds_to_step_and_clamps() {
        let s = scale();
        assert_eq!(s.snap(12.0), 10.0);
        assert_eq!(s.snap(13.0), 15.0);
        assert_eq!(s.snap(-4.0), 0.0);
        assert_eq!(s.snap(400.0), 100.0);
        assert_eq!(s.snap(f32::NAN), 0.0);
    }

    #[test]
    fn swapped_range_is_repaired_and_flat_range_is_safe() {
        let s = Scale::new(10.0, 0.0, 0.0, None);
        assert_eq!((s.min, s.max), (0.0, 10.0));
        let flat = Scale::new(3.0, 3.0, 1.0, None);
        assert_eq!(flat.fraction(3.0), 0.0);
        assert_eq!(flat.at_fraction(0.7), 3.0);
    }

    #[test]
    fn fraction_round_trips() {
        let s = scale();
        assert_eq!(s.fraction(25.0), 0.25);
        assert_eq!(s.at_fraction(0.25), 25.0);
        assert_eq!(s.at_fraction(2.0), 100.0);
    }

    #[test]
    fn keys_move_by_step_page_and_ends() {
        let s = scale();
        assert_eq!(s.key_target(50.0, "right"), Some(55.0));
        assert_eq!(s.key_target(50.0, "down"), Some(45.0));
        assert_eq!(s.key_target(50.0, "pageup"), Some(100.0));
        assert_eq!(s.key_target(50.0, "pagedown"), Some(0.0));
        assert_eq!(s.key_target(50.0, "home"), Some(0.0));
        assert_eq!(s.key_target(50.0, "end"), Some(100.0));
        assert_eq!(s.key_target(100.0, "right"), Some(100.0));
        assert_eq!(s.key_target(50.0, "a"), None);
    }

    #[test]
    fn continuous_keys_use_a_hundredth() {
        let s = Scale::new(0.0, 1.0, 0.0, None);
        assert!((s.key_target(0.5, "right").unwrap() - 0.51).abs() < 1e-6);
    }

    #[test]
    fn limits_keep_handles_in_order() {
        let s = scale();
        let v = [20.0, 60.0];
        assert_eq!(limits(&s, &v, 0), (0.0, 60.0));
        assert_eq!(limits(&s, &v, 1), (20.0, 100.0));
        assert_eq!(limits(&s, &[40.0], 0), (0.0, 100.0));
    }

    #[test]
    fn nearest_picks_closest_and_breaks_ties_toward_the_press() {
        let s = scale();
        assert_eq!(nearest(&s, &[20.0, 80.0], 0.3), 0);
        assert_eq!(nearest(&s, &[20.0, 80.0], 0.7), 1);
        assert_eq!(nearest(&s, &[50.0, 50.0], 0.9), 1);
        assert_eq!(nearest(&s, &[50.0, 50.0], 0.1), 0);
    }
}
