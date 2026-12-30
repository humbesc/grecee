//! Navigation actions and their global handlers.

use crate::routing;
use gpui::{App as GpuiApp, actions};

use super::root::Root;

actions!(gpui, [NavigateBack, NavigateForward]);
actions!(greece, [Reload]);
/// Registers the standard GPUI navigation actions on `cx`.
///
/// `NavigateBack` and `NavigateForward` drive the global [`routing::Router`].
/// `Reload` calls [`Screen::refresh`](crate::screen::Screen::refresh) on the active
/// screen unless it is loading.
pub fn register_navigation_actions(cx: &mut GpuiApp) {
    cx.on_action(|_: &NavigateBack, cx| {
        routing::back(cx);
    })
    .on_action(|_: &NavigateForward, cx| {
        routing::forward(cx);
    })
    .on_action(|_: &Reload, cx| {
        if let Some(root) = Root::try_global(cx) {
            root.update(cx, |root, cx| root.reload(cx));
        }
    });
}
