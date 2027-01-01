use super::*;
use proptest::prelude::*;

#[test]
fn breakpoints_have_framework_defaults() {
    let bp = Breakpoints::default();
    assert_eq!(
        (
            bp.tiny,
            bp.narrow,
            bp.regular,
            bp.wide,
            bp.spacious,
            bp.grand
        ),
        (0.0, 360.0, 480.0, 720.0, 1100.0, 1440.0)
    );
}

#[test]
fn from_width_classifies_default_boundaries() {
    let bp = Breakpoints::default();
    let cases = [
        (0.0, Room::Tiny),
        (359.9, Room::Tiny),
        (360.0, Room::Narrow),
        (479.9, Room::Narrow),
        (480.0, Room::Regular),
        (719.9, Room::Regular),
        (720.0, Room::Wide),
        (1099.9, Room::Wide),
        (1100.0, Room::Spacious),
        (1439.9, Room::Spacious),
        (1440.0, Room::Grand),
        (4000.0, Room::Grand),
    ];
    for (px, room) in cases {
        assert_eq!(Room::from_width(px, &bp), room, "room at {px}");
        let width = AppWidth::from_width(px, &bp);
        assert_eq!(width as u8, room as u8, "app width at {px}");
    }
}

#[test]
fn from_width_uses_custom_breakpoints() {
    let bp = Breakpoints::new(0.0, 10.0, 100.0, 200.0, 300.0, 400.0);
    assert_eq!(Room::from_width(9.9, &bp), Room::Tiny);
    assert_eq!(Room::from_width(10.0, &bp), Room::Narrow);
    assert_eq!(Room::from_width(99.9, &bp), Room::Narrow);
    assert_eq!(Room::from_width(100.0, &bp), Room::Regular);
    assert_eq!(Room::from_width(200.0, &bp), Room::Wide);
    assert_eq!(Room::from_width(300.0, &bp), Room::Spacious);
    assert_eq!(Room::from_width(400.0, &bp), Room::Grand);
}

#[test]
#[allow(deprecated)]
fn from_four_keeps_the_classic_four_steps() {
    let bp = Breakpoints::from_four(0.0, 480.0, 720.0, 1100.0);
    assert_eq!(Room::from_width(100.0, &bp), Room::Narrow);
    assert_eq!(Room::from_width(5000.0, &bp), Room::Spacious);
}

#[test]
fn ladder_is_ordered_and_complete() {
    assert_eq!(Room::ALL.len(), Room::COUNT);
    assert!(Room::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(AppWidth::ALL.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn helpers_fold_the_extremes() {
    assert!(Room::Tiny.is_compact());
    assert!(Room::Narrow.is_compact());
    assert!(!Room::Regular.is_compact());
    assert!(Room::Wide.at_least(Room::Regular));
    assert!(!Room::Narrow.at_least(Room::Wide));
    assert_eq!(Room::Tiny.classic(), Room::Narrow);
    assert_eq!(Room::Grand.classic(), Room::Spacious);
    assert_eq!(AppWidth::Regular.classic(), AppWidth::Regular);
}

#[test]
fn steady_ignores_sub_pixel_moves() {
    let mut width = Steady::new(100.0);
    assert!(!width.set(100.2));
    assert_eq!(width.get(), 100.0);
    assert!(width.set(101.0));
    assert_eq!(width.get(), 101.0);
    assert!(!width.set(f32::NAN));
}

/// Generates breakpoint configurations whose thresholds are ordered.
fn ordered_breakpoints() -> impl Strategy<Value = Breakpoints> {
    (0.0f32..600.0, 0.0f32..600.0, 0.0f32..600.0, 0.0f32..600.0).prop_map(|(narrow, a, b, c)| {
        let regular = narrow + a;
        let wide = regular + b;
        let spacious = wide + c;
        Breakpoints::new(0.0, narrow, regular, wide, spacious, spacious + 1.0)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn room_monotonicity(
        w1 in -1000.0f32..5000.0,
        w2 in -1000.0f32..5000.0,
        breakpoints in ordered_breakpoints(),
    ) {
        prop_assume!(w1 < w2);
        prop_assert!(Room::from_width(w1, &breakpoints) <= Room::from_width(w2, &breakpoints));
        prop_assert!(AppWidth::from_width(w1, &breakpoints) <= AppWidth::from_width(w2, &breakpoints));
    }
}
