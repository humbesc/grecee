//! Dialog overlays and their per-frame mount lifecycle.
//!
//! Dialogs implement [`Overlay`] and are registered with
//! [`App::dialog`](crate::app::App::dialog). [`Overlays`] tracks which dialog
//! entities were drawn during the previous frame so a dialog that closes stays
//! mounted for exactly one additional frame, giving it a chance to return
//! focus before it disappears.

use gpui::{AnyView, App, Entity, EntityId, Render, Window};
use std::collections::HashSet;

/// A renderable dialog whose visibility is controlled by [`Overlay::open`].
pub trait Overlay: Render {
    /// Whether the dialog should be mounted this frame.
    fn open(&self, window: &Window, cx: &App) -> bool;

    /// Stacking layer. Higher layers are drawn later, above lower layers.
    fn layer(&self) -> usize {
        0
    }
}

/// Type-erased dialog operations used by the root's render pass.
pub trait AnyOverlay: 'static {
    /// Whether the dialog should be mounted this frame.
    fn open(&self, window: &Window, cx: &App) -> bool;
    /// Stacking layer for this frame.
    fn layer(&self, cx: &App) -> usize;
    /// Stable entity identity.
    fn entity_id(&self) -> EntityId;
    /// Renderable view for this dialog.
    fn view(&self) -> AnyView;
}

impl<V: Overlay> AnyOverlay for Entity<V> {
    fn open(&self, window: &Window, cx: &App) -> bool {
        self.read(cx).open(window, cx)
    }

    fn layer(&self, cx: &App) -> usize {
        self.read(cx).layer()
    }

    fn entity_id(&self) -> EntityId {
        Entity::entity_id(self)
    }

    fn view(&self) -> AnyView {
        AnyView::from(self.clone())
    }
}

/// Conversion into a type-erased dialog registration.
///
/// Implemented for `Entity<V>` where `V: Overlay`, for already-erased
/// [`AnyOverlay`] values, and for plain [`AnyView`]s. Plain views are treated
/// as always-open dialogs, which preserves the original `App::dialog` API for
/// callers that do not need open/close lifecycle handling.
pub trait IntoDialog {
    /// Converts the value into a type-erased dialog.
    fn into_dialog(self) -> Box<dyn AnyOverlay>;
}

impl<V: Overlay> IntoDialog for Entity<V> {
    fn into_dialog(self) -> Box<dyn AnyOverlay> {
        Box::new(self)
    }
}

impl IntoDialog for Box<dyn AnyOverlay> {
    fn into_dialog(self) -> Box<dyn AnyOverlay> {
        self
    }
}

struct AlwaysOnDialog {
    view: AnyView,
    entity_id: EntityId,
}

impl AnyOverlay for AlwaysOnDialog {
    fn open(&self, _window: &Window, _cx: &App) -> bool {
        true
    }

    fn layer(&self, _cx: &App) -> usize {
        0
    }

    fn entity_id(&self) -> EntityId {
        self.entity_id
    }

    fn view(&self) -> AnyView {
        self.view.clone()
    }
}

impl IntoDialog for AnyView {
    fn into_dialog(self) -> Box<dyn AnyOverlay> {
        let entity_id = self.entity_id();
        Box::new(AlwaysOnDialog {
            view: self,
            entity_id,
        })
    }
}

/// Stable-sort helper used by the mount pass.
///
/// `sort_by_key` is stable, so dialogs with equal layers keep registration
/// order while distinct layers are rendered strictly ascending.
pub(crate) fn sort_by_layer<T>(items: &mut [(usize, T)]) {
    items.sort_by_key(|(layer, _)| *layer);
}

/// Per-frame dialog mount state.
#[derive(Default)]
pub struct Overlays {
    /// Entities mounted during the previous frame.
    pub drawn: HashSet<EntityId>,
    /// Entities mounted by the most recent render pass, including the
    /// one-frame grace period after a dialog closes.
    mounted: HashSet<EntityId>,
}

impl Overlays {
    /// Returns whether an entity should be drawn this frame.
    ///
    /// An entity that was drawn while open is kept for exactly one additional
    /// frame after `open` becomes false, then removed.
    pub fn should_mount(&mut self, entity_id: EntityId, open: bool) -> bool {
        if open {
            self.drawn.insert(entity_id);
            true
        } else {
            self.drawn.remove(&entity_id)
        }
    }

    /// Mounts a typed overlay for this frame.
    pub fn mount<V: Overlay>(
        &mut self,
        overlay: &Entity<V>,
        window: &Window,
        cx: &App,
    ) -> Option<AnyView> {
        self.mount_any(overlay, window, cx)
    }

    /// Mounts a type-erased overlay for this frame.
    pub fn mount_any(
        &mut self,
        overlay: &dyn AnyOverlay,
        window: &Window,
        cx: &App,
    ) -> Option<AnyView> {
        let open = overlay.open(window, cx);
        let entity_id = overlay.entity_id();
        if self.should_mount(entity_id, open) {
            self.mounted.insert(entity_id);
            Some(overlay.view())
        } else {
            self.mounted.remove(&entity_id);
            None
        }
    }

