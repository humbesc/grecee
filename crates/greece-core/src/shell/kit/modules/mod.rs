//! The opt-in parts a shell is made of.
//!
//! Each module is one file with its own small state. A shell lists the
//! modules it wants in a [`ShellSpec`](super::ShellSpec); the host drives them.

mod content;
mod floating;
mod footing;
mod nav;
pub mod resize;
pub mod sides;
mod title_bar;

pub use content::Content;
pub use floating::Floating;
pub use footing::FootingBar;
pub use nav::{NAV_EXPANDED_WIDTH, NAV_RAIL_WIDTH, Nav};
pub use resize::{AvailableSize, Resize, SIDE_REGION_MIN_SIZE};
pub use sides::Sides;
pub use title_bar::TitleBar;

use crate::bar::BarContent;
use crate::room::{AppWidth, Room};
use crate::shell::{Region, RegionGeometry, RegionOverrides, ShellGeometry};
use gpui::{AnyView, App, Edges, Pixels, Window, px};

use super::capability::{Animated, Rendered, ScreenAware, ScreenParts};
use super::frame::{Env, Frame, NavFacts};
use super::parts::Parts;
use super::updater::Updater;

/// The modules one shell owns.
///
/// `title_bar`, `content` and `resize` exist in every shell. The others are
/// `None` when the shell does not have them.
pub struct Modules {
    /// Title bar options and content.
    pub title_bar: TitleBar,
    /// The Center slot.
    pub content: Content,
    /// Shared resize state.
    pub resize: Resize,
    /// Left and Right panels.
    pub sides: Option<Sides>,
    /// Navigation built from screen metadata.
    pub nav: Option<Nav>,
    /// The bottom action row.
    pub footing: Option<FootingBar>,
    /// The slot above everything.
    pub floating: Option<Floating>,
}

impl Modules {
    /// Modules with the default title bar and an empty content slot.
    pub fn new() -> Self {
        Self {
            title_bar: TitleBar::integrated(),
            content: Content::new(),
            resize: Resize::new(),
            sides: None,
            nav: None,
            footing: None,
            floating: None,
        }
    }

    /// What the nav claims.
    fn nav_facts(&self, resize: &Resize, app_width: AppWidth) -> NavFacts {
        match &self.nav {
            Some(nav) => nav.facts(self.nav_owns_left(), app_width, resize),
            None => NavFacts::INACTIVE,
        }
    }

    fn user_left_supplied(&self) -> bool {
        self.sides.as_ref().is_some_and(Sides::user_left_supplied)
    }

    /// Replaces the content view.
    pub fn set_content(&mut self, view: AnyView) {
        self.content.set_view(view);
    }

    /// Refreshes state that depends on the app (registries, globals).
    pub fn sync(&mut self, cx: &mut App, app_width: AppWidth) {
        resize::sync_facts(self, cx);
        let user_left = self.user_left_supplied();
        if let Some(nav) = &mut self.nav {
            nav.sync(cx, user_left, app_width);
        }
        let has_left = self
            .sides
            .as_ref()
            .is_some_and(|s| s.has_panel(Region::Left));
        let has_right = self
            .sides
            .as_ref()
            .is_some_and(|s| s.has_panel(Region::Right));
        if let Some(footing) = &mut self.footing {
            footing.sync(has_left, has_right);
        }
    }

    /// Publishes the dynamic available sizes for `env.room`.
    pub fn publish_available(&mut self, env: &Env) {
        let sizes = self.available_sizes(&self.resize, env);
        for (region, size) in sizes {
            self.resize
                .resizer_mut()
                .set_available_inline_size(region, size);
        }
    }

    fn available_sizes(&self, resize: &Resize, env: &Env) -> Vec<(Region, Pixels)> {
        let updater = Updater::detached();
        let nav = self.nav_facts(resize, env.app_width);
        let frame = Frame::new(*env, resize, nav, &updater);
        match &self.sides {
            Some(sides) => sides.available_inline_sizes(&frame).to_vec(),
            None if nav.active => super::modules::Resize::available_pair(
                env.viewport.width,
                nav.available(),
                AvailableSize::fixed(px(0.0)),
            )
            .to_vec(),
            None => Vec::new(),
        }
    }

    /// Width left for the content area at `env.room`.
    pub fn content_width(&self, env: &Env) -> Pixels {
        let updater = Updater::detached();
        let nav = self.nav_facts(&self.resize, env.app_width);
        let frame = Frame::new(*env, &self.resize, nav, &updater);
        let mut inset = 0.0;
        if nav.active {
            inset += nav.size.as_f32();
        }
        if let Some(sides) = &self.sides {
            inset += sides.target_inset(&frame);
        }
        px((env.viewport.width.as_f32() - inset).max(0.0))
    }

    /// Advances per-frame state.
    pub fn advance(&mut self, env: &Env, cx: &App) {
        let nav = self.nav_facts(&self.resize, env.app_width);
        let updater = Updater::detached();
        let Modules {
            resize,
            sides,
            nav: nav_module,
            ..
        } = self;
        let frame = Frame::new(*env, resize, nav, &updater);
        if let Some(sides) = sides {
            sides.update(&frame, cx);
        }
        if let Some(nav_module) = nav_module {
            nav_module.update(&frame, cx);
        }
    }

    /// True while any module still moves.
    pub fn pending(&self) -> bool {
        self.sides.as_ref().is_some_and(Animated::pending)
            || self.nav.as_ref().is_some_and(Animated::pending)
    }

    /// Height of the footing row, or zero when it is not shown.
    pub fn footing_height(&self) -> Pixels {
        self.footing.as_ref().map_or(px(0.0), FootingBar::height)
    }

