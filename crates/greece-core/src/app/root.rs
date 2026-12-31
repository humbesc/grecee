//! The window root entity, screen lifecycle, and shell composition.

use crate::io::Io;
use crate::overlay::{AnyOverlay, Overlays};
use crate::routing::{self, AnyRoute, RouteKey, Router};
use crate::screen::{ScreenBars, ScreenLifecycle};
use crate::shell::{RegionOverrides, ShellId, TitleBarOptions};
use crate::store::{self};
use crate::toast::{self, ToastStack};
use gpui::{
    AnyView, App as GpuiApp, Context, CursorStyle, Decorations, Entity, EntityId, Global, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Render, ResizeEdge,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Window, WindowButton,
    WindowControlArea, WindowControls, div, px, rgb,
};
use greece_ui::{Container, ThemeContextExt};
use std::any::TypeId;
use std::collections::HashMap;

use super::{AnyShell, InitialRoute, RegisteredScreen};

/// Fallback height for Greece's client-side title bar.
pub(super) const DEFAULT_CLIENT_TITLE_BAR_HEIGHT: Pixels = px(32.0);
const TITLE_BAR_CONTROL_WIDTH: Pixels = px(42.0);
const RESIZE_EDGE_SIZE: Pixels = px(6.0);
const RESIZE_CORNER_SIZE: Pixels = px(12.0);

const CLIENT_RESIZE_EDGES: [ResizeEdge; 8] = [
    ResizeEdge::Top,
    ResizeEdge::TopRight,
    ResizeEdge::Right,
    ResizeEdge::BottomRight,
    ResizeEdge::Bottom,
    ResizeEdge::BottomLeft,
    ResizeEdge::Left,
    ResizeEdge::TopLeft,
];

pub(super) fn client_title_bar_visible(decorations: Decorations, options: TitleBarOptions) -> bool {
    matches!(decorations, Decorations::Client { .. }) && !options.hide && !options.controls_only
}

pub(super) fn client_title_bar_height(options: TitleBarOptions) -> Pixels {
    options
        .height
        .unwrap_or(DEFAULT_CLIENT_TITLE_BAR_HEIGHT)
        .max(px(0.0))
}

pub(super) fn client_resize_edges(decorations: Decorations) -> impl Iterator<Item = ResizeEdge> {
    CLIENT_RESIZE_EDGES
        .into_iter()
        .filter(move |edge| resize_edge_enabled(decorations, *edge))
}

fn resize_edge_enabled(decorations: Decorations, edge: ResizeEdge) -> bool {
    let Decorations::Client { tiling } = decorations else {
        return false;
    };

    match edge {
        ResizeEdge::Top => !tiling.top,
        ResizeEdge::TopRight => !tiling.top && !tiling.right,
        ResizeEdge::Right => !tiling.right,
        ResizeEdge::BottomRight => !tiling.bottom && !tiling.right,
        ResizeEdge::Bottom => !tiling.bottom,
        ResizeEdge::BottomLeft => !tiling.bottom && !tiling.left,
        ResizeEdge::Left => !tiling.left,
        ResizeEdge::TopLeft => !tiling.top && !tiling.left,
    }
}

fn resize_cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

fn resize_edge_name(edge: ResizeEdge) -> &'static str {
    match edge {
        ResizeEdge::Top => "top",
        ResizeEdge::TopRight => "top-right",
        ResizeEdge::Right => "right",
        ResizeEdge::BottomRight => "bottom-right",
        ResizeEdge::Bottom => "bottom",
        ResizeEdge::BottomLeft => "bottom-left",
        ResizeEdge::Left => "left",
        ResizeEdge::TopLeft => "top-left",
    }
}

fn resize_corner_inset(decorations: Decorations, corner: ResizeEdge) -> Pixels {
    if resize_edge_enabled(decorations, corner) {
        RESIZE_CORNER_SIZE
    } else {
        px(0.0)
    }
}

