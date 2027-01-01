//! Window chrome layered over the shell: title bar, dialogs, toasts, resize areas.

use crate::overlay::{AnyOverlay, Overlays};
use crate::toast::{self, ToastStack};
use gpui::{
    App as GpuiApp, Div, Entity, EntityId, ParentElement, SharedString, Styled, Window, div, px,
};

use super::resize::{client_resize_edges, client_resize_hit_area};
use super::shell_host::ShellHost;
use super::title_bar::{
    client_title_bar, client_title_bar_height, client_title_bar_visible, controls_only_overlay,
};
use crate::shell::TitleBarOptions;

/// Owns everything drawn above or around the active shell.
pub(super) struct ChromeLayer {
    pub(super) dialogs: Vec<Box<dyn AnyOverlay>>,
    overlays: Overlays,
    pub(super) toasts: Entity<ToastStack>,
    title: SharedString,
}

impl ChromeLayer {
    pub(super) fn new(
        dialogs: Vec<Box<dyn AnyOverlay>>,
        toasts: Entity<ToastStack>,
        title: SharedString,
    ) -> Self {
        Self {
            dialogs,
            overlays: Overlays::default(),
            toasts,
            title,
        }
    }

    pub(super) fn is_dialog_mounted(&self, entity_id: EntityId) -> bool {
        self.overlays.is_mounted(entity_id)
    }

    /// Height the client title bar takes from the shell, or zero.
    pub(super) fn content_top(&self, window: &Window, options: TitleBarOptions) -> gpui::Pixels {
        if client_title_bar_visible(window.window_decorations(), options) {
            client_title_bar_height(options)
        } else {
            px(0.0)
        }
    }

    /// Adds the client title bar, dialogs, toasts, resize areas and window controls.
    pub(super) fn layer(
        &mut self,
        mut root: Div,
        shells: &ShellHost,
        options: TitleBarOptions,
        window: &mut Window,
        cx: &mut GpuiApp,
    ) -> Div {
        let decorations = window.window_decorations();
        let show_client_title_bar = client_title_bar_visible(decorations, options);

        if show_client_title_bar {
            let platform_title = window.window_title();
            let title = if platform_title.is_empty() {
                self.title.clone()
            } else {
                SharedString::from(platform_title)
            };
            let custom_title_bar = shells
                .active_shell()
                .map(|shell| shell.title_bar_content(cx))
                .unwrap_or_default();

            root = root.child(client_title_bar(
                title,
                custom_title_bar,
                options,
                window.window_controls(),
                decorations,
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

        let footing = shells
            .active_shell()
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
            root = root.child(client_resize_hit_area(edge, decorations));
        }

        // Window controls sit above the resize handles so the top-right
        // corner handle never swallows clicks meant for them.
        if options.controls_only || show_client_title_bar && !options.integrated_controls {
            root = root.child(controls_only_overlay(
                options,
                window.window_controls(),
                decorations,
                cx,
            ));
        }

        root
    }
}
