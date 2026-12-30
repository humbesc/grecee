//! Application orchestration, routing, shell, screen, store, and motion
//! primitives for the Greece framework.

pub mod app;
pub mod layout;
pub mod room;
pub mod routing;
pub mod shell;

pub use app::{NavigateBack, NavigateForward};
pub use gpui;
pub use layout::{GpuiContextExt, LayoutContext};
pub use room::{Breakpoints, Room};
pub use routing::{
    AnyRoute, NavigationEvent, Route, RouteKey, RouteRegistration, Router, RouterHandle, amend,
    back, can_go_back, can_go_forward, forward, navigate, replace,
};
pub use shell::{
    BehaviorMap, Footing, FullscreenShell, Panel, PanelSpring, Region, RegionBehavior,
    RegionGeometry, Shell, ShellGeometry, ShellId, TitleBarOptions, WorkspaceShell,
};

#[cfg(test)]
mod tests {
    #[test]
    fn gpui_test_support_is_available() {
        fn assert_type<T>() {}

        assert_type::<gpui::TestAppContext>();
    }
}
