use super::*;
use crate::layout::{GpuiContextExt, LayoutContext};
use crate::room::{AppWidth, Breakpoints, Room};
use crate::routing::{self, AnyRoute, Route, RouteKey};
use gpui::{
    AnyView, AppContext, Context, Edges, Entity, IntoElement, Modifiers, MouseButton,
    ParentElement, Pixels, Render, Size, Styled, TestAppContext, VisualTestContext, Window, div,
    px,
};
use proptest::prelude::*;
use std::any::Any;

const ROOMS: [Room; 4] = [Room::Narrow, Room::Regular, Room::Wide, Room::Spacious];

struct TestPanel;

impl Render for TestPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn panel(cx: &mut gpui::App) -> Panel {
    Panel::new(cx.new(|_| TestPanel))
}

fn test_shell(
    viewport_width: f32,
    left_size: f32,
    configure: impl FnOnce(WorkspaceShell) -> WorkspaceShell,
    cx: &mut TestAppContext,
) -> (Entity<WorkspaceShell>, VisualTestContext) {
    let shell = cx.update(|cx| {
        let shell = configure(
            WorkspaceShell::new().region(Region::Left, panel(cx).inline_size(px(left_size))),
        );
        let content = cx.new(|_| TestPanel);
        shell.content(content)
    });

    let window = cx.open_window(Size::new(px(viewport_width), px(800.0)), |_, _| shell);
    let shell = window.entity(cx).expect("shell root entity");
    let visual = VisualTestContext::from_window(window.into(), cx);
    (shell, visual)
}

fn visible_edge_behaviors() -> BehaviorMap {
    let mut behaviors = BehaviorMap::new();
    for region in [Region::Left, Region::Right] {
        for room in ROOMS {
            behaviors.set(region, room, RegionBehavior::Visible);
        }
    }
    behaviors
}

fn open_workspace(
    viewport: Size<Pixels>,
    shell: WorkspaceShell,
    cx: &mut TestAppContext,
) -> (Entity<WorkspaceShell>, VisualTestContext) {
    let window = cx.open_window(viewport, |_, _| shell);
    let shell = window.entity(cx).expect("shell root entity");
    let visual = VisualTestContext::from_window(window.into(), cx);
    (shell, visual)
}

fn read_layout(cx: &mut VisualTestContext) -> LayoutContext {
    cx.update(|_, cx| cx.global::<LayoutContext>().clone())
}

fn drag_handle(visual: &mut VisualTestContext, selector: &'static str, delta: gpui::Point<Pixels>) {
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing resize handle {selector}"));
    let start = bounds.center();
    let end = start + delta;

    visual.simulate_mouse_move(start, None, Modifiers::none());
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    // The first move starts the drag, the next delivers the drag-move event.
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
}

fn left_behavior(shell: &Entity<WorkspaceShell>, visual: &mut VisualTestContext) -> RegionBehavior {
    visual.read(|cx| shell.read(cx).resolved_behavior(Region::Left))
}

fn behavior_room(shell: &Entity<WorkspaceShell>, visual: &mut VisualTestContext) -> Room {
    visual.read(|cx| shell.read(cx).behavior_room())
}

struct ResizableCustomShell {
    resizer: RegionResizer,
    content: Option<AnyView>,
}

impl ResizableCustomShell {
    fn new() -> Self {
        Self {
            resizer: RegionResizer::for_regions([Region::Left])
                .region_resize(Region::Left, RegionResize::new(px(120.0), Some(px(360.0)))),
            content: None,
        }
    }

    fn left_size(&self) -> Pixels {
        self.resizer.resolved_inline_size(Region::Left, px(200.0))
    }
}

impl Render for ResizableCustomShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = self.left_size();
        let shell = cx.weak_entity();
        let handle =
            self.resizer
                .resize_handle(Region::Left, size, move |new_size, _window, cx| {
                    let _ = shell.update(cx, |shell, cx| {
                        if shell
                            .resizer
                            .resize_region(Region::Left, new_size)
                            .is_some()
                        {
                            cx.notify();
                        }
                    });
                });

        let mut region = div().relative().flex_none().w(size).h_full();
        if let Some(handle) = handle {
            region = region.child(handle);
        }

        let mut root = div().flex().flex_row().size_full().child(region);
        if let Some(content) = self.content.clone() {
            root = root.child(div().flex_1().min_w_0().child(content));
        } else {
            root = root.child(div().flex_1().min_w_0());
        }
        root
    }
}

impl crate::shell::ShellChrome for ResizableCustomShell {
    fn title_bar_options(&self, _cx: &App) -> TitleBarOptions {
        TitleBarOptions::default()
    }

    fn footing(&self, _window: &Window, _cx: &App) -> Footing {
        Footing::zero()
    }
}

impl crate::shell::ShellContent for ResizableCustomShell {
    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>) {
        self.content = Some(view);
        cx.notify();
    }

    fn layout_context(&self, _window: &Window, _cx: &App) -> LayoutContext {
        let left = self.left_size();
        LayoutContext::new(
            Room::Wide,
            px(800.0),
            Edges {
                top: px(0.0),
                right: px(0.0),
                bottom: px(0.0),
                left,
            },
            false,
            false,
        )
    }
}

impl Shell for ResizableCustomShell {}

#[test]
fn title_bar_options_can_keep_only_window_controls() {
    let options = TitleBarOptions::controls_only();
    assert!(options.hide);
    assert!(options.controls_only);
    assert!(!options.integrated_controls);
    assert_eq!(options.height, None);

    assert!(!TitleBarOptions::default().controls_only);
    assert!(!TitleBarOptions::hidden().controls_only);
}

#[test]
fn shell_ids_are_name_based() {
    let workspace = ShellId::default();
    assert_eq!(workspace, ShellId::from_name("Workspace"));
    assert_eq!(workspace.name(), "Workspace");
    assert_eq!(workspace, workspace.clone());

    let fullscreen = ShellId::from_name("Fullscreen");
    assert_ne!(workspace, fullscreen);
    assert_eq!(fullscreen.as_str(), "Fullscreen");
}

#[test]
fn behavior_map_falls_back_to_visible() {
    let map = BehaviorMap::new();
    assert_eq!(map.get(Region::Left, Room::Narrow), RegionBehavior::Visible);
    assert_eq!(
        map.layout_width(Region::Left, Room::Narrow, px(200.0)),
        Some(px(200.0))
    );
}

#[test]
fn resize_drag_direction_matches_the_region_edge() {
    let start = px(200.0);
    let drag = Region::resized_size_for_drag;

    assert_eq!(drag(Region::Left, start, px(30.0)), Some(px(230.0)));
    assert_eq!(drag(Region::Right, start, px(30.0)), Some(px(170.0)));
    assert_eq!(drag(Region::Center, start, px(30.0)), None);
    assert_eq!(drag(Region::Floating, start, px(30.0)), None);
}