fn client_resize_hit_area(
    edge: ResizeEdge,
    decorations: Decorations,
    title_bar_height: Pixels,
) -> impl IntoElement {
    let top_left = resize_corner_inset(decorations, ResizeEdge::TopLeft);
    let top_right = resize_corner_inset(decorations, ResizeEdge::TopRight);
    let bottom_left = resize_corner_inset(decorations, ResizeEdge::BottomLeft);
    let bottom_right = resize_corner_inset(decorations, ResizeEdge::BottomRight);
    let name = resize_edge_name(edge);

    let mut area = div()
        .id(SharedString::from(format!("greece-resize-{name}")))
        .debug_selector(|| format!("greece-resize-{name}"))
        .absolute()
        .cursor(resize_cursor(edge))
        .occlude()
        .on_mouse_move(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.start_window_resize(edge);
        });

    match edge {
        ResizeEdge::TopLeft => {
            area = area.top(title_bar_height).left_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Top => {
            area = area
                .top(title_bar_height)
                .left(top_left)
                .right(top_right)
                .h(RESIZE_EDGE_SIZE);
        }
        ResizeEdge::TopRight => {
            area = area
                .top(title_bar_height)
                .right_0()
                .size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Right => {
            area = area
                .right_0()
                .top(title_bar_height + top_right)
                .bottom(bottom_right)
                .w(RESIZE_EDGE_SIZE);
        }
        ResizeEdge::BottomRight => {
            area = area.bottom_0().right_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Bottom => {
            area = area
                .bottom_0()
                .left(bottom_left)
                .right(bottom_right)
                .h(RESIZE_EDGE_SIZE);
        }
        ResizeEdge::BottomLeft => {
            area = area.bottom_0().left_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Left => {
            area = area
                .left_0()
                .top(title_bar_height + top_left)
                .bottom(bottom_left)
                .w(RESIZE_EDGE_SIZE);
        }
    }

    area
}

pub(super) fn window_control_available(button: WindowButton, controls: WindowControls) -> bool {
    match button {
        WindowButton::Minimize => controls.minimize,
        WindowButton::Maximize => controls.maximize,
        WindowButton::Close => true,
    }
}

fn window_button(
    button: WindowButton,
    fg: Hsla,
    hover_bg: Hsla,
    active_bg: Hsla,
    cx: &GpuiApp,
) -> impl IntoElement {
    let label = match button {
        WindowButton::Minimize => "\u{2013}",
        WindowButton::Maximize => "\u{25a1}",
        WindowButton::Close => "\u{00d7}",
    };
    let control_area = match button {
        WindowButton::Minimize => WindowControlArea::Min,
        WindowButton::Maximize => WindowControlArea::Max,
        WindowButton::Close => WindowControlArea::Close,
    };

    div()
        .id(button.id())
        .debug_selector(|| format!("greece-titlebar-{}", button.id()))
        .w(TITLE_BAR_CONTROL_WIDTH)
        .h_full()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .text_size(px(cx.theme().metrics.font_size_md))
        .text_color(fg)
        .cursor_pointer()
        .hover(|style| style.bg(hover_bg))
        .active(|style| style.bg(active_bg))
        .window_control_area(control_area)
        .on_click(move |_, window, _| match button {
            WindowButton::Minimize => window.minimize_window(),
            WindowButton::Maximize => window.zoom_window(),
            WindowButton::Close => window.remove_window(),
        })
        .child(label)
}

pub(super) fn available_window_buttons(
    controls: WindowControls,
) -> impl Iterator<Item = WindowButton> {
    [
        WindowButton::Minimize,
        WindowButton::Maximize,
        WindowButton::Close,
    ]
    .into_iter()
    .filter(move |button| window_control_available(*button, controls))
}

fn window_controls_row(
    controls: WindowControls,
    fg: Hsla,
    hover_bg: Hsla,
    active_bg: Hsla,
    cx: &GpuiApp,
) -> impl IntoElement {
    let mut buttons = Container::row().flex_none().h_full();

    for button in available_window_buttons(controls) {
        buttons = buttons.child(window_button(button, fg, hover_bg, active_bg, cx));
    }
    buttons
}

fn controls_only_overlay(
    options: TitleBarOptions,
    controls: WindowControls,
    cx: &GpuiApp,
) -> impl IntoElement {
    let theme = cx.theme();
    let width = TITLE_BAR_CONTROL_WIDTH * available_window_buttons(controls).count();

    div()
        .debug_selector(|| "greece-controls-only".to_string())
        .absolute()
        .top_0()
        .right_0()
        .w(width)
        .h(client_title_bar_height(options))
        .flex()
        .flex_row()
        .items_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(window_controls_row(
            controls,
            theme.text_primary,
            theme.surface_hover,
            theme.surface_active,
            cx,
        ))
}

fn client_title_bar(
    title: SharedString,
    custom: Option<AnyView>,
    options: TitleBarOptions,
    controls: WindowControls,
    cx: &GpuiApp,
) -> impl IntoElement {
    let theme = cx.theme();
    let drag_region = div()
        .id("greece-titlebar-drag")
        .debug_selector(|| "greece-titlebar-drag".to_string())
        .flex_1()
        .h_full()
        .flex()
        .items_center()
        .overflow_hidden()
        .px(theme.metrics.spacing_px(3))
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            window.start_window_move();
        })
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.titlebar_double_click();
            }
        })
        .child(title);

    let mut bar = Container::row()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(client_title_bar_height(options))
        .items_center()
        .bg(theme.surface)
        .border_b(px(theme.metrics.border_width))
        .border_color(theme.border)
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_primary)
        .child(drag_region);

    if let Some(custom_view) = custom {
        bar = bar.child(
            div()
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    Container::row()
                        .h_full()
                        .items_center()
                        .gap(theme.metrics.spacing_px(1))
                        .px(theme.metrics.spacing_px(1))
                        .child(custom_view),
                ),
        )
    }

    if !options.integrated_controls {
        bar = bar.child(window_controls_row(
            controls,
            theme.text_primary,
            theme.surface_hover,
            theme.surface_active,
            cx,
        ));
    }

    bar
}

