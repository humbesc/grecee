//! Application-level wiring.
//!
//! The full `App` builder arrives with the root entity and screen lifecycle.
//! For now this module owns the standard GPUI navigation action handlers.

use crate::routing;
use gpui::{App, actions};

actions!(gpui, [NavigateBack, NavigateForward]);

/// Registers the standard GPUI navigation actions on `cx`.
///
/// `NavigateBack` and `NavigateForward` drive the global [`routing::Router`].
/// The router global must be installed (see [`routing::init`]) before these
/// actions are dispatched.
pub fn register_navigation_actions(cx: &mut App) {
    cx.on_action(|_: &NavigateBack, cx| {
        routing::back(cx);
    })
    .on_action(|_: &NavigateForward, cx| {
        routing::forward(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::{AnyRoute, Route, RouteKey, Router};
    use gpui::TestAppContext;
    use std::any::Any;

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

    fn current(cx: &gpui::App) -> Option<TestRoute> {
        Router::read(cx)
            .current()
            .and_then(|route| route.downcast_ref::<TestRoute>())
            .cloned()
    }

    #[gpui::test]
    fn navigation_actions_call_router(cx: &mut TestAppContext) {
        cx.update(|cx| {
            routing::init(cx);
            register_navigation_actions(cx);

            routing::navigate(TestRoute::Home, cx);
            routing::navigate(TestRoute::Detail, cx);
            assert_eq!(current(cx), Some(TestRoute::Detail));

            cx.dispatch_action(&NavigateBack);
            assert_eq!(current(cx), Some(TestRoute::Home));

            cx.dispatch_action(&NavigateForward);
            assert_eq!(current(cx), Some(TestRoute::Detail));
        });
    }

    #[gpui::test]
    fn navigation_actions_are_noops_at_boundaries(cx: &mut TestAppContext) {
        cx.update(|cx| {
            routing::init(cx);
            register_navigation_actions(cx);
            routing::navigate(TestRoute::Home, cx);

            cx.dispatch_action(&NavigateBack);
            assert_eq!(current(cx), Some(TestRoute::Home));

            cx.dispatch_action(&NavigateForward);
            assert_eq!(current(cx), Some(TestRoute::Home));
        });
    }
}