#[test]
fn regions_expose_their_resize_edges_and_axes() {
    assert_eq!(Region::Left.resize_edge(), Some(RegionEdge::Left));
    assert_eq!(Region::Right.resize_edge(), Some(RegionEdge::Right));
    assert_eq!(Region::Center.resize_edge(), None);
    assert_eq!(Region::Floating.resize_edge(), None);

    assert_eq!(Region::Left.resize_axis(), Some(gpui::Axis::Horizontal));
    assert_eq!(Region::Right.resize_axis(), Some(gpui::Axis::Horizontal));
    assert_eq!(Region::Center.resize_axis(), None);

    assert_eq!(RegionEdge::Left.region(), Region::Left);
    assert_eq!(RegionEdge::Right.region(), Region::Right);
}

#[test]
fn shared_resizer_applies_dynamic_available_limits() {
    let mut resizer = RegionResizer::new()
        .region_resize(Region::Left, RegionResize::new(px(160.0), Some(px(400.0))));

    assert_eq!(resizer.available_inline_size(Region::Left), None);
    resizer.set_available_inline_size(Region::Left, px(300.0));
    assert_eq!(resizer.available_inline_size(Region::Left), Some(px(300.0)));
    assert_eq!(
        resizer.effective_max_inline_size(Region::Left),
        Some(px(300.0))
    );
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(500.0)),
        px(300.0)
    );
    assert_eq!(
        resizer.resize_region(Region::Left, px(500.0)),
        Some(px(300.0))
    );

    // The static maximum still applies when it is the smaller bound.
    resizer.clear_resized_inline_size(Region::Left);
    resizer.set_available_inline_size(Region::Left, px(600.0));
    assert_eq!(
        resizer.effective_max_inline_size(Region::Left),
        Some(px(400.0))
    );
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(500.0)),
        px(400.0)
    );

    // The minimum wins when the available space is too small.
    resizer.set_available_inline_size(Region::Left, px(100.0));
    assert_eq!(
        resizer.resize_region(Region::Left, px(50.0)),
        Some(px(160.0))
    );

    resizer.clear_resized_inline_size(Region::Left);
    resizer.clear_available_inline_size(Region::Left);
    assert_eq!(resizer.available_inline_size(Region::Left), None);
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(500.0)),
        px(400.0)
    );
}

#[test]
fn shared_resizer_dynamic_limits_do_not_change_custom_defaults() {
    let mut resizer = RegionResizer::new();
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(500.0)),
        px(500.0)
    );
    resizer.set_available_inline_size(Region::Left, px(240.0));
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(500.0)),
        px(240.0)
    );
    assert_eq!(
        resizer.resize_region(Region::Left, px(20.0)),
        Some(px(20.0))
    );
    assert_eq!(resizer.resize_config(Region::Left).min_inline_size, px(0.0));
}

#[test]
fn shared_resizer_clamps_and_resolves_region_geometry() {
    let mut resizer = RegionResizer::new()
        .resizable(Region::Left, true)
        .resizable(Region::Right, false)
        .region_resize(Region::Left, RegionResize::new(px(100.0), Some(px(320.0))));

    assert!(resizer.is_resizable(Region::Left));
    assert!(!resizer.is_resizable(Region::Right));
    assert!(!resizer.is_resizable(Region::Center));
    assert!(!resizer.is_resizable(Region::Floating));

    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(240.0)),
        px(240.0)
    );
    assert_eq!(
        resizer.resize_region(Region::Left, px(40.0)),
        Some(px(100.0))
    );
    assert_eq!(resizer.resized_inline_size(Region::Left), Some(px(100.0)));
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(240.0)),
        px(100.0)
    );
    assert_eq!(
        resizer.resize_region(Region::Left, px(500.0)),
        Some(px(320.0))
    );
    assert_eq!(resizer.resize_region(Region::Right, px(200.0)), None);

    assert!(
        resizer
            .resize_handle(Region::Left, px(240.0), |_, _, _| {})
            .is_some()
    );
    assert!(
        resizer
            .resize_handle(Region::Right, px(240.0), |_, _, _| {})
            .is_none()
    );

    resizer.set_region_resize(
        Region::Left,
        RegionResize::default()
            .min_inline_size(px(120.0))
            .max_inline_size(px(300.0)),
    );
    // The raw user size is retained; geometry resolves it through new limits.
    assert_eq!(resizer.resized_inline_size(Region::Left), Some(px(320.0)));
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(240.0)),
        px(300.0)
    );

    resizer.clear_resized_inline_size(Region::Left);
    assert_eq!(
        resizer.resolved_inline_size(Region::Left, px(240.0)),
        px(240.0)
    );
}

#[test]
fn shared_resizer_defaults_enable_only_inline_edges() {
    let resizer = RegionResizer::new();
    for region in [Region::Left, Region::Right] {
        assert!(resizer.is_resizable(region));
    }
    assert!(!resizer.is_resizable(Region::Center));
    assert!(!resizer.is_resizable(Region::Floating));

    let resizer = RegionResizer::for_regions([Region::Left]);
    assert!(resizer.is_resizable(Region::Left));
    assert!(!resizer.is_resizable(Region::Right));

    let resizer = RegionResizer::none();
    assert!(!resizer.is_resizable(Region::Left));
}

#[gpui::test]
fn custom_shell_uses_shared_region_resizer_for_geometry_and_drag(cx: &mut TestAppContext) {
    let shell = cx.new(|_| ResizableCustomShell::new());
    assert_eq!(shell.read_with(cx, |shell, _| shell.left_size()), px(200.0));

    let window = cx.open_window(Size::new(px(900.0), px(700.0)), |_, _| {
        ResizableCustomShell::new()
    });
    let shell = window.entity(cx).expect("custom shell");
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    assert!(visual.debug_bounds("greece-region-resize-left").is_some());
    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(60.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();

    visual.read(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.left_size(), px(260.0));
        assert_eq!(
            shell.resizer.resized_inline_size(Region::Left),
            Some(px(260.0))
        );
    });

    // The shared handle clamps the size it reports to the configured limits.
    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(400.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();
    visual.read(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.left_size(), px(360.0));
        assert_eq!(
            shell.resizer.resized_inline_size(Region::Left),
            Some(px(360.0))
        );
    });
}

