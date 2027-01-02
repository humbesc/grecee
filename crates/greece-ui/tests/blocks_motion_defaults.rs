//! Default `Transitions` of each level (design 6.5, 9.9): who brings which
//! intents, the sober / off / reduced-motion rules, and the clamp rule.

use gpui::Role;
use greece_ui::blocks::prelude::*;
use greece_ui::motion::{MotionPace, MotionSettings, ReduceMotion};
use greece_ui::theme::{Intent, Motion, MotionTheme};

const ALL: [Intent; 8] = [
    Intent::Hover,
    Intent::Press,
    Intent::State,
    Intent::Enter,
    Intent::Exit,
    Intent::Layout,
    Intent::Content,
    Intent::Ambient,
];

fn settings(reduce: bool) -> MotionSettings {
    MotionSettings::new(
        MotionPace::default(),
        if reduce { ReduceMotion::Reduce } else { ReduceMotion::NoPreference },
    )
}

fn control() -> ControlData {
    ControlData::new("t", Role::Button)
}

fn of(control: &ControlData) -> Transitions {
    control.frame.transitions.clone()
}

fn sets() -> Vec<(&'static str, Transitions)> {
    vec![
        ("press", of(&PressData::new(control()).control)),
        ("chosen", of(&ChosenData::new(control()).press.control)),
        ("row", of(&RowData::new(control(), "row").press.control)),
        ("field", of(&FieldData::new(control()).control)),
    ]
}

#[test]
fn each_level_brings_its_intents() {
    assert!(of(&control()).is_empty(), "a bare Control brings none");
    let [press, chosen, row, field] = <[_; 4]>::try_from(sets()).unwrap();
    for (name, t) in [&press, &chosen, &row] {
        assert!(t.has(Intent::Hover) && t.has(Intent::Press), "{name}");
    }
    assert!(!press.1.has(Intent::State));
    assert!(chosen.1.has(Intent::State) && row.1.has(Intent::State));
    assert!(field.1.has(Intent::Hover) && field.1.has(Intent::State) && !field.1.has(Intent::Press));
}

#[test]
fn sober_uses_curves_only() {
    let sober = MotionTheme::sober();
    for (name, t) in sets() {
        for intent in ALL {
            let motion = t.resolve(intent, &sober, &settings(false));
            assert!(!matches!(motion, Some(Motion::Spring(_))), "{name} {intent:?}");
        }
    }
}

#[test]
fn off_theme_and_reduced_motion_resolve_nothing() {
    for (name, t) in sets() {
        for intent in ALL {
            assert_eq!(t.resolve(intent, &MotionTheme::off(), &settings(false)), None, "{name} {intent:?} off");
            assert_eq!(t.resolve(intent, &MotionTheme::standard(), &settings(true)), None, "{name} {intent:?} reduced");
        }
    }
}

#[test]
fn clamp_follows_the_properties() {
    // Channel clamp is `!props.any(may_overshoot)`: fill, border, text and scale stay in 0..=1.
    for (name, t) in sets() {
        for tr in t.iter() {
            let may = tr.props.iter().any(|p| p.may_overshoot());
            assert_eq!(may, tr.intent == Intent::State && name != "field", "{name} {:?}", tr.intent);
        }
    }
}

#[test]
fn still_and_transition_builders_reach_the_frame() {
    let data = PressData::new(control());
    let mut t = of(&data.control);
    t.still();
    assert_eq!(t.resolve(Intent::Hover, &MotionTheme::standard(), &settings(false)), None);
}