/// Global handle to the application's [`Root`] entity.
#[derive(Clone)]
pub struct RootHandle {
    root: Entity<Root>,
}

impl RootHandle {
    /// Wraps a root entity.
    pub fn new(root: Entity<Root>) -> Self {
        Self { root }
    }

    /// Returns a clone of the root entity.
    pub fn entity(&self) -> Entity<Root> {
        self.root.clone()
    }
}

impl Global for RootHandle {}

/// The single render root owned by the application window.
///
/// `Root` owns the shell map, the lazily-created screens, and the router
/// subscription that drives screen transitions.
pub struct Root {
    pub(super) router: Entity<Router>,
    pub(super) shells: HashMap<ShellId, Box<dyn AnyShell>>,
    pub(super) shell_order: Vec<ShellId>,
    pub(super) active_shell: ShellId,
    pub(super) screens: HashMap<RouteKey, Option<AnyView>>,
    pub(super) lifecycle: HashMap<RouteKey, Box<dyn ScreenLifecycle>>,
    /// Region overrides cached when each screen is first created.
    pub(super) region_overrides: HashMap<RouteKey, RegionOverrides>,
    /// Top/Bottom bar content cached when each screen is first created.
    pub(super) screen_bars: HashMap<RouteKey, ScreenBars>,
    pub(super) registrations: HashMap<RouteKey, RegisteredScreen>,
    pub(super) screen_types: HashMap<TypeId, RouteKey>,
    pub(super) active_screen: Option<RouteKey>,
    pub(super) dialogs: Vec<Box<dyn AnyOverlay>>,
    pub(super) overlays: Overlays,
    pub(super) toasts: Entity<ToastStack>,
    pub(super) io: Io,
    pub(super) initial_route: InitialRoute,
    pub(super) title: SharedString,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl Root {
    /// Returns the root entity registered for `cx`.
    pub fn global(cx: &GpuiApp) -> Entity<Self> {
        cx.global::<RootHandle>().entity()
    }

    /// Returns the root entity if the app has been bootstrapped.
    pub fn try_global(cx: &GpuiApp) -> Option<Entity<Self>> {
        cx.try_global::<RootHandle>().map(RootHandle::entity)
    }

    /// The currently active shell id.
    pub fn active_shell(&self) -> ShellId {
        self.active_shell.clone()
    }

    /// True when `id` has a registered shell.
    pub fn has_shell(&self, id: &ShellId) -> bool {
        self.shells.contains_key(id)
    }

    /// The route key of the active screen.
    pub fn active_screen(&self) -> Option<RouteKey> {
        self.active_screen
    }

    /// The created view for `key`, or `None` while it is still lazy.
    pub fn screen_view(&self, key: RouteKey) -> Option<AnyView> {
        self.screens.get(&key).and_then(Clone::clone)
    }

    /// The typed screen entity for `key` when it exists.
    pub fn screen_entity<S: 'static>(&self, key: RouteKey) -> Option<Entity<S>> {
        self.screen_view(key)?.downcast::<S>().ok()
    }