#[gpui::test]
fn resize_handles_include_visible_and_overlay_edge_regions(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let shell = WorkspaceShell::new()
            .region(Region::Left, panel(cx).inline_size(px(240.0)))
            .resizable(Region::Right, false)
            .region(Region::Right, panel(cx).inline_size(px(240.0)))
            .region(Region::Center, panel(cx))
            .region(Region::Floating, panel(cx))
            .behavior(Region::Left, Room::Narrow, RegionBehavior::Overlay)
            .behavior(
                Region::Left,
                Room::Regular,
                RegionBehavior::Collapsed(px(48.0)),
            )
            .behavior(Region::Left, Room::Wide, RegionBehavior::Visible)
            .behavior(Region::Left, Room::Spacious, RegionBehavior::Hidden)
            .behavior(Region::Center, Room::Wide, RegionBehavior::Overlay)
            .behavior(Region::Floating, Room::Wide, RegionBehavior::Overlay);

        assert!(shell.resize_handle_visible(Region::Left, Room::Wide));
        assert!(shell.resize_handle_visible(Region::Left, Room::Narrow));
        assert!(!shell.resize_handle_visible(Region::Left, Room::Regular));
        assert!(!shell.resize_handle_visible(Region::Left, Room::Spacious));
        assert!(!shell.resize_handle_visible(Region::Right, Room::Wide));
        assert!(!shell.resize_handle_visible(Region::Center, Room::Wide));
        assert!(!shell.resize_handle_visible(Region::Floating, Room::Wide));
    });
}

fn behavior_strategy() -> impl Strategy<Value = RegionBehavior> {
    prop_oneof![
        Just(RegionBehavior::Visible),
        (0.0f32..800.0).prop_map(|width| RegionBehavior::Collapsed(px(width))),
        Just(RegionBehavior::Overlay),
        Just(RegionBehavior::Hidden),
    ]
}

// Feature: greece-framework, Property 4: RegionBehavior completeness
proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn region_behavior_completeness(
        behaviors in prop::collection::vec(
            behavior_strategy(),
            Region::ALL.len() * ROOMS.len(),
        ),
        declared in 0.0f32..2000.0,
    ) {
        let mut map = BehaviorMap::new();
        for (region_index, region) in Region::ALL.into_iter().enumerate() {
            for (room_index, room) in ROOMS.into_iter().enumerate() {
                map.set(region, room, behaviors[region_index * ROOMS.len() + room_index]);
            }
        }

        for (region_index, region) in Region::ALL.into_iter().enumerate() {
            for (room_index, room) in ROOMS.into_iter().enumerate() {
                let behavior = behaviors[region_index * ROOMS.len() + room_index];
                prop_assert_eq!(map.get(region, room), behavior);

                let expected = match behavior {
                    RegionBehavior::Visible => Some(px(declared)),
                    RegionBehavior::Collapsed(width) => Some(width),
                    RegionBehavior::Overlay => Some(px(0.0)),
                    RegionBehavior::Hidden => None,
                };
                prop_assert_eq!(map.layout_width(region, room, px(declared)), expected);
            }
        }
    }
}

#[test]
fn workspace_defaults_use_adaptive_side_rules_and_150_minimum() {
    let shell = WorkspaceShell::new();
    let behaviors = shell.behavior_map();

    // Side regions use the AppWidth-driven adaptive model unless a custom
    // behavior is declared. The map itself stays empty by default.
    assert!(behaviors.is_empty());
    for region in [Region::Left, Region::Right] {
        for room in ROOMS {
            assert_eq!(
                behaviors.get(region, room),
                RegionBehavior::Visible,
                "{region:?} at {room:?}"
            );
        }
    }

    for region in [Region::Left, Region::Right] {
        let resize = shell.resizer().resize_config(region);
        assert_eq!(resize.min_inline_size, px(150.0));
        assert_eq!(resize.max_inline_size, None);
    }
}

#[gpui::test]
fn workspace_publishes_layout_for_each_room(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (_, mut visual) = test_shell(1400.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Spacious);
    assert_eq!(layout.app_width, AppWidth::Spacious);
    assert_eq!(layout.content_width, px(1160.0));
    assert_eq!(layout.safe_insets.left, px(240.0));

    visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Wide);
    assert_eq!(layout.app_width, AppWidth::Wide);
    assert_eq!(layout.content_width, px(760.0));
    assert_eq!(layout.safe_insets.left, px(240.0));

    visual.simulate_resize(Size::new(px(720.0), px(800.0)));
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Regular);
    assert_eq!(layout.app_width, AppWidth::Wide);
    assert_eq!(layout.content_width, px(480.0));
    assert_eq!(layout.safe_insets.left, px(240.0));

    visual.simulate_resize(Size::new(px(400.0), px(800.0)));
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Narrow);
    assert_eq!(layout.app_width, AppWidth::Narrow);
    assert_eq!(layout.content_width, px(400.0));
    assert_eq!(layout.safe_insets.left, px(0.0));
}

#[gpui::test]
fn dragging_side_below_150_hides_and_toggle_restores_151(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resize_region(Region::Left, px(149.0)),
            Some(px(149.0))
        );
        assert_eq!(
            shell.resolved_behavior(Region::Left),
            RegionBehavior::Hidden
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(0.0));

    shell.update(&mut visual, |shell, cx| {
        assert!(shell.toggle_panel(Region::Left));
        assert_eq!(shell.resized_inline_size(Region::Left), Some(px(151.0)));
        assert_eq!(
            shell.resolved_behavior(Region::Left),
            RegionBehavior::Visible
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(151.0));
}

#[gpui::test]
fn regular_side_keeps_150_to_200_and_restores_expanded_size(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(640.0, 180.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(180.0));
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);

    visual.simulate_resize(Size::new(px(640.0), px(800.0)));
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(180.0));

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(260.0)),
            Some(px(260.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(200.0));
    assert_eq!(
        left_behavior(&shell, &mut visual),
        RegionBehavior::Collapsed(px(200.0))
    );

    visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(260.0));
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);
}

#[gpui::test]
fn workspace_side_regions_follow_app_width_without_overlay(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.app_width, AppWidth::Wide);
    assert_eq!(layout.room, Room::Wide);
    assert_eq!(layout.content_width, px(780.0));
    assert_eq!(layout.safe_insets.left, px(220.0));
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);

    // Regular caps a side region whose current size exceeds 200px.
    visual.simulate_resize(Size::new(px(640.0), px(800.0)));
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.app_width, AppWidth::Regular);
    assert_eq!(layout.room, Room::Narrow);
    assert_eq!(layout.content_width, px(440.0));
    assert_eq!(layout.safe_insets.left, px(200.0));
    assert_eq!(
        left_behavior(&shell, &mut visual),
        RegionBehavior::Collapsed(px(200.0))
    );

    // AppWidth Narrow hides the side region instead of overlaying it.
    visual.simulate_resize(Size::new(px(400.0), px(800.0)));
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.app_width, AppWidth::Narrow);
    assert_eq!(layout.room, Room::Narrow);
    assert_eq!(layout.content_width, px(400.0));
    assert_eq!(layout.safe_insets.left, px(0.0));
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Hidden);

    visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.content_width, px(780.0));
    assert_eq!(layout.safe_insets.left, px(220.0));
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);
}

