//! The builder a shell author writes.

use crate::room::Breakpoints;
use crate::shell::ShellId;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use super::host::{ShellHost, ShellLayout};
use super::modules::{Content, Floating, FootingBar, Modules, Nav, Sides, TitleBar};
use super::parts::{Parts, ShellCx};

type ComposeFn = Box<dyn FnMut(&mut Parts, &mut ShellCx) -> AnyElement>;

/// The layout of a [`ShellSpec`]: a custom `compose`, or the standard frame.
pub struct SpecLayout {
    compose: Option<ComposeFn>,
}

impl ShellLayout for SpecLayout {
    fn compose(&mut self, parts: &mut Parts, cx: &mut ShellCx) -> AnyElement {
        match &mut self.compose {
            Some(compose) => compose(parts, cx),
            None => standard_frame(parts),
        }
    }
}

/// The standard arrangement: a row of `[nav or left] [content] [right]`,
/// then the footing, with side overlays and the floating region on top.
pub fn standard_frame(parts: &mut Parts) -> AnyElement {
    let mut middle = div().flex().flex_row().flex_1().min_w_0();
    if let Some(nav) = parts.nav() {
        middle = middle.child(nav);
    } else if let Some(left) = parts.left() {
        middle = middle.child(left);
    }
    middle = middle.child(parts.content());
    if let Some(right) = parts.right() {
        middle = middle.child(right);
    }
    for overlay in parts.overlays() {
        middle = middle.child(overlay);
    }

    let mut root = div().flex().flex_col().size_full().overflow_hidden();
    root = root.child(middle);
    if let Some(footing) = parts.footing() {
        root = root.child(footing);
    }
    if let Some(floating) = parts.floating() {
        root = root.child(floating);
    }
    root.into_any_element()
}

/// Which modules a shell has and how they are arranged.
///
/// ```ignore
/// ShellSpec::new("Centered")
///     .title_bar(TitleBar::controls_only())
///     .content(Content::new().scroll(true))
///     .compose(|parts, _cx| div().size_full().child(parts.content()).into_any_element())
/// ```
pub struct ShellSpec {
    id: ShellId,
    modules: Modules,
    breakpoints: Option<Breakpoints>,
    compose: Option<ComposeFn>,
}

impl ShellSpec {
    /// Starts a shell named `id` with the default title bar and content.
    pub fn new(id: impl Into<ShellId>) -> Self {
        Self {
            id: id.into(),
            modules: Modules::new(),
            breakpoints: None,
            compose: None,
        }
    }

    /// Sets the title bar module.
    pub fn title_bar(mut self, module: TitleBar) -> Self {
        self.modules.title_bar = module;
        self
    }

    /// Adds the footing module.
    pub fn footing(mut self, module: FootingBar) -> Self {
        self.modules.footing = Some(module);
        self
    }

    /// Adds the floating module.
    pub fn floating(mut self, module: Floating) -> Self {
        self.modules.floating = Some(module);
        self
    }

    /// Adds the navigation module.
    pub fn nav(mut self, module: Nav) -> Self {
        self.modules.nav = Some(module);
        self
    }

    /// Adds the side panels module.
    pub fn sides(mut self, module: Sides) -> Self {
        self.modules.sides = Some(module);
        self
    }

    /// Replaces the shared resize state.
    pub fn resize(mut self, module: super::modules::Resize) -> Self {
        self.modules.resize = module;
        self
    }

    /// Sets the content module.
    pub fn content(mut self, module: Content) -> Self {
        self.modules.content = module;
        self
    }

    /// Sets breakpoints used to classify the window and the content area.
    pub fn breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = Some(breakpoints);
        self
    }

    /// Arranges the parts yourself. Without it the standard frame is used.
    pub fn compose(
        mut self,
        compose: impl FnMut(&mut Parts, &mut ShellCx) -> AnyElement + 'static,
    ) -> Self {
        self.compose = Some(Box::new(compose));
        self
    }

    /// The modules chosen so far, for presets that adjust them.
    pub fn modules_mut(&mut self) -> &mut Modules {
        &mut self.modules
    }

    /// Builds the shell. Register it with `App::shell`.
    pub fn build(self) -> ShellHost<SpecLayout> {
        let host = ShellHost::from_parts(
            self.id,
            self.modules,
            SpecLayout {
                compose: self.compose,
            },
        );
        match self.breakpoints {
            Some(breakpoints) => host.with_breakpoints(breakpoints),
            None => host,
        }
    }

    /// Builds the shell with a hand-written [`ShellLayout`].
    pub fn build_with<L: ShellLayout>(self, layout: L) -> ShellHost<L> {
        let host = ShellHost::from_parts(self.id, self.modules, layout);
        match self.breakpoints {
            Some(breakpoints) => host.with_breakpoints(breakpoints),
            None => host,
        }
    }
}