    /// Returns whether `entity_id` was mounted by the most recent render pass.
    pub fn is_mounted(&self, entity_id: EntityId) -> bool {
        self.mounted.contains(&entity_id)
    }

    /// Mounts every dialog and returns them in ascending layer order.
    pub fn mount_all<'a>(
        &mut self,
        overlays: impl IntoIterator<Item = &'a dyn AnyOverlay>,
        window: &Window,
        cx: &App,
    ) -> Vec<AnyView> {
        let mut mounted = Vec::new();
        for overlay in overlays {
            let layer = overlay.layer(cx);
            if let Some(view) = self.mount_any(overlay, window, cx) {
                mounted.push((layer, view));
            }
        }
        sort_by_layer(&mut mounted);
        mounted.into_iter().map(|(_, view)| view).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, IntoElement, Render, TestAppContext, div};
    use proptest::prelude::*;

    struct TestDialog {
        open: bool,
        layer: usize,
    }

    impl Render for TestDialog {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    impl Overlay for TestDialog {
        fn open(&self, _window: &Window, _cx: &App) -> bool {
            self.open
        }

        fn layer(&self) -> usize {
            self.layer
        }
    }

    #[test]
    fn one_frame_grace_after_open_turns_false() {
        let mut overlays = Overlays::default();
        let id = EntityId::from(1_u64);

        assert!(
            !overlays.should_mount(id, false),
            "never-open dialog stays hidden"
        );
        assert!(overlays.should_mount(id, true), "open dialog mounts");
        assert!(
            overlays.should_mount(id, false),
            "first closed frame is the grace frame"
        );
        assert!(
            !overlays.should_mount(id, false),
            "second closed frame unmounts"
        );
        assert!(
            !overlays.should_mount(id, false),
            "subsequent closed frames stay hidden"
        );
    }

    #[test]
    fn reopening_after_grace_mounts_again() {
        let mut overlays = Overlays::default();
        let id = EntityId::from(2_u64);

        assert!(overlays.should_mount(id, true));
        assert!(overlays.should_mount(id, false));
        assert!(!overlays.should_mount(id, false));
        assert!(overlays.should_mount(id, true));
        assert!(overlays.drawn.contains(&id));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        // Feature: greece-framework, Property 5: Dialog stacking order
        #[test]
        fn dialog_stacking_order_is_strictly_ascending(
            layers in prop::collection::hash_set(0usize..10_000, 1..24),
        ) {
            // Registration order is arbitrary; the layer values are distinct.
            let mut mounted: Vec<(usize, usize)> = layers
                .iter()
                .copied()
                .enumerate()
                .map(|(registration, layer)| (layer, registration))
                .collect();
            sort_by_layer(&mut mounted);

            let order: Vec<usize> = mounted.iter().map(|(layer, _)| *layer).collect();
            let mut expected = order.clone();
            expected.sort_unstable();
            prop_assert_eq!(&order, &expected);
            prop_assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
        }
    }

    #[gpui::test]
    fn mounted_dialogs_are_sorted_by_layer(cx: &mut TestAppContext) {
        let low = cx.update(|cx| {
            cx.new(|_| TestDialog {
                open: true,
                layer: 1,
            })
        });
        let high = cx.update(|cx| {
            cx.new(|_| TestDialog {
                open: true,
                layer: 10,
            })
        });
        let middle = cx.update(|cx| {
            cx.new(|_| TestDialog {
                open: true,
                layer: 5,
            })
        });
        let closed = cx.update(|cx| {
            cx.new(|_| TestDialog {
                open: false,
                layer: 0,
            })
        });

        let mut window = cx.add_empty_window();
        window.update(|window, cx| {
            let mut overlays = Overlays::default();
            let dialogs: Vec<&dyn AnyOverlay> = vec![&high, &low, &closed, &middle];
            let mounted = overlays.mount_all(dialogs, window, cx);
            let ids: Vec<EntityId> = mounted.iter().map(|view| view.entity_id()).collect();
            assert_eq!(
                ids,
                vec![low.entity_id(), middle.entity_id(), high.entity_id()]
            );
        });
    }

    #[gpui::test]
    fn mount_returns_one_grace_frame_for_real_entities(cx: &mut TestAppContext) {
        let dialog = cx.update(|cx| {
            cx.new(|_| TestDialog {
                open: true,
                layer: 0,
            })
        });
        let mut window = cx.add_empty_window();
        window.update(|window, cx| {
            let mut overlays = Overlays::default();
            assert!(overlays.mount(&dialog, window, cx).is_some());

            dialog.update(cx, |dialog, _| dialog.open = false);
            assert!(
                overlays.mount(&dialog, window, cx).is_some(),
                "closed dialog remains for one grace frame"
            );
            assert!(overlays.mount(&dialog, window, cx).is_none());
        });
    }
}