#[gpui::test]
fn workspace_room_resolution_does_not_oscillate(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    for _ in 0..3 {
        visual.simulate_resize(Size::new(px(640.0), px(800.0)));
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert_eq!(behavior_room(&shell, &mut visual), Room::Narrow);
        assert_eq!(
            left_behavior(&shell, &mut visual),
            RegionBehavior::Collapsed(px(200.0))
        );
        assert_eq!(layout.content_width, px(440.0));
        assert_eq!(layout.safe_insets.left, px(200.0));
        assert_eq!(layout.app_width, AppWidth::Regular);

        visual.simulate_resize(Size::new(px(400.0), px(800.0)));
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert_eq!(behavior_room(&shell, &mut visual), Room::Narrow);
        assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Hidden);
        assert_eq!(layout.content_width, px(400.0));
        assert_eq!(layout.safe_insets.left, px(0.0));

        visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert_eq!(behavior_room(&shell, &mut visual), Room::Wide);
        assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);
        assert_eq!(layout.content_width, px(780.0));
        assert_eq!(layout.safe_insets.left, px(220.0));
    }
}

#[gpui::test]
fn custom_behavior_map_resolves_room_cycles_to_compact_behavior(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let behaviors = BehaviorMap::new()
        .at(
            Region::Left,
            Room::Narrow,
            RegionBehavior::Collapsed(px(48.0)),
        )
        .at(Region::Left, Room::Regular, RegionBehavior::Visible)
        .at(Region::Left, Room::Wide, RegionBehavior::Visible)
        .at(Region::Left, Room::Spacious, RegionBehavior::Visible);

    let (shell, mut visual) = test_shell(640.0, 220.0, |shell| shell.behaviors(behaviors), cx);
    visual.run_until_parked_with_frame();

    // Narrow and Regular form a cycle: the collapsed panel leaves Regular
    // content, while the visible panel leaves Narrow content. The compact
    // room wins, so the custom collapsed width is used.
    let layout = read_layout(&mut visual);
    assert_eq!(behavior_room(&shell, &mut visual), Room::Narrow);
    assert_eq!(
        left_behavior(&shell, &mut visual),
        RegionBehavior::Collapsed(px(48.0))
    );
    assert_eq!(layout.safe_insets.left, px(48.0));
    assert_eq!(layout.content_width, px(592.0));
    // LayoutContext still classifies the resulting content area.
    assert_eq!(layout.room, Room::Regular);

    for _ in 0..2 {
        visual.simulate_resize(Size::new(px(640.0), px(800.0)));
        visual.run_until_parked_with_frame();
        assert_eq!(behavior_room(&shell, &mut visual), Room::Narrow);
        assert_eq!(read_layout(&mut visual).content_width, px(592.0));
    }

    visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(behavior_room(&shell, &mut visual), Room::Wide);
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);
    assert_eq!(layout.content_width, px(780.0));
    assert_eq!(layout.safe_insets.left, px(220.0));
}

#[gpui::test]
fn region_behavior_changes_with_room(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let behaviors = BehaviorMap::new()
        .at(Region::Left, Room::Narrow, RegionBehavior::Overlay)
        .at(
            Region::Left,
            Room::Regular,
            RegionBehavior::Collapsed(px(48.0)),
        )
        .at(Region::Left, Room::Wide, RegionBehavior::Visible)
        .at(Region::Left, Room::Spacious, RegionBehavior::Visible);

    let (_, mut visual) = test_shell(700.0, 240.0, |shell| shell.behaviors(behaviors), cx);
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Regular);
    assert_eq!(layout.safe_insets.left, px(48.0));
    assert_eq!(layout.content_width, px(652.0));

    visual.simulate_resize(Size::new(px(400.0), px(800.0)));
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Narrow);
    assert_eq!(layout.safe_insets.left, px(0.0));
    assert_eq!(layout.content_width, px(400.0));

    visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.room, Room::Wide);
    assert_eq!(layout.safe_insets.left, px(240.0));
    assert_eq!(layout.content_width, px(760.0));
}

#[gpui::test]
fn room_uses_content_width_not_viewport_width(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let behaviors = BehaviorMap::new()
        .at(Region::Left, Room::Narrow, RegionBehavior::Visible)
        .at(Region::Left, Room::Regular, RegionBehavior::Visible)
        .at(Region::Left, Room::Wide, RegionBehavior::Visible)
        .at(Region::Left, Room::Spacious, RegionBehavior::Visible);

    // Viewport 700 is Regular, but the 300px panel leaves 400px of content.
    let (_, mut visual) = test_shell(700.0, 300.0, |shell| shell.behaviors(behaviors), cx);
    visual.run_until_parked_with_frame();

    visual.update(|_, cx| {
        assert_eq!(cx.global::<LayoutContext>().room, Room::Narrow);
        assert_eq!(cx.room(), Room::Narrow);
        assert_eq!(cx.layout().content_width, px(400.0));
        assert_eq!(cx.layout().safe_insets.left, px(300.0));
    });
}

#[gpui::test]
fn unregistered_regions_are_omitted(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| WorkspaceShell::new().content(cx.new(|_| TestPanel)));
    let window = cx.open_window(Size::new(px(900.0), px(700.0)), |_, _| shell);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.content_width, px(900.0));
    assert_eq!(layout.safe_insets, Edges::default());
    assert_eq!(layout.room, Room::Wide);
}

#[gpui::test]
fn layout_context_includes_router_flags(cx: &mut TestAppContext) {
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum TestRoute {
        Home,
        Detail,
    }

    impl Route for TestRoute {
        fn route_key(&self) -> RouteKey {
            RouteKey::of::<Self>(match self {
                TestRoute::Home => 0,
                TestRoute::Detail => 1,
            })
        }
    }

    impl AnyRoute for TestRoute {
        fn route_key(&self) -> RouteKey {
            Route::route_key(self)
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn into_any(self: Box<Self>) -> Box<dyn Any> {
            self
        }

        fn eq_route(&self, other: &dyn AnyRoute) -> bool {
            other.as_any().downcast_ref::<Self>() == Some(self)
        }
    }

    cx.update(|cx| {
        routing::init(cx);
        routing::navigate(TestRoute::Home, cx);
        routing::navigate(TestRoute::Detail, cx);
    });

    let (_, mut visual) = test_shell(900.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert!(layout.can_go_back);
    assert!(!layout.can_go_forward);
}

#[gpui::test]
fn panel_open_close_is_driven_by_layout_width(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1000.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(240.0));

    shell.update(&mut visual, |shell, cx| {
        shell.set_panel_open(Region::Left, false);
        // Advance the spring deterministically before the next render.
        for _ in 0..240 {
            shell.advance_springs(1.0 / 60.0);
        }
        cx.notify();
    });
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(0.0));
    assert_eq!(layout.content_width, px(1000.0));
}

