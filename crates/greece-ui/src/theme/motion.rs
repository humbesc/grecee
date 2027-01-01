//! `MotionTheme`: motion by intent, per theme (design 6.3).
//!
//! Single responsibility: the data a theme carries about how things move.
//! Nothing reads it yet; the engine that resolves it arrives with the
//! `Channel` work.

use crate::motion::CubicBezier;

/// Why something moves. One theme entry per intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intent {
    /// Pointer enters or leaves.
    Hover,
    /// Pressed.
    Press,
    /// A state flips (checked, selected).
    State,
    /// A surface or view appears.
    Enter,
    /// A surface or view leaves.
    Exit,
    /// Size or position changes.
    Layout,
    /// Content is swapped.
    Content,
    /// A busy loop (spinner, skeleton).
    Ambient,
}

/// Easing curve of a [`Motion::Curve`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    /// Constant speed.
    Linear,
    /// Fast start, soft end.
    OutCubic,
    /// Soft start and end.
    InOutCubic,
    /// Very fast start, long tail.
    OutExpo,
    /// Custom curve.
    Bezier(CubicBezier),
}

/// Stiffness and damping of a spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringSpec {
    /// Same numbers as `Springs::snappy`.
    pub const SNAPPY: Self = Self { stiffness: 400.0, damping: 34.0 };
    /// Same numbers as `Springs::gentle`.
    pub const GENTLE: Self = Self { stiffness: 120.0, damping: 21.9 };
}

/// Shape of a loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopShape {
    /// Fades in and out (Skeleton).
    Pulse,
    /// One turn per period (Spinner).
    Spin,
}

/// One repeating loop. It redraws at most once per `redraw_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopSpec {
    pub period_ms: u32,
    pub shape: LoopShape,
    pub redraw_ms: u32,
}

/// One way of moving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Lands at once.
    Off,
    /// Easing curve over `ms`.
    Curve { ms: u32, ease: Ease },
    /// Settles by physics; has no duration.
    Spring(SpringSpec),
    /// Repeats while something is busy.
    Loop(LoopSpec),
}

/// Extra effects a theme may switch off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub press_scale: bool,
    pub enter_translate: bool,
    pub layout: bool,
    pub ambient: bool,
}

/// Motion by intent, per theme.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionTheme {
    /// Master switch. False means everything lands at once.
    pub enabled: bool,
    pub hover: Motion,
    pub press: Motion,
    pub state: Motion,
    pub enter: Motion,
    pub exit: Motion,
    pub layout: Motion,
    pub content: Motion,
    pub ambient: Motion,
    pub effects: Effects,
}

const fn curve(ms: u32, ease: Ease) -> Motion {
    Motion::Curve { ms, ease }
}

impl MotionTheme {
    /// Today's numbers: 120/90/180/140 ms curves, springs for state, layout
    /// and content, the Skeleton loop for ambient.
    pub fn standard() -> Self {
        Self {
            enabled: true,
            hover: curve(120, Ease::OutCubic),
            press: curve(90, Ease::OutCubic),
            state: Motion::Spring(SpringSpec::SNAPPY),
            enter: curve(180, Ease::OutCubic),
            exit: curve(140, Ease::OutCubic),
            layout: Motion::Spring(SpringSpec::GENTLE),
            content: Motion::Spring(SpringSpec::GENTLE),
            ambient: Motion::Loop(LoopSpec { period_ms: 1400, shape: LoopShape::Pulse, redraw_ms: 50 }),
            effects: Effects { press_scale: true, enter_translate: true, layout: true, ambient: true },
        }
    }

    /// Curves only (D16): no spring, shorter times, no press scale, no
    /// enter translate, no ambient loop.
    pub fn sober() -> Self {
        Self {
            enabled: true,
            hover: curve(80, Ease::OutCubic),
            press: curve(60, Ease::OutCubic),
            state: curve(100, Ease::OutCubic),
            enter: curve(120, Ease::OutCubic),
            exit: curve(90, Ease::OutCubic),
            layout: curve(120, Ease::OutCubic),
            content: curve(120, Ease::OutCubic),
            ambient: Motion::Off,
            effects: Effects { press_scale: false, enter_translate: false, layout: true, ambient: false },
        }
    }

    /// Everything lands at once.
    pub fn off() -> Self {
        Self { enabled: false, ..Self::standard() }
    }

    /// The motion of one intent, as the theme states it (before reduced
    /// motion and caller overrides).
    pub fn get(&self, intent: Intent) -> Motion {
        match intent {
            Intent::Hover => self.hover,
            Intent::Press => self.press,
            Intent::State => self.state,
            Intent::Enter => self.enter,
            Intent::Exit => self.exit,
            Intent::Layout => self.layout,
            Intent::Content => self.content,
            Intent::Ambient => self.ambient,
        }
    }
}

impl Default for MotionTheme {
    fn default() -> Self {
        Self::standard()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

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

    #[test]
    fn standard_keeps_todays_numbers() {
        let m = MotionTheme::standard();
        assert_eq!(m.get(Intent::Hover), curve(120, Ease::OutCubic));
        assert_eq!(m.get(Intent::Press), curve(90, Ease::OutCubic));
        assert_eq!(m.get(Intent::Enter), curve(180, Ease::OutCubic));
        assert_eq!(m.get(Intent::Exit), curve(140, Ease::OutCubic));
        assert_eq!(m.get(Intent::State), Motion::Spring(SpringSpec::SNAPPY));
        assert_eq!(m.get(Intent::Layout), Motion::Spring(SpringSpec::GENTLE));
        assert!(matches!(m.get(Intent::Ambient), Motion::Loop(l) if l.period_ms == 1400 && l.redraw_ms == 50));
        assert!(m.enabled);
    }

    #[test]
    fn sober_has_no_spring_or_loop() {
        let m = MotionTheme::sober();
        for i in ALL {
            assert!(matches!(m.get(i), Motion::Curve { .. } | Motion::Off), "{i:?}");
        }
        assert_eq!(m.get(Intent::Ambient), Motion::Off);
        assert!(!m.effects.press_scale && !m.effects.enter_translate && !m.effects.ambient);
    }

    #[test]
    fn off_is_disabled() {
        assert!(!MotionTheme::off().enabled);
    }

    #[test]
    fn theme_equality_sees_new_fields() {
        let a = Theme::light();
        assert_eq!(a, Theme::light());
        let mut b = Theme::light();
        b.motion = MotionTheme::sober();
        assert_ne!(a, b);
        let mut c = Theme::light();
        c.border_hover = gpui::red();
        assert_ne!(a, c);
    }

    #[test]
    fn border_hover_defaults_to_old_focus_color() {
        for t in [Theme::light(), Theme::dark()] {
            assert_eq!(t.border_hover, t.border_focused);
        }
    }
}