    /// Toggles a side panel, returning the new open state.
    pub fn toggle_panel(&mut self, region: Region) -> bool {
        let Modules { resize, sides, .. } = self;
        sides
            .as_mut()
            .is_some_and(|sides| sides.toggle_panel(resize.resizer_mut(), region))
    }

    /// Geometry at `env.room`, using the sizes already published.
    pub fn geometry(&self, env: &Env) -> ShellGeometry {
        self.geometry_with(&self.resize, env)
    }

    /// Geometry with the dynamic limits for `env` applied first, so it is
    /// right even before the next render.
    pub fn geometry_settled(&self, env: &Env) -> ShellGeometry {
        let mut resize = self.resize.clone();
        for (region, size) in self.available_sizes(&resize, env) {
            resize.resizer_mut().set_available_inline_size(region, size);
        }
        self.geometry_with(&resize, env)
    }

    fn geometry_with(&self, resize: &Resize, env: &Env) -> ShellGeometry {
        let updater = Updater::detached();
        let nav = self.nav_facts(resize, env.app_width);
        let frame = Frame::new(*env, resize, nav, &updater);
        let (mut regions, mut left, right) = match &self.sides {
            Some(sides) => {
                let sides = sides.geometry(&frame);
                (sides.regions, sides.left, sides.right)
            }
            None => (Vec::new(), 0.0, 0.0),
        };
        if nav.active {
            left = nav.size.as_f32();
            regions.push(RegionGeometry {
                region: Region::Left,
                behavior: nav.behavior,
                inline_size: nav.size,
            });
        }
        let content_width = px((env.viewport.width.as_f32() - left - right).max(0.0));
        ShellGeometry {
            app_width: env.app_width,
            room: Room::from_width(content_width.as_f32(), &env.breakpoints),
            content_width,
            safe_insets: Edges {
                top: px(0.0),
                right: px(right),
                bottom: self.footing_height(),
                left: px(left),
            },
            regions,
        }
    }

    /// Draws every module the shell has.
    pub fn parts(
        &mut self,
        env: &Env,
        insets: Edges<Pixels>,
        updater: &Updater,
        window: &mut Window,
        cx: &mut App,
    ) -> Parts {
        let nav = self.nav_facts(&self.resize, env.app_width);
        let Modules {
            content,
            resize,
            sides,
            nav: nav_module,
            footing,
            floating,
            ..
        } = self;
        let frame = Frame::new(*env, resize, nav, updater);
        let mut parts = Parts::new(env.room, env.app_width, insets);
        if let Some(nav_module) = nav_module {
            parts.nav = nav_module.render(&frame, window, cx);
        }
        if let Some(sides) = sides {
            content.set_center(sides.center_view());
            parts.left = sides.render_inline(Region::Left, &frame, cx);
            parts.right = sides.render_inline(Region::Right, &frame, cx);
            parts.overlays = [Region::Left, Region::Right]
                .into_iter()
                .filter_map(|region| sides.render_overlay(region, &frame, cx))
                .collect();
        }
        if let Some(footing) = footing {
            parts.footing = footing.render(&frame, window, cx);
        }
        if let (Some(floating), Some(sides)) = (floating.as_ref(), sides.as_ref()) {
            parts.floating = floating.render_from(sides, &frame);
        }
        parts.content = Some(content.render());
        parts
    }

    /// Runs `f` with a frame built from `env` and the current state.
    pub fn with_frame<R>(&self, env: &Env, f: impl FnOnce(&Frame) -> R) -> R {
        let updater = Updater::detached();
        let nav = self.nav_facts(&self.resize, env.app_width);
        f(&Frame::new(*env, &self.resize, nav, &updater))
    }

    /// True when `region` should show a drag handle in `env`.
    pub fn resize_handle_visible(&self, region: Region, env: &Env) -> bool {
        self.with_frame(env, |frame| match &self.sides {
            Some(sides) => sides.handle_visible(region, frame),
            None => {
                region == Region::Left
                    && frame.nav.active
                    && frame.nav.flexible
                    && frame.resizer().is_resizable(region)
            }
        })
    }

    /// Applies a dragged size to `region`. Returns the stored size, or `None`
    /// when the region has no effective resizable panel.
    pub fn resize_region(&mut self, region: Region, size: Pixels) -> Option<Pixels> {
        let nav_left = self.nav_owns_left();
        let Modules { resize, sides, .. } = self;
        match sides {
            Some(sides) => sides.resize_region(resize.resizer_mut(), nav_left, region, size),
            None if region == Region::Left && nav_left => {
                resize.resizer_mut().resize_region(region, size)
            }
            None => None,
        }
    }

    /// True while the nav owns the Left region.
    pub fn nav_owns_left(&self) -> bool {
        let user_left = self.user_left_supplied();
        self.nav.as_ref().is_some_and(|nav| nav.active(user_left))
    }

    /// Applies the active screen's region overrides to the modules that take them.
    pub fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut App) {
        if let Some(sides) = &mut self.sides {
            sides.apply_screen(
                ScreenParts {
                    regions: Some(overrides),
                    footing: None,
                },
                cx,
            );
        }
    }

    /// Applies the active screen's footing content to the modules that take it.
    pub fn set_footing_content(&mut self, content: BarContent, cx: &mut App) {
        if let Some(footing) = &mut self.footing {
            footing.apply_screen(
                ScreenParts {
                    regions: None,
                    footing: Some(content),
                },
                cx,
            );
        }
    }
}

impl Default for Modules {
    fn default() -> Self {
        Self::new()
    }
}