#[gpui::test]
fn panel_spring_drives_layout_width_not_transform(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1000.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(240.0));

    shell.update(&mut visual, |shell, cx| {
        shell.set_panel_open(Region::Left, false);
        for _ in 0..6 {
            shell.advance_springs(1.0 / 60.0);
        }
        cx.notify();
    });

    let (width, spring) = visual.read(|cx| {
        let shell = shell.read(cx);
        (
            shell.current_inline_size(Region::Left),
            *shell
                .modules()
                .sides
                .as_ref()
                .and_then(|sides| sides.spring_state(Region::Left))
                .expect("panel spring"),
        )
    });
    assert!(width > px(0.0));
    assert!(width < px(240.0));
    assert_eq!(spring.stiffness, PanelSpring::default().stiffness);
    assert_eq!(spring.damping, PanelSpring::default().damping);
    assert_eq!(spring.target, 0.0);

    shell.update(&mut visual, |shell, cx| {
        for _ in 0..240 {
            shell.advance_springs(1.0 / 60.0);
        }
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(0.0));
    assert_eq!(layout.content_width, px(1000.0));
}

#[gpui::test]
fn fullscreen_shell_uses_configured_breakpoints(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let breakpoints = Breakpoints::new(0.0, 0.0, 700.0, 900.0, 1200.0, f32::INFINITY);
    let shell = cx.update(|cx| {
        FullscreenShell::new()
            .breakpoints(breakpoints)
            .content(cx.new(|_| TestPanel))
    });
    let window = cx.open_window(Size::new(px(640.0), px(480.0)), |_, _| shell);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.content_width, px(640.0));
    assert_eq!(layout.room, Room::Narrow);
}

#[gpui::test]
fn fullscreen_shell_hides_title_bar_and_keeps_window_controls(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| FullscreenShell::new().content(cx.new(|_| TestPanel)));
    let window = cx.open_window(Size::new(px(640.0), px(480.0)), |_, _| shell);
    let shell = window.entity(cx).expect("fullscreen shell");
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    visual.update(|window, cx| {
        let layout = cx.global::<LayoutContext>();
        assert_eq!(layout.content_width, px(640.0));
        assert_eq!(layout.room, Room::Regular);
        assert_eq!(layout.safe_insets, Edges::default());

        let shell = shell.read(cx);
        assert_eq!(
            shell.title_bar_options(cx),
            TitleBarOptions::controls_only()
        );
        assert_eq!(shell.footing(window, cx), Footing::zero());
    });
}

#[gpui::test]
fn workspace_dynamic_limit_preserves_content_gutter_with_one_side_panel(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        WorkspaceShell::new()
            .behaviors(visible_edge_behaviors())
            .region(Region::Left, panel(cx).inline_size(px(240.0)))
            .content(cx.new(|_| TestPanel))
    });
    let (shell, mut visual) = open_workspace(Size::new(px(1000.0), px(800.0)), shell, cx);
    visual.run_until_parked_with_frame();

    assert_eq!(
        visual.read(|cx| shell.read(cx).resizer().available_inline_size(Region::Left)),
        Some(px(990.0))
    );

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(1200.0)),
            Some(px(990.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(990.0));
    assert_eq!(layout.content_width, px(10.0));

    let geometry = visual.read(|cx| shell.read(cx).geometry(Size::new(px(1000.0), px(800.0))));
    assert_eq!(geometry.content_width, px(10.0));
    assert_eq!(geometry.safe_insets.left, px(990.0));
    assert_eq!(
        geometry
            .regions
            .iter()
            .find(|region| region.region == Region::Left)
            .expect("left geometry")
            .inline_size,
        px(990.0)
    );
}

#[gpui::test]
fn workspace_dynamic_limit_preserves_the_opposite_panel_size(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        WorkspaceShell::new()
            .behaviors(visible_edge_behaviors())
            .region(Region::Left, panel(cx).inline_size(px(900.0)))
            .region(Region::Right, panel(cx).inline_size(px(200.0)))
            .content(cx.new(|_| TestPanel))
    });
    let (shell, mut visual) = open_workspace(Size::new(px(1000.0), px(800.0)), shell, cx);
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(790.0));
    assert_eq!(layout.safe_insets.right, px(200.0));
    assert_eq!(layout.content_width, px(10.0));

    let resizer = visual.read(|cx| shell.read(cx).resizer().clone());
    assert_eq!(resizer.available_inline_size(Region::Left), Some(px(790.0)));
    assert_eq!(
        resizer.available_inline_size(Region::Right),
        Some(px(200.0))
    );
}

#[gpui::test]
fn workspace_dynamic_limits_keep_two_side_panels_stable(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        WorkspaceShell::new()
            .behaviors(visible_edge_behaviors())
            .region(Region::Left, panel(cx).inline_size(px(900.0)))
            .region(Region::Right, panel(cx).inline_size(px(900.0)))
            .content(cx.new(|_| TestPanel))
    });
    let (shell, mut visual) = open_workspace(Size::new(px(1000.0), px(800.0)), shell, cx);
    visual.run_until_parked_with_frame();

    for _ in 0..3 {
        let layout = read_layout(&mut visual);
        assert_eq!(layout.safe_insets.left, px(495.0));
        assert_eq!(layout.safe_insets.right, px(495.0));
        assert_eq!(layout.content_width, px(10.0));

        let resizer = visual.read(|cx| shell.read(cx).resizer().clone());
        assert_eq!(resizer.available_inline_size(Region::Left), Some(px(495.0)));
        assert_eq!(
            resizer.available_inline_size(Region::Right),
            Some(px(495.0))
        );
        visual.run_until_parked_with_frame();
    }
}

#[gpui::test]
fn workspace_side_regions_have_150_minimum_when_visible(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1100.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(20.0)),
            Some(px(150.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(150.0));

    visual.simulate_resize(Size::new(px(400.0), px(800.0)));
    visual.run_until_parked_with_frame();
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Hidden);

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(20.0)),
            Some(px(150.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(150.0))
    );
}

#[gpui::test]
fn dragging_a_visible_region_stops_at_the_content_gutter(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        WorkspaceShell::new()
            .behaviors(visible_edge_behaviors())
            .region(Region::Left, panel(cx).inline_size(px(240.0)))
            .content(cx.new(|_| TestPanel))
    });
    let (shell, mut visual) = open_workspace(Size::new(px(1000.0), px(800.0)), shell, cx);
    visual.run_until_parked_with_frame();

    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(800.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(990.0));
    assert_eq!(layout.content_width, px(10.0));
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(990.0))
    );
}