    /// Returns the key registered for screen type `S`.
    pub fn key_for_screen<S: 'static>(&self) -> Option<RouteKey> {
        self.screen_types.get(&TypeId::of::<S>()).copied()
    }

    /// Returns the async bridge.
    pub fn io(&self) -> &Io {
        &self.io
    }

    /// Returns the toast stack entity.
    pub fn toasts(&self) -> Entity<ToastStack> {
        self.toasts.clone()
    }

    /// Whether a dialog entity was mounted during the last render pass.
    ///
    /// This includes the one-frame grace period after a dialog closes.
    pub fn is_dialog_mounted(&self, entity_id: EntityId) -> bool {
        self.overlays.is_mounted(entity_id)
    }

    /// Runs the session-end hooks declared by registered stores.
    pub(super) fn session_ended(&mut self, cx: &mut Context<Self>) {
        let hooks = cx.global::<store::SessionEndHooks>().clone();
        hooks.run(cx);
        cx.notify();
    }

    /// Re-runs the active screen's refresh hook unless it is loading.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.active_screen else {
            return;
        };
        let Some(lifecycle) = self.lifecycle.get_mut(&key) else {
            return;
        };
        if lifecycle.loading(cx) {
            return;
        }
        lifecycle.refresh(cx);
        cx.notify();
    }

    pub(super) fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
        self.shells
            .get(&self.active_shell)
            .map(|shell| shell.title_bar_options(cx))
            .unwrap_or_default()
    }

    fn target_shell(&self, key: RouteKey) -> ShellId {
        let requested = self
            .registrations
            .get(&key)
            .map(|registered| registered.reg.shell.clone())
            .unwrap_or_default();
        if self.shells.contains_key(&requested) {
            return requested;
        }
        if self.shells.contains_key(&ShellId::DEFAULT) {
            return ShellId::DEFAULT;
        }
        self.shell_order
            .first()
            .cloned()
            .unwrap_or_else(ShellId::default)
    }

    pub(super) fn ensure_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        if self
            .screens
            .get(&key)
            .is_some_and(|screen| screen.is_some())
        {
            return;
        }
        if !self.registrations.contains_key(&key) {
            panic!("greece: no screen registered for route key {key:?}");
        }

        let view = {
            let registration = &self.registrations[&key];
            (registration.reg.factory)(cx)
        };
        self.screen_types.entry(view.entity_type()).or_insert(key);
        let mut lifecycle = {
            let registration = &self.registrations[&key];
            registration
                .lifecycle
                .as_ref()
                .map(|factory| factory(view.clone()))
        };
        if let Some(lifecycle) = lifecycle.as_mut() {
            lifecycle.init(cx);
        }
        let region_overrides = lifecycle
            .as_mut()
            .map(|lifecycle| lifecycle.shell_regions(cx))
            .unwrap_or_default();
        let bars = lifecycle
            .as_mut()
            .map(|lifecycle| ScreenBars {
                top: lifecycle.top_bar(cx),
                bottom: lifecycle.bottom_bar(cx),
            })
            .unwrap_or_default();

        self.screens.insert(key, Some(view));
        if let Some(lifecycle) = lifecycle {
            self.lifecycle.insert(key, lifecycle);
        }
        self.region_overrides.insert(key, region_overrides);
        self.screen_bars.insert(key, bars);
    }

    pub(super) fn transition_to(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        self.ensure_screen(key, cx);

        let target_shell = self.target_shell(key);
        let shell_changed = target_shell != self.active_shell;
        let screen_changed = self.active_screen != Some(key);

        if screen_changed {
            if let Some(previous) = self.active_screen {
                if let Some(lifecycle) = self.lifecycle.get_mut(&previous) {
                    lifecycle.set_inactive(cx);
                }
            }
        }

        if shell_changed {
            self.active_shell = target_shell.clone();
        }

        if screen_changed || shell_changed {
            if let Some(view) = self.screens.get(&key).and_then(Clone::clone) {
                if let Some(shell) = self.shells.get_mut(&target_shell) {
                    shell.set_content(view, cx);
                }
            }

            // Apply the arriving screen's cached overrides. Empty overrides
            // restore the shell defaults, so stale regions never survive a
            // transition between screens.
            let overrides = self.region_overrides.get(&key).cloned().unwrap_or_default();
            if let Some(shell) = self.shells.get_mut(&target_shell) {
                shell.set_region_overrides(overrides, cx);
            }
            let bars = self.screen_bars.get(&key).cloned().unwrap_or_default();
            if let Some(shell) = self.shells.get_mut(&target_shell) {
                shell.set_bar_content(bars.top, bars.bottom, cx);
            }
        }

        if screen_changed {
            if let Some(lifecycle) = self.lifecycle.get_mut(&key) {
                lifecycle.set_active(cx);
            }
            self.active_screen = Some(key);
        }

        cx.notify();
    }

    fn remove_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        let was_active = self.active_screen == Some(key);
        self.screens.remove(&key);
        self.lifecycle.remove(&key);
        self.region_overrides.remove(&key);
        self.screen_bars.remove(&key);
        self.screen_types.retain(|_, registered| *registered != key);
        if was_active {
            self.active_screen = None;
            if let Some(shell) = self.shells.get_mut(&self.active_shell) {
                shell.clear_content(cx);
                shell.set_region_overrides(RegionOverrides::new(), cx);
            }
        }
        cx.notify();
    }

    fn make_initial_route(&self) -> Box<dyn AnyRoute> {
        (self.initial_route.make)()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title_bar_options = self.title_bar_options(cx);
        let decorations = window.window_decorations();
        let show_client_title_bar = client_title_bar_visible(decorations, title_bar_options);

        let content_top = if show_client_title_bar {
            client_title_bar_height(title_bar_options)
        } else {
            px(0.0)
        };

        let mut root = div().relative().size_full().overflow_hidden();
        root = root.child(div().absolute().inset_0().bg(rgb(0x17171f)));

        let mut shell_host = div()
            .debug_selector(|| "greece-shell-host".to_string())
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(content_top);
        if let Some(shell) = self.shells.get(&self.active_shell) {
            shell_host = shell_host.child(shell.view());
        }
        root = root.child(shell_host);

        if show_client_title_bar {
            let platform_title = window.window_title();
            let title = if platform_title.is_empty() {
                self.title.clone()
            } else {
                SharedString::from(platform_title)
            };
            let custom_title_bar = self
                .shells
                .get(&self.active_shell())
                .and_then(|shell| shell.title_bar_content(cx));

            root = root.child(client_title_bar(
                title,
                custom_title_bar,
                title_bar_options,
                window.window_controls(),
                cx,
            ));
        }

        let mounted = {
            let dialogs = &self.dialogs;
            self.overlays
                .mount_all(dialogs.iter().map(|dialog| dialog.as_ref()), window, cx)
        };
        for dialog in mounted {
            root = root.child(div().absolute().inset_0().child(dialog));
        }

        let footing = self
            .shells
            .get(&self.active_shell)
            .map(|shell| shell.footing(window, cx))
            .unwrap_or_default();
        root = root.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .justify_end()
                .items_end()
                .pb(toast::toast_bottom_offset(footing))
                .child(self.toasts.clone()),
        );

        for edge in client_resize_edges(decorations) {
            root = root.child(client_resize_hit_area(edge, decorations, content_top));
        }

        if title_bar_options.controls_only {
            root = root.child(controls_only_overlay(
                title_bar_options,
                window.window_controls(),
                cx,
            ));
        }

        root
    }
}

/// Destroys a registered screen and removes it from the root.
///
/// If the screen is active, the router moves back first. When there is no back
/// history, navigation falls back to the app's initial route. A subsequent
/// navigation to the destroyed route creates the screen again.
///
/// Returns `false` when no matching screen type was registered.
pub fn destroy_screen<S: 'static>(cx: &mut GpuiApp) -> bool {
    let Some(root) = Root::try_global(cx) else {
        return false;
    };
    let Some(key) = root.read(cx).key_for_screen::<S>() else {
        return false;
    };

    let is_active = root.read(cx).active_screen == Some(key);
    if is_active {
        if !routing::back(cx) {
            let initial = root.read(cx).make_initial_route();
            routing::navigate_boxed(initial, cx);
        }
    }

    root.update(cx, |root, cx| root.remove_screen(key, cx));
    true
}
