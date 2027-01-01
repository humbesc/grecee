//! The per-frame facts every module reads.

use crate::motion::MotionSettings;
use crate::room::{AppWidth, Breakpoints, Room};
use crate::shell::{RegionBehavior, RegionResizer};

use super::modules::{AvailableSize, Resize};
use gpui::{Pixels, Size, px};

use super::updater::Updater;

/// What the nav module claims this frame.
///
/// Computed by [`Nav`](super::modules::Nav) and read by the side regions,
/// which must make room for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavFacts {
    /// True when the nav replaces the Left region.
    pub active: bool,
    /// Inline size claimed at the current [`AppWidth`].
    pub size: Pixels,
    /// Behavior reported for the Left region while the nav is active.
    pub behavior: RegionBehavior,
    /// True when the user can resize the nav (Wide and Spacious).
    pub flexible: bool,
    /// Smallest size the nav can shrink to.
    pub rail: Pixels,
}

impl NavFacts {
    /// No nav: the Left region is an ordinary side panel.
    pub const INACTIVE: Self = Self {
        active: false,
        size: px(0.0),
        behavior: RegionBehavior::Hidden,
        flexible: false,
        rail: px(0.0),
    };
}

impl NavFacts {
    /// The nav's contribution when computing dynamic limits for the Left region.
    pub fn available(&self) -> AvailableSize {
        if self.flexible {
            AvailableSize::flexible(self.size, self.rail)
        } else {
            AvailableSize::fixed(self.size)
        }
    }
}

/// Window-level facts for one layout pass.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// Window content size.
    pub viewport: Size<Pixels>,
    /// Breakpoints used for classification.
    pub breakpoints: Breakpoints,
    /// Width class of the whole window.
    pub app_width: AppWidth,
    /// Width class of the content area used to resolve behaviors.
    pub room: Room,
    /// Seconds since the previous frame, capped by the host.
    pub dt: f32,
    /// Motion preferences.
    pub motion: MotionSettings,
}

impl Env {
    /// Facts for `viewport` at `room`, with no elapsed time.
    pub fn new(viewport: Size<Pixels>, breakpoints: Breakpoints, room: Room) -> Self {
        Self {
            viewport,
            breakpoints,
            app_width: AppWidth::from_width(viewport.width.as_f32(), &breakpoints),
            room,
            dt: 0.0,
            motion: MotionSettings::default(),
        }
    }
}

/// A read-only snapshot of one layout pass.
///
/// Modules never read the window or the host. They read a `Frame`, so a
/// module can be tested with [`Frame::new`] and no window. The window facts
/// are reachable directly (`frame.viewport`, `frame.app_width`, `frame.room`).
pub struct Frame<'a> {
    env: Env,
    /// Shared resize state (sizes, limits, dynamic caps).
    pub resize: &'a Resize,
    /// What the nav claims this frame.
    pub nav: NavFacts,
    /// Handle modules use to reach themselves from event callbacks.
    pub updater: &'a Updater,
}

impl<'a> Frame<'a> {
    /// Builds a frame. Used by the host and by module tests.
    pub fn new(env: Env, resize: &'a Resize, nav: NavFacts, updater: &'a Updater) -> Self {
        Self {
            env,
            resize,
            nav,
            updater,
        }
    }

    /// The shared resize state.
    pub fn resizer(&self) -> &RegionResizer {
        self.resize.resizer()
    }
}

impl std::ops::Deref for Frame<'_> {
    type Target = Env;

    fn deref(&self) -> &Env {
        &self.env
    }
}
