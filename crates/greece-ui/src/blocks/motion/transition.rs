//! Motion block `transition`: which intents a level animates, on which
//! properties, and the precedence that decides the motion (design 6.3, 6.4).

use crate::motion::MotionSettings;
use crate::theme::{Intent, LoopSpec, Motion, MotionTheme};

/// What moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Fill,
    Border,
    Text,
    Opacity,
    Scale,
    Translate,
    Size,
}

impl Prop {
    /// Only a thumb or a size may pass its rest point (D16).
    pub fn may_overshoot(self) -> bool {
        matches!(self, Prop::Translate | Prop::Size)
    }
}

/// One intent, the properties it drives and an optional caller motion.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub intent: Intent,
    pub props: &'static [Prop],
    /// `None`: the theme decides.
    pub motion: Option<Motion>,
}

/// The set a component carries. Empty means no motion (`none()`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transitions(Vec<Transition>);

const COLORS: &[Prop] = &[Prop::Fill, Prop::Border, Prop::Text];
const PRESS: &[Prop] = &[Prop::Fill, Prop::Scale];
const BORDER: &[Prop] = &[Prop::Border];
const STATE: &[Prop] = &[Prop::Fill, Prop::Border, Prop::Translate];
const ENTER: &[Prop] = &[Prop::Opacity, Prop::Scale, Prop::Translate];
const EXIT: &[Prop] = &[Prop::Opacity];
const AMBIENT: &[Prop] = &[Prop::Opacity];

fn entry(intent: Intent, props: &'static [Prop]) -> Transition {
    Transition { intent, props, motion: None }
}

impl Transitions {
    /// No motion. The default of a bare Frame, Container or Control.
    pub fn none() -> Self {
        Self(Vec::new())
    }

    /// Hover on fill, border and text, press on fill and scale.
    pub fn pressable() -> Self {
        Self(vec![entry(Intent::Hover, COLORS), entry(Intent::Press, PRESS)])
    }

    /// `pressable` plus the State channel.
    pub fn chosen() -> Self {
        let mut t = Self::pressable();
        t.0.push(entry(Intent::State, STATE));
        t
    }

    /// A field box: hover and state on the border.
    pub fn field() -> Self {
        Self(vec![entry(Intent::Hover, BORDER), entry(Intent::State, BORDER)])
    }

    /// Enter and exit of an overlay.
    pub fn overlay() -> Self {
        Self(vec![entry(Intent::Enter, ENTER), entry(Intent::Exit, EXIT)])
    }

    /// An ambient loop. The loop spec is the component's; the theme's `redraw_ms` wins.
    pub fn ambient(spec: LoopSpec) -> Self {
        Self(vec![Transition { intent: Intent::Ambient, props: AMBIENT, motion: Some(Motion::Loop(spec)) }])
    }

    /// Sets the motion of one intent. Adds the intent when it is missing.
    pub fn set(&mut self, intent: Intent, motion: Motion) {
        match self.0.iter_mut().find(|t| t.intent == intent) {
            Some(t) => t.motion = Some(motion),
            None => self.0.push(Transition { intent, props: COLORS, motion: Some(motion) }),
        }
    }

    /// Turns every intent in the set off.
    pub fn still(&mut self) {
        for t in &mut self.0 {
            t.motion = Some(Motion::Off);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn has(&self, intent: Intent) -> bool {
        self.0.iter().any(|t| t.intent == intent)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Transition> {
        self.0.iter()
    }

    /// The motion an intent really gets (design 6.3 precedence), `None` when it must land at once.
    ///
    /// Highest first: user reduced motion; theme off or the theme's `Off`; the component's own
    /// motion (`Off` there turns the intent off); the theme's spec. A caller cannot force motion
    /// on a theme or user that turned it off.
    pub fn resolve(&self, intent: Intent, theme: &MotionTheme, settings: &MotionSettings) -> Option<Motion> {
        let entry = self.0.iter().find(|t| t.intent == intent)?;
        if settings.reduce_motion.is_active() || !theme.enabled || theme.get(intent) == Motion::Off {
            return None;
        }
        match entry.motion.unwrap_or_else(|| theme.get(intent)) {
            Motion::Off => None,
            motion => Some(motion),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{MotionPace, ReduceMotion};
    use crate::theme::Ease;

    const SLOW: Motion = Motion::Curve { ms: 400, ease: Ease::Linear };

    fn settings(reduce: bool) -> MotionSettings {
        MotionSettings::new(MotionPace::default(), if reduce { ReduceMotion::Reduce } else { ReduceMotion::NoPreference })
    }

    #[test]
    fn none_is_empty_and_resolves_nothing() {
        let t = Transitions::none();
        assert!(t.is_empty());
        assert_eq!(t.resolve(Intent::Hover, &MotionTheme::standard(), &settings(false)), None);
    }

    #[test]
    fn theme_spec_is_used_by_default() {
        let theme = MotionTheme::standard();
        let t = Transitions::pressable();
        assert_eq!(t.resolve(Intent::Hover, &theme, &settings(false)), Some(theme.hover));
        assert_eq!(t.resolve(Intent::State, &theme, &settings(false)), None, "intent not in the set");
    }

    #[test]
    fn precedence_reduce_then_theme_then_component() {
        let mut t = Transitions::pressable();
        t.set(Intent::Hover, SLOW);
        let standard = MotionTheme::standard();
        assert_eq!(t.resolve(Intent::Hover, &standard, &settings(false)), Some(SLOW));
        assert_eq!(t.resolve(Intent::Hover, &standard, &settings(true)), None, "1: reduced motion wins");
        assert_eq!(t.resolve(Intent::Hover, &MotionTheme::off(), &settings(false)), None, "2: theme off wins");
        let mut theme = MotionTheme::standard();
        theme.hover = Motion::Off;
        assert_eq!(t.resolve(Intent::Hover, &theme, &settings(false)), None, "2: theme Off wins");
        t.set(Intent::Hover, Motion::Off);
        assert_eq!(t.resolve(Intent::Hover, &standard, &settings(false)), None, "3: component Off");
    }

    #[test]
    fn still_turns_every_intent_off() {
        let mut t = Transitions::chosen();
        t.still();
        for i in [Intent::Hover, Intent::Press, Intent::State] {
            assert_eq!(t.resolve(i, &MotionTheme::standard(), &settings(false)), None);
        }
    }

    #[test]
    fn only_translate_and_size_overshoot() {
        assert!(Prop::Translate.may_overshoot() && Prop::Size.may_overshoot());
        assert!(!Prop::Fill.may_overshoot() && !Prop::Scale.may_overshoot());
    }
}
