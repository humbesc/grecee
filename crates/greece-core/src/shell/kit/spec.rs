//! The builder a shell author writes.

use crate::room::Breakpoints;
use crate::shell::ShellId;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};
use greece_ui::blocks::shrink_cell;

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
    let mut middle = shrink_cell().flex().flex_row().min_h_0();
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

    /// Arranges `parts` the way the built shell would, without building it.
    ///
    /// Used by previews and tests to see a layout with stand-in parts.
    pub fn arrange(&mut self, parts: &mut Parts, cx: &mut ShellCx) -> AnyElement {
        match &mut self.compose {
            Some(compose) => compose(parts, cx),
            None => standard_frame(parts),
        }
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
            Some(breakpoints) => host.breakpoints(breakpoints),
            None => host,
        }
    }

    /// Builds the shell with a hand-written [`ShellLayout`].
    pub fn build_with<L: ShellLayout>(self, layout: L) -> ShellHost<L> {
        let host = ShellHost::from_parts(self.id, self.modules, layout);
        match self.breakpoints {
            Some(breakpoints) => host.breakpoints(breakpoints),
            None => host,
        }
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    use crate::room::{AppWidth, Room};
    use crate::shell::kit::modules::Content;
    use gpui::{
        AppContext as _, Context, Edges, InteractiveElement as _, IntoElement, Render,
        ScrollHandle, Styled, TestAppContext, VisualTestContext, Window, px,
    };

    struct Tall(f32);

    impl Render for Tall {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .debug_selector(|| "tall".into())
                .w_full()
                .h(px(self.0))
        }
    }

    struct Frame(gpui::AnyView);

    impl Render for Frame {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let mut parts = Parts::new(Room::Wide, AppWidth::Wide, Edges::default());
            let mut content = Content::new().scroll(true);
            content.set_view(self.0.clone());
            parts.content = Some(content.render());
            parts.footing = Some(
                div()
                    .debug_selector(|| "foot".into())
                    .h(px(30.0))
                    .into_any_element(),
            );
            div()
                .w(px(400.0))
                .h(px(300.0))
                .child(standard_frame(&mut parts))
        }
    }

    fn footing_bottom(content_height: f32) -> (f32, f32) {
        let mut cx = TestAppContext::single();
        let view = cx.update(|cx| cx.new(|_| Tall(content_height)).into());
        let window = cx.add_window(|_, _| Frame(view));
        let mut vcx = VisualTestContext::from_window(window.into(), &cx);
        for _ in 0..2 {
            vcx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            });
        }
        let foot = vcx.debug_bounds("foot").expect("footing laid out");
        let tall = vcx.debug_bounds("tall").expect("content laid out");
        assert!(tall.size.width > px(0.0) && tall.size.height > px(0.0));
        let _ = ScrollHandle::new();
        (foot.bottom().as_f32(), foot.top().as_f32())
    }

    #[test]
    fn long_content_keeps_the_footing_in_the_window() {
        assert_eq!(footing_bottom(5000.0).0, 300.0);
    }

    #[test]
    fn short_content_keeps_the_footing_in_the_window() {
        assert_eq!(footing_bottom(50.0).0, 300.0);
    }
}
