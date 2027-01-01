use super::*;
use gpui::{Context, IntoElement, Render, Styled, TestAppContext, VisualTestContext, px};
use std::time::Duration;

const DT: f32 = 1.0 / 60.0;

struct SmoothHarness {
    smooth: Smooth,
    frame_requests: usize,
}

impl SmoothHarness {
    fn new() -> Self {
        Self {
            smooth: Smooth::width(0.0)
                .with_target(120.0)
                .with_pace(MotionPace::Fast),
            frame_requests: 0,
        }
    }
}

impl Render for SmoothHarness {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.smooth.follow_in(window, DT);
        if !self.smooth.resting() {
            self.frame_requests += 1;
        }
        gpui::div().w(self.smooth.pixels())
    }
}

fn spring_frames(pace: MotionPace, initial: f32, target: f32) -> u32 {
    let mut spring = Sprung::with_config(initial, target, 170.0, 26.0, 0.01);
    let mut frames = 0;
    while !spring.resting() && frames < 20_000 {
        spring.follow_with(DT, pace, false);
        frames += 1;
    }
    frames
}

#[test]
fn sprung_lands_on_target() {
    let mut spring = Sprung::new(0.0, 100.0);
    for _ in 0..1_000 {
        if spring.resting() {
            break;
        }
        spring.follow(DT);
    }

    assert!(spring.resting());
    assert_eq!(spring.value, 100.0);
    assert_eq!(spring.velocity, 0.0);
}

#[test]
fn reduce_motion_snaps_on_first_follow() {
    let mut spring = Sprung::with_config(3.0, 42.0, 0.001, 0.001, 0.01);
    spring.follow_with(DT, MotionPace::Default, ReduceMotion::Reduce);

    assert!(spring.resting());
    assert_eq!(spring.value, 42.0);
    assert_eq!(spring.velocity, 0.0);

    let mut spring = Sprung::with_config(-20.0, 10.0, 10_000.0, 10_000.0, 0.0001);
    spring.follow_with(DT, MotionPace::Fast, true);
    assert_eq!(spring.value, 10.0);
    assert!(spring.resting());
}

#[test]
fn motion_pace_scales_stiffness_and_damping() {
    let (slow_k, slow_d) = MotionPace::Slow.scale(100.0, 20.0);
    let (default_k, default_d) = MotionPace::Default.scale(100.0, 20.0);
    let (fast_k, fast_d) = MotionPace::Fast.scale(100.0, 20.0);

    assert_eq!((slow_k, slow_d), (25.0, 10.0));
    assert_eq!((default_k, default_d), (100.0, 20.0));
    assert_eq!((fast_k, fast_d), (400.0, 40.0));
    assert!(slow_k < default_k && default_k < fast_k);
    assert!(slow_d < default_d && default_d < fast_d);
}

#[test]
fn motion_pace_duration_order_matches_speed() {
    assert!(MotionPace::Slow.duration() > MotionPace::Default.duration());
    assert!(MotionPace::Default.duration() > MotionPace::Fast.duration());
}

#[test]
fn smooth_drives_a_layout_property_and_converges() {
    let mut smooth = Smooth::width(0.0).with_target(240.0);
    for _ in 0..2_000 {
        smooth.follow(DT);
        if smooth.resting() {
            break;
        }
    }

    assert_eq!(smooth.property, SmoothProperty::Width);
    assert!(smooth.resting());
    assert_eq!(smooth.value(), 240.0);
    assert_eq!(smooth.pixels(), px(240.0));
}

#[test]
fn smooth_lands_immediately_under_reduce_motion() {
    let mut smooth = Smooth::width(0.0)
        .with_target(100.0)
        .with_reduce_motion(true);
    assert_eq!(smooth.value(), 100.0);
    assert!(smooth.resting());

    smooth.set_target(40.0);
    assert_eq!(smooth.value(), 40.0);
    assert!(smooth.resting());

    let mut smooth = Smooth::with_settings(
        SmoothProperty::Left,
        10.0,
        MotionSettings::new(MotionPace::Fast, ReduceMotion::Reduce),
    );
    assert_eq!(smooth.value(), 10.0);
    smooth.follow(DT);
    assert_eq!(smooth.value(), 10.0);
}

#[test]
fn entrance_and_exit_land_immediately_under_reduce_motion() {
    let mut entrance = Entrance::new().with_reduce_motion(true);
    assert_eq!(entrance.duration(), 0.0);
    entrance.follow(DT);
    assert!(entrance.resting());
    assert_eq!(entrance.opacity(), 1.0);
    assert_eq!(entrance.scale(), 1.0);
    assert_eq!(entrance.translate(), 0.0);

    let mut exit = Exit::new();
    exit.follow_with(DT, MotionPace::Default, ReduceMotion::Reduce);
    assert_eq!(exit.duration(), 0.0);
    assert!(exit.resting());
    assert_eq!(exit.opacity(), 0.0);
    assert_eq!(exit.scale(), 0.96);
    assert_eq!(exit.translate(), 12.0);
}

#[test]
fn entrance_progress_is_clamped() {
    let mut entrance = Entrance::with_pace(MotionPace::Fast);
    for _ in 0..100 {
        entrance.follow(DT);
    }
    assert!(entrance.resting());
    assert_eq!(entrance.progress(), 1.0);
    assert_eq!(entrance.opacity(), 1.0);
}

