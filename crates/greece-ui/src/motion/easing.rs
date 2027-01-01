//! Easing curves: maps linear progress `0..=1` to eased progress.
//!
//! Single responsibility: pure functions from a progress value to a progress value.

/// Clamps `t` to `0..=1`. NaN becomes 0.
fn unit(t: f32) -> f32 {
    if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) }
}

/// Decelerating cubic: fast start, gentle landing.
pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - unit(t);
    1.0 - u * u * u
}

/// Cubic that accelerates, then decelerates.
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = unit(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let u = -2.0 * t + 2.0;
        1.0 - u * u * u / 2.0
    }
}

/// Exponential deceleration: very fast start, long soft landing.
pub fn ease_out_expo(t: f32) -> f32 {
    let t = unit(t);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2f32.powf(-10.0 * t)
    }
}

/// Classic smooth step `3t² - 2t³`.
pub fn smoothstep(t: f32) -> f32 {
    let t = unit(t);
    t * t * (3.0 - 2.0 * t)
}

/// A css-style `cubic-bezier(x1, y1, x2, y2)` curve from (0,0) to (1,1).
///
/// `x1` and `x2` are clamped to `0..=1`, as css does, so `x(t)` stays monotonic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

impl CubicBezier {
    /// css `ease`.
    pub const EASE: Self = Self::new(0.25, 0.1, 0.25, 1.0);
    /// css `ease-out`.
    pub const EASE_OUT: Self = Self::new(0.0, 0.0, 0.58, 1.0);
    /// css `ease-in-out`.
    pub const EASE_IN_OUT: Self = Self::new(0.42, 0.0, 0.58, 1.0);

    /// Creates a curve from its two control points.
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self {
            x1: x1.clamp(0.0, 1.0),
            y1,
            x2: x2.clamp(0.0, 1.0),
            y2,
        }
    }

    fn coord(a: f32, b: f32, s: f32) -> f32 {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    }

    /// Eased value at linear progress `t`.
    pub fn ease(&self, t: f32) -> f32 {
        let t = unit(t);
        // Bisect for the curve parameter whose x equals `t`; 24 steps give
        // far better than pixel precision.
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if Self::coord(self.x1, self.x2, mid) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Self::coord(self.y1, self.y2, (lo + hi) / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_hit_their_endpoints_and_clamp() {
        let curves: [fn(f32) -> f32; 4] =
            [ease_out_cubic, ease_in_out_cubic, ease_out_expo, smoothstep];
        for f in curves {
            assert!(f(0.0).abs() < 1e-6);
            assert!((f(1.0) - 1.0).abs() < 1e-6);
            assert_eq!(f(-3.0), f(0.0));
            assert_eq!(f(9.0), f(1.0));
            assert_eq!(f(f32::NAN), f(0.0));
        }
    }

    #[test]
    fn ease_out_is_ahead_of_linear_and_in_out_is_symmetric() {
        assert!(ease_out_cubic(0.3) > 0.3);
        assert!(ease_out_expo(0.3) > ease_out_cubic(0.3) - 0.2);
        assert!((ease_in_out_cubic(0.5) - 0.5).abs() < 1e-6);
        assert!((ease_in_out_cubic(0.25) + ease_in_out_cubic(0.75) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn bezier_matches_linear_and_known_points() {
        let linear = CubicBezier::new(1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0);
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            assert!((linear.ease(t) - t).abs() < 1e-3);
        }
        assert!((CubicBezier::EASE_IN_OUT.ease(0.5) - 0.5).abs() < 1e-3);
        assert!(CubicBezier::EASE_OUT.ease(0.2) > 0.2);
        assert!((CubicBezier::EASE.ease(1.0) - 1.0).abs() < 1e-4);
    }
}