#[gpui::test]
fn workspace_defaults_remain_intact_across_overrides(cx: &mut TestAppContext) {
    let (default_left, default_right, override_left) =
        cx.update(|cx| (panel(cx), panel(cx), panel(cx).inline_size(px(96.0))));

    let shell = cx.new(|_| {
        WorkspaceShell::new()
            .region(Region::Left, default_left.clone())
            .region(Region::Right, default_right.clone())
    });

    shell.update(cx, |shell, cx| {
        shell.set_region_overrides(
            RegionOverrides::new()
                .set(Region::Left, override_left.clone())
                .hide(Region::Right),
            cx,
        );
    });

    cx.update(|cx| {
        let shell_ref = shell.read(cx);
        assert_eq!(
            shell_ref
                .panel(Region::Left)
                .expect("left override")
                .view()
                .entity_id(),
            override_left.view().entity_id()
        );
        assert!(!shell_ref.has_region(Region::Right));
        // The hidden and replaced defaults are still stored on the shell.
        assert_eq!(
            shell_ref
                .default_panel(Region::Left)
                .expect("left default")
                .view()
                .entity_id(),
            default_left.view().entity_id()
        );
        assert_eq!(
            shell_ref
                .default_panel(Region::Right)
                .expect("right default")
                .view()
                .entity_id(),
            default_right.view().entity_id()
        );
    });

    // Empty overrides restore the shell defaults.
    shell.update(cx, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new(), cx);
    });
    cx.update(|cx| {
        let shell_ref = shell.read(cx);
        assert_eq!(
            shell_ref
                .panel(Region::Left)
                .expect("left default restored")
                .view()
                .entity_id(),
            default_left.view().entity_id()
        );
        assert_eq!(
            shell_ref
                .panel(Region::Right)
                .expect("right default restored")
                .view()
                .entity_id(),
            default_right.view().entity_id()
        );
    });
}

#[gpui::test]
fn workspace_open_state_targets_effective_regions(cx: &mut TestAppContext) {
    let (default_left, override_left) = cx.update(|cx| (panel(cx), panel(cx)));
    let shell = cx.new(|_| WorkspaceShell::new().region(Region::Left, default_left.clone()));

    shell.update(cx, |shell, cx| {
        shell.set_region_overrides(
            RegionOverrides::new().set(Region::Left, override_left.clone()),
            cx,
        );
    });
    shell.update(cx, |shell, _cx| {
        shell.set_panel_open(Region::Left, false);
    });

    cx.update(|cx| {
        let shell_ref = shell.read(cx);
        assert!(!shell_ref.panel(Region::Left).expect("override").is_open());
        assert!(
            shell_ref
                .default_panel(Region::Left)
                .expect("default")
                .is_open(),
            "mutating an override must not mutate the shell default"
        );
    });

    // Without an override, open state remains shell-level state.
    shell.update(cx, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new(), cx);
    });
    shell.update(cx, |shell, _cx| {
        shell.set_panel_open(Region::Left, false);
    });
    cx.update(|cx| {
        assert!(
            !shell
                .read(cx)
                .default_panel(Region::Left)
                .expect("default")
                .is_open()
        );
    });
}

#[gpui::test]
fn workspace_geometry_follows_effective_regions(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1000.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).content_width, px(760.0));

    let override_left = cx.update(|cx| panel(cx).inline_size(px(100.0)));
    shell.update(&mut visual, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new().set(Region::Left, override_left), cx);
    });
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.content_width, px(850.0));
    assert_eq!(layout.safe_insets.left, px(150.0));

    shell.update(&mut visual, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new().hide(Region::Left), cx);
    });
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.content_width, px(1000.0));
    assert_eq!(layout.safe_insets.left, px(0.0));

    shell.update(&mut visual, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new(), cx);
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).content_width, px(760.0));
}

#[gpui::test]
fn fullscreen_shell_ignores_region_overrides(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| FullscreenShell::new().content(cx.new(|_| TestPanel)));
    let window = cx.open_window(Size::new(px(640.0), px(480.0)), |_, _| shell);
    let shell = window.entity(cx).expect("fullscreen shell");
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    // Fullscreen does not declare the regions capability, so the framework
    // never hands it overrides.
    assert!(FullscreenShell::capabilities().regions.is_none());
    let _ = shell;
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.content_width, px(640.0));
    assert_eq!(layout.safe_insets, Edges::default());
}

#[gpui::test]
fn resized_regions_are_clamped_and_drive_layout(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        WorkspaceShell::new()
            .region(Region::Left, panel(cx).inline_size(px(240.0)))
            .region_resize(Region::Left, RegionResize::new(px(100.0), Some(px(320.0))))
            .content(cx.new(|_| TestPanel))
    });
    let window = cx.open_window(Size::new(px(1200.0), px(800.0)), |_, _| shell);
    let shell = window.entity(cx).expect("workspace shell");
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(50.0)),
            Some(px(100.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(100.0));
    assert_eq!(layout.content_width, px(1100.0));

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(500.0)),
            Some(px(320.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(320.0));
    assert_eq!(layout.content_width, px(880.0));
    let geometry = visual.read(|cx| shell.read(cx).geometry(Size::new(px(1200.0), px(800.0))));
    assert_eq!(
        geometry
            .regions
            .iter()
            .find(|geometry| geometry.region == Region::Left)
            .expect("left geometry")
            .inline_size,
        px(320.0)
    );

    // Resized sizes are shell state, not per-frame layout state.
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(320.0));
    assert_eq!(layout.content_width, px(880.0));
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(320.0))
    );
}

#[gpui::test]
fn zero_sized_visible_region_keeps_a_resize_handle(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(
        1000.0,
        240.0,
        |shell| {
            shell
                .behaviors(visible_edge_behaviors())
                .region_resize(Region::Left, RegionResize::new(px(0.0), None))
        },
        cx,
    );
    visual.run_until_parked_with_frame();

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(shell.resize_region(Region::Left, px(-20.0)), Some(px(0.0)));
        cx.notify();
    });
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(0.0));
    assert_eq!(layout.content_width, px(1000.0));
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resize_region(Region::Left, px(180.0)),
            Some(px(180.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(180.0));
}

#[gpui::test]
fn resized_sizes_survive_screen_override_changes(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let override_left = cx.update(|cx| panel(cx).inline_size(px(96.0)));
    let (shell, mut visual) = test_shell(
        1200.0,
        220.0,
        |shell| shell.region_resize(Region::Left, RegionResize::new(px(100.0), Some(px(320.0)))),
        cx,
    );
    visual.run_until_parked_with_frame();

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(320.0)),
            Some(px(320.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(320.0));

    shell.update(&mut visual, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new().set(Region::Left, override_left), cx);
    });
    visual.run_until_parked_with_frame();
    // Resize state belongs to the shell, not to the replaced panel. The
    // override's smaller desired size does not discard the user's choice.
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(320.0));
    assert_eq!(layout.content_width, px(880.0));
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(320.0))
    );

    shell.update(&mut visual, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new().hide(Region::Left), cx);
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(0.0));
    assert!(visual.debug_bounds("greece-region-resize-left").is_none());

    // Restoring the shell default restores the size chosen in this shell.
    shell.update(&mut visual, |shell, cx| {
        shell.set_region_overrides(RegionOverrides::new(), cx);
    });
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(320.0));
    assert_eq!(layout.content_width, px(880.0));
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());
}

