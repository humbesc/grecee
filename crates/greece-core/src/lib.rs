//! Application orchestration, routing, shell, screen, store, and motion
//! primitives for the Greece framework.

extern crate self as greece_core;

pub mod app;
pub mod bar;
pub mod io;
pub mod layout;
pub mod motion;
pub mod nav;
pub mod overlay;
pub mod persistence;
pub mod room;
pub mod routing;
pub mod screen;
pub mod shell;
pub mod store;
pub mod toast;

pub use app::{
    AnyShell, App, AppConfig, DEFAULT_MIN_SIZE, EmptyScreen, IoHandle, NavigateBack,
    NavigateForward, OverlayStack, Reload, Root, RootHandle, ShellHandle, ToastLayer,
    clear_ftl_dir_loader, destroy_screen, load_ftl_dir, register_navigation_actions,
    set_ftl_dir_loader,
};
pub use bar::{BarContent, BarItem, BarOverflow};
pub use gpui;
pub use io::Io;
pub use layout::{GpuiContextExt, LayoutContext};
#[allow(deprecated)]
pub use motion::LayoutProperty;
pub use motion::{
    DEFAULT_DAMPING, DEFAULT_EFFECT_DURATION, DEFAULT_STIFFNESS, DEFAULT_THRESHOLD, Entrance, Exit,
    MotionPace, MotionSettings, ReduceMotion, Smooth, SmoothProperty, Spring, Sprung,
    crossfade_opacity, request_frame_if_needed, set_motion_pace, set_reduce_motion,
};
pub use nav::{
    NavBarModel, NavBarRenderer, NavEntry, NavGroup, NavIcon, NavMetadata, NavRegistry,
    RouteFactory, clear_nav_bar_renderer_factory, set_nav_bar_renderer_factory,
};
pub use overlay::{AnyOverlay, IntoDialog, Overlay, Overlays};
pub use persistence::{
    Envelope, FileStorage, MemoryStorage, Persist, PersistError, Scope, Storage, StorageError,
    StoreKey, reset as reset_persisted, save as save_persisted, save_all as save_all_persisted,
    set_user as set_persistence_user,
};
pub use room::{AppWidth, Breakpoints, Room, Steady};
pub use routing::{
    AnyRoute, NavigationEvent, Route, RouteKey, RouteRegistration, Router, RouterHandle, amend,
    back, can_go_back, can_go_forward, forward, navigate, navigate_boxed, replace,
};
pub use screen::{Screen, ScreenHandle, ScreenLifecycle, ScreenReg};
pub use serde;
pub use serde_json;
pub use shell::{
    BehaviorMap, Footing, FullscreenShell, MIN_CONTENT_GUTTER, Panel, PanelSpring, Region,
    RegionBehavior, RegionEdge, RegionGeometry, RegionOverrides, RegionResize, RegionResizer,
    ResizeHandleStyle, Shell, ShellCapabilities, ShellChrome, ShellContent, ShellFooting,
    ShellGeometry, ShellId, ShellRegions, ShellResponsive, TitleBarOptions, WorkspaceShell,
};
pub use store::{
    SessionEndEmitter, SessionEndEvent, SessionEndHandle, SessionEndHooks, Store, StoreDef,
    StoreEntity, end_session, init_session, init_store, init_stores, store_initialization_order,
    topological_order,
};
pub use toast::{
    DEFAULT_TOAST_DURATION, Toast, ToastHandle, ToastStack, init_toasts, toast_bottom_offset,
};

#[cfg(test)]
mod tests {
    #[test]
    fn gpui_test_support_is_available() {
        fn assert_type<T>() {}

        assert_type::<gpui::TestAppContext>();
    }
}