#[gpui::test]
fn smooth_requests_frames_until_rest(cx: &mut TestAppContext) {
    let window = cx.open_window(gpui::size(px(400.0), px(300.0)), |_, _| {
        SmoothHarness::new()
    });
    let entity = window.entity(cx).expect("smooth harness");
    let visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    for _ in 0..500 {
        if visual.read(|cx| entity.read(cx).smooth.resting()) {
            break;
        }
        visual.run_until_parked_with_frame();
    }

    // Drain the frame that was already scheduled when the spring reached
    // its target. No further frame should be requested after that.
    visual.run_until_parked_with_frame();

    let (resting, value, frame_requests) = visual.read(|cx| {
        let harness = entity.read(cx);
        (
            harness.smooth.resting(),
            harness.smooth.value(),
            harness.frame_requests,
        )
    });
    assert!(resting);
    assert_eq!(value, 120.0);
    assert!(frame_requests > 0);

    for _ in 0..3 {
        visual.run_frame();
    }
    assert_eq!(
        visual.read(|cx| entity.read(cx).frame_requests),
        frame_requests
    );
}

// Feature: greece-framework, Property 7: Spring convergence
proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

    #[test]
    fn spring_converges(
        stiffness in 1.0f32..1_000.0,
        damping in 1.0f32..30.0,
        initial in -250.0f32..250.0,
        target in -250.0f32..250.0,
        velocity in -500.0f32..500.0,
        threshold in 0.05f32..1.0,
    ) {
        let mut spring = Sprung::with_config(initial, target, stiffness, damping, threshold);
        spring.velocity = velocity;
        let mut frames = 0;
        while !spring.resting() && frames < 20_000 {
            spring.follow(DT);
            frames += 1;
        }

        proptest::prop_assert!(spring.resting(), "spring did not settle in {frames} frames");
        proptest::prop_assert!((spring.value - target).abs() <= threshold);
    }
}

// Feature: greece-framework, Property 8: ReduceMotion snap
proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

    #[test]
    fn reduce_motion_snaps(
        stiffness in 0.001f32..10_000.0,
        damping in 0.0f32..10_000.0,
        initial in -1_000.0f32..1_000.0,
        target in -1_000.0f32..1_000.0,
        velocity in -1_000.0f32..1_000.0,
        threshold in 0.0001f32..10.0,
    ) {
        let mut spring = Sprung::with_config(initial, target, stiffness, damping, threshold);
        spring.velocity = velocity;
        spring.follow_with(DT, MotionPace::Default, ReduceMotion::Reduce);

        proptest::prop_assert!(spring.resting());
        proptest::prop_assert_eq!(spring.value, target);
        proptest::prop_assert_eq!(spring.velocity, 0.0);
    }
}

// Feature: greece-framework, Property 9: MotionPace ordering
proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

    #[test]
    fn motion_pace_orders_frames_to_rest(
        stiffness in 1.0f32..1_000.0,
        damping in 1.0f32..30.0,
        initial in -250.0f32..250.0,
        target in -250.0f32..250.0,
        velocity in -500.0f32..500.0,
        threshold in 0.05f32..1.0,
    ) {
        let frames = |pace| {
            let mut spring = Sprung::with_config(initial, target, stiffness, damping, threshold);
            spring.velocity = velocity;
            let mut frames = 0;
            while !spring.resting() && frames < 20_000 {
                spring.follow_with(DT, pace, false);
                frames += 1;
            }
            frames
        };

        let slow = frames(MotionPace::Slow);
        let default = frames(MotionPace::Default);
        let fast = frames(MotionPace::Fast);
        proptest::prop_assert!(slow >= default, "slow={slow} default={default}");
        proptest::prop_assert!(default >= fast, "default={default} fast={fast}");
    }
}

#[test]
fn motion_pace_orders_a_plain_panel_spring() {
    let slow = spring_frames(MotionPace::Slow, 0.0, 240.0);
    let default = spring_frames(MotionPace::Default, 0.0, 240.0);
    let fast = spring_frames(MotionPace::Fast, 0.0, 240.0);
    assert!(slow >= default);
    assert!(default >= fast);
    assert!(fast > 0);
}

#[test]
fn smooth_apply_uses_layout_not_transform() {
    let smooth = Smooth::height(42.0);
    assert_eq!(smooth.property, SmoothProperty::Height);
    assert_eq!(smooth.pixels(), px(42.0));
}

#[gpui::test]
fn crossfade_opacity_uses_motion_and_honors_reduce_motion(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let midpoint = crossfade_opacity(cx, Duration::from_millis(90), Duration::from_millis(180));
        assert!(midpoint > 0.0);
        assert!(midpoint < 1.0);

        set_reduce_motion(cx, true);
        assert_eq!(
            crossfade_opacity(cx, Duration::ZERO, Duration::from_millis(180)),
            1.0
        );
    });
}

#[gpui::test]
fn motion_settings_honor_gpui_reduce_motion(cx: &mut TestAppContext) {
    cx.update(|cx| {
        assert_eq!(MotionSettings::from_app(cx).pace, MotionPace::Default);
        assert!(!MotionSettings::from_app(cx).reduce_motion.is_active());

        cx.set_reduce_motion(true);
        assert!(MotionSettings::from_app(cx).reduce_motion.is_active());

        set_motion_pace(cx, MotionPace::Fast);
        let settings = MotionSettings::from_app(cx);
        assert_eq!(settings.pace, MotionPace::Fast);
        assert!(settings.reduce_motion.is_active());
    });
}
