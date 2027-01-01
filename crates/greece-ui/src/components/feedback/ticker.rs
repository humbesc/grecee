//! The pulse shape of the ambient loops.
//!
//! The clock itself lives in `motion/ambient.rs` (`Motion::Loop`).

/// A smooth rise and fall: `0.0` at phase 0, `1.0` at phase 0.5, `0.0` at 1.
pub(crate) fn wave(phase: f32) -> f32 {
    0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_peaks_in_the_middle() {
        assert!(wave(0.0).abs() < 1e-6);
        assert!((wave(0.5) - 1.0).abs() < 1e-6);
        assert!(wave(1.0).abs() < 1e-5);
    }
}
