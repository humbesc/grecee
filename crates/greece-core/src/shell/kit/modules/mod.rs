//! The opt-in parts a shell is made of.
//!
//! Each module is one file with its own small state. A shell lists the
//! modules it wants in a [`ShellSpec`](super::ShellSpec); the host drives them.

mod content;
mod title_bar;

pub use content::Content;
pub use title_bar::TitleBar;

use crate::bar::BarContent;
use crate::room::Room;
use crate::shell::{RegionOverrides, RegionResizer, ShellGeometry};
use gpui::{AnyView, App, Edges, Pixels, Window, px};

use super::frame::{Env, Frame, NavFacts};
use super::parts::Parts;
use super::updater::Updater;

/// The modules one shell owns.
pub struct Modules {
    /// Title bar options and content. Every shell has one.
    pub title_bar: TitleBar,
    /// The Center slot. Every shell has one.
    pub content: Content,
    /// Shared resize state.
    pub resizer: RegionResizer,
}

impl Modules {
    /// Modules with the default title bar and an empty content slot.
    pub fn new() -> Self {
        Self {
            title_bar: TitleBar::integrated(),
            content: Content::new(),
            resizer: RegionResizer::new(),
        }
    }

    /// Replaces the content view.
    pub fn set_content(&mut self, view: AnyView) {
        self.content.set_view(view);
    }

    /// Refreshes state that depends on the app (registries, globals).
    pub fn sync(&mut self, _cx: &App, _app_width: crate::room::AppWidth) {}

    /// Publishes the dynamic available sizes for `env.room`.
    pub fn publish_available(&mut self, _env: &Env) {}

    /// Width left for the content area at `env.room`.
    pub fn content_width(&self, env: &Env) -> Pixels {
        env.viewport.width
    }

    /// Advances per-frame state.
    pub fn advance(&mut self, _env: &Env, _cx: &App) {}

    /// True while any module still moves.
    pub fn pending(&self) -> bool {
        false
    }

    /// Height of the footing row, or zero when it is not shown.
    pub fn footing_height(&self) -> Pixels {
        px(0.0)
    }

    /// Geometry at `env.room`, using the sizes already published.
    pub fn geometry(&self, env: &Env) -> ShellGeometry {
        ShellGeometry {
            app_width: env.app_width,
            room: Room::from_width(env.viewport.width.as_f32(), &env.breakpoints),
            content_width: env.viewport.width,
            safe_insets: Edges {
                top: px(0.0),
                right: px(0.0),
                bottom: self.footing_height(),
                left: px(0.0),
            },
            regions: Vec::new(),
        }
    }

    /// Geometry with the dynamic limits for `env` applied first, so it is
    /// right even before the next render.
    pub fn geometry_settled(&self, env: &Env) -> ShellGeometry {
        self.geometry(env)
    }

    /// Draws every module the shell has.
    pub fn parts(
        &mut self,
        env: &Env,
        insets: Edges<Pixels>,
        updater: &Updater,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Parts {
        let _frame = Frame::new(*env, &self.resizer, NavFacts::INACTIVE, updater);
        let mut parts = Parts::new(env.room, env.app_width, insets);
        parts.content = Some(self.content.render());
        parts
    }

    /// Applies the active screen's region overrides to the modules that take them.
    pub fn set_region_overrides(&mut self, _overrides: RegionOverrides) {}

    /// Applies the active screen's footing content to the modules that take it.
    pub fn set_footing_content(&mut self, _content: BarContent) {}
}

impl Default for Modules {
    fn default() -> Self {
        Self::new()
    }
}