#[gpui::test]
fn panel_springs_use_the_resized_region_size(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1100.0, 240.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resize_region(Region::Left, px(300.0)),
            Some(px(300.0))
        );
        cx.notify();
    });
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(300.0));

    shell.update(&mut visual, |shell, cx| {
        shell.set_panel_open(Region::Left, false);
        for _ in 0..6 {
            shell.advance_springs(1.0 / 60.0);
        }
        cx.notify();
    });

    let width = visual.read(|cx| shell.read(cx).current_inline_size(Region::Left));
    assert!(width > px(0.0));
    assert!(width < px(300.0));
}

#[gpui::test]
fn dragging_a_visible_region_handle_resizes_layout(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(1100.0, 220.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    let handle = visual
        .debug_bounds("greece-region-resize-left")
        .expect("visible left region has a resize handle");
    assert!(handle.size.width > px(0.0));
    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(80.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();

    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(300.0));
    assert_eq!(layout.content_width, px(800.0));
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(300.0))
    );
}

#[gpui::test]
fn resize_drag_continues_after_layout_rerender(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (_, mut visual) = test_shell(1100.0, 220.0, |shell| shell, cx);
    visual.run_until_parked_with_frame();

    let handle = visual
        .debug_bounds("greece-region-resize-left")
        .expect("left resize handle");
    let start = handle.center();
    let middle = gpui::point(start.x + px(40.0), start.y);
    let end = gpui::point(start.x + px(120.0), start.y);

    visual.simulate_mouse_move(start, None, Modifiers::none());
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
    visual.run_until_parked_with_frame();
    assert_eq!(read_layout(&mut visual).safe_insets.left, px(260.0));

    // The resize above invalidated the shell. Later moves must still reach
    // the drag listener after the handle has been rebuilt.
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    visual.run_until_parked_with_frame();

    assert_eq!(read_layout(&mut visual).safe_insets.left, px(340.0));
}

#[gpui::test]
fn overlay_handle_stays_during_drag_and_can_return_inline(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(
        1000.0,
        220.0,
        |shell| {
            shell
                .behavior(Region::Left, Room::Narrow, RegionBehavior::Overlay)
                .behavior(Region::Left, Room::Regular, RegionBehavior::Visible)
        },
        cx,
    );
    visual.run_until_parked_with_frame();
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);

    let handle = visual
        .debug_bounds("greece-region-resize-left")
        .expect("visible left region has a resize handle");
    let start = handle.center();
    let overlay_point = gpui::point(start.x + px(400.0), start.y);

    visual.simulate_mouse_move(start, None, Modifiers::none());
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(overlay_point, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(overlay_point, MouseButton::Left, Modifiers::none());
    visual.run_until_parked_with_frame();

    // The large size leaves too little content for the current room. The
    // region becomes an overlay, but its handle and active drag survive.
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Overlay);
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(620.0))
    );
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(0.0));
    assert_eq!(layout.content_width, px(1000.0));

    // Keep the same mouse drag active while moving the overlay back to an
    // inline size. The handle is rebuilt, but the drag payload is not lost.
    let inline_point = gpui::point(start.x + px(120.0), start.y);
    visual.simulate_mouse_move(inline_point, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(inline_point, MouseButton::Left, Modifiers::none());
    visual.run_until_parked_with_frame();

    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(340.0))
    );
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(340.0));
    assert_eq!(layout.content_width, px(660.0));
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());

    visual.simulate_mouse_up(inline_point, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn overlay_handle_can_drag_an_initially_overlaid_region_inline(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(
        640.0,
        220.0,
        |shell| {
            shell
                .behavior(Region::Left, Room::Narrow, RegionBehavior::Overlay)
                .behavior(Region::Left, Room::Regular, RegionBehavior::Visible)
                .region_resize(Region::Left, RegionResize::new(px(0.0), None))
        },
        cx,
    );
    visual.run_until_parked_with_frame();
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Overlay);
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());

    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(-100.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();

    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Visible);
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(120.0))
    );
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.left, px(120.0));
    assert_eq!(layout.content_width, px(520.0));
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());
}

#[gpui::test]
fn zero_sized_overlay_keeps_a_resize_handle(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let (shell, mut visual) = test_shell(
        400.0,
        220.0,
        |shell| {
            shell
                .behavior(Region::Left, Room::Narrow, RegionBehavior::Overlay)
                .region_resize(Region::Left, RegionResize::new(px(0.0), None))
        },
        cx,
    );
    visual.run_until_parked_with_frame();
    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Overlay);

    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(-300.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();

    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Overlay);
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(0.0))
    );
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());

    drag_handle(
        &mut visual,
        "greece-region-resize-left",
        gpui::point(px(100.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();

    assert_eq!(left_behavior(&shell, &mut visual), RegionBehavior::Overlay);
    assert_eq!(
        visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left)),
        Some(px(100.0))
    );
    assert!(visual.debug_bounds("greece-region-resize-left").is_some());
}

#[gpui::test]
fn overlay_handles_sit_on_inner_edges_for_side_regions(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        let mut behaviors = BehaviorMap::new();
        for region in [Region::Left, Region::Right] {
            for room in ROOMS {
                behaviors.set(region, room, RegionBehavior::Overlay);
            }
        }

        WorkspaceShell::new()
            .region(Region::Left, panel(cx).inline_size(px(200.0)))
            .region(Region::Right, panel(cx).inline_size(px(180.0)))
            .behaviors(behaviors)
            .content(cx.new(|_| TestPanel))
    });
    let window = cx.open_window(Size::new(px(1000.0), px(800.0)), |_, _| shell);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    let left = visual
        .debug_bounds("greece-region-resize-left")
        .expect("left overlay handle");
    assert_eq!(left.origin.x, px(195.0));
    assert_eq!(left.size.width, RegionResizer::HANDLE_SIZE);

    let right = visual
        .debug_bounds("greece-region-resize-right")
        .expect("right overlay handle");
    assert_eq!(right.origin.x, px(820.0));
    assert_eq!(right.size.width, RegionResizer::HANDLE_SIZE);
}

#[gpui::test]
fn right_handle_resizes_along_its_axis(cx: &mut TestAppContext) {
    cx.update(routing::init);

    let shell = cx.update(|cx| {
        WorkspaceShell::new()
            .region(Region::Left, panel(cx).inline_size(px(200.0)))
            .region(Region::Right, panel(cx).inline_size(px(180.0)))
            .content(cx.new(|_| TestPanel))
    });
    let window = cx.open_window(Size::new(px(1200.0), px(800.0)), |_, _| shell);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked_with_frame();

    drag_handle(
        &mut visual,
        "greece-region-resize-right",
        gpui::point(px(-40.0), px(0.0)),
    );
    visual.run_until_parked_with_frame();
    let layout = read_layout(&mut visual);
    assert_eq!(layout.safe_insets.right, px(220.0));
    assert_eq!(layout.content_width, px(780.0));
}

mod persisted_facts {
    use super::*;
    use crate::screen::{ScreenScope, name_screen_view};
    use greece_ui::ui_memory::{ActiveScreen, FakeMemory, UiKey, recall, remember};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn key(fact: &str) -> UiKey {
        UiKey::new(["shell", "Workspace", "left", fact])
    }

    fn sides_open(shell: &Entity<WorkspaceShell>, visual: &mut VisualTestContext) -> Option<bool> {
        visual.read(|cx| {
            let host = shell.read(cx);
            host.modules()
                .sides
                .as_ref()
                .and_then(|s| s.default_open(Region::Left))
        })
    }

    #[gpui::test]
    fn restored_size_is_clamped(cx: &mut TestAppContext) {
        cx.update(routing::init);
        let memory = FakeMemory::new();
        cx.update(|cx| {
            memory.install(cx);
            // Smaller than the side minimum: the resizer's own limits win.
            remember(&key("size"), &10.0_f32, cx);
        });
        let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        let size = visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left));
        assert_eq!(size, Some(crate::shell::kit::modules::SIDE_REGION_MIN_SIZE));
    }

    #[gpui::test]
    fn a_wrong_shape_size_is_ignored(cx: &mut TestAppContext) {
        cx.update(routing::init);
        let memory = FakeMemory::new();
        cx.update(|cx| {
            memory.install(cx);
            remember(&key("size"), &"wide", cx);
        });
        let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        let size = visual.read(|cx| shell.read(cx).resized_inline_size(Region::Left));
        assert_eq!(size, None);
    }

    #[gpui::test]
    fn saved_open_state_wins_over_the_default(cx: &mut TestAppContext) {
        cx.update(routing::init);
        let memory = FakeMemory::new();
        cx.update(|cx| {
            memory.install(cx);
            remember(&key("open"), &false, cx);
        });
        let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        assert_eq!(sides_open(&shell, &mut visual), Some(false));
        // A restore is not written back, and the next change is.
        shell.update(&mut visual, |shell, cx| {
            assert!(shell.toggle_panel(Region::Left));
            cx.notify();
        });
        visual.run_until_parked_with_frame();
        let saved = visual.read(|cx| recall::<bool>(&key("open"), cx));
        assert_eq!(saved, Some(true));
    }

    #[gpui::test]
    fn a_dragged_size_is_saved(cx: &mut TestAppContext) {
        cx.update(routing::init);
        let memory = FakeMemory::new();
        cx.update(|cx| memory.install(cx));
        let (shell, mut visual) = test_shell(1000.0, 220.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        shell.update(&mut visual, |shell, cx| {
            shell.resize_region(Region::Left, px(300.0));
            cx.notify();
        });
        visual.run_until_parked_with_frame();
        let saved = visual.read(|cx| recall::<f32>(&key("size"), cx));
        assert_eq!(saved, Some(300.0));
    }

    #[test]
    fn a_shell_id_with_a_slash_is_one_segment() {
        let mut resize = crate::shell::kit::modules::Resize::new();
        resize.set_shell(ShellId::from_name("a/b"));
        let key = resize.fact_key(Region::Left, "size");
        assert_eq!(key.as_str(), "shell/a%2fb/left/size");
    }

    #[gpui::test]
    fn screens_have_separate_scroll_ids(cx: &mut TestAppContext) {
        let (one, two, plain) = cx.update(|cx| {
            let one: AnyView = cx.new(|_| TestPanel).into();
            let two: AnyView = cx.new(|_| TestPanel).into();
            let plain: AnyView = cx.new(|_| TestPanel).into();
            name_screen_view(&one, "app::Home");
            name_screen_view(&two, "app::Settings");
            (one, two, plain)
        });
        let mut content = crate::shell::kit::modules::Content::new().scroll(true);
        content.set_view(one);
        let first = content.scroll_id();
        content.set_view(two);
        let second = content.scroll_id();
        content.set_view(plain);
        assert_ne!(first, second);
        assert!(first.contains("app::Home") && second.contains("app::Settings"));
        assert_eq!(content.scroll_id().as_ref(), "greece-scroll-center");
    }

    struct Probe {
        seen: Rc<RefCell<Vec<Option<String>>>>,
    }

    impl Render for Probe {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let name = ActiveScreen::current().map(|n| n.to_string());
            self.seen.borrow_mut().push(name);
            div().size_full()
        }
    }

    struct Switcher {
        first: AnyView,
        second: AnyView,
        show_second: bool,
    }

    impl Render for Switcher {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let view = if self.show_second {
                &self.second
            } else {
                &self.first
            };
            div().size_full().child(view.clone())
        }
    }

    #[gpui::test]
    fn a_transition_renders_each_screen_in_its_own_scope(cx: &mut TestAppContext) {
        let seen_one = Rc::new(RefCell::new(Vec::new()));
        let seen_two = Rc::new(RefCell::new(Vec::new()));
        let (one, two) = cx.update(|cx| {
            let probe = |seen: &Rc<RefCell<Vec<Option<String>>>>, cx: &mut gpui::App| -> AnyView {
                cx.new(|_| Probe { seen: seen.clone() }).into()
            };
            let one = probe(&seen_one, cx);
            let two = probe(&seen_two, cx);
            let one: AnyView = cx.new(|_| ScreenScope::new("app::One", one)).into();
            let two: AnyView = cx.new(|_| ScreenScope::new("app::Two", two)).into();
            (one, two)
        });
        let window = cx.open_window(Size::new(px(400.0), px(300.0)), |_, _| Switcher {
            first: one,
            second: two,
            show_second: false,
        });
        let root = window.entity(cx).expect("window root");
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked_with_frame();
        root.update(&mut visual, |switcher, cx| {
            switcher.show_second = true;
            cx.notify();
        });
        visual.run_until_parked_with_frame();
        assert!(!seen_one.borrow().is_empty() && !seen_two.borrow().is_empty());
        assert!(
            seen_one
                .borrow()
                .iter()
                .all(|n| n.as_deref() == Some("app::One"))
        );
        assert!(
            seen_two
                .borrow()
                .iter()
                .all(|n| n.as_deref() == Some("app::Two"))
        );
        assert_eq!(ActiveScreen::current(), None);
    }
}
