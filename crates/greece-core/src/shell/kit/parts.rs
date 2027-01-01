//! What a layout can place.

use crate::room::{AppWidth, Room};
use gpui::{AnyElement, App, Edges, IntoElement, Pixels, Window, div};

/// The elements of the modules a shell has, ready to place.
///
/// Each accessor hands out its element once. A second call returns an empty
/// element (or `None`), so a layout cannot draw a module twice.
pub struct Parts {
    pub(super) content: Option<AnyElement>,
    pub(super) nav: Option<AnyElement>,
    pub(super) left: Option<AnyElement>,
    pub(super) right: Option<AnyElement>,
    pub(super) overlays: Vec<AnyElement>,
    pub(super) footing: Option<AnyElement>,
    pub(super) floating: Option<AnyElement>,
    pub(super) room: Room,
    pub(super) app_width: AppWidth,
    pub(super) insets: Edges<Pixels>,
}

impl Parts {
    /// Parts with nothing in them. The host fills what the shell has; tests and
    /// previews fill them with the `with_*` methods.
    pub fn new(room: Room, app_width: AppWidth, insets: Edges<Pixels>) -> Self {
        Self {
            content: None,
            nav: None,
            left: None,
            right: None,
            overlays: Vec::new(),
            footing: None,
            floating: None,
            room,
            app_width,
            insets,
        }
    }

    /// Sets the content element.
    pub fn with_content(mut self, element: AnyElement) -> Self {
        self.content = Some(element);
        self
    }

    /// Sets the nav element.
    pub fn with_nav(mut self, element: AnyElement) -> Self {
        self.nav = Some(element);
        self
    }

    /// Sets the inline Left panel element.
    pub fn with_left(mut self, element: AnyElement) -> Self {
        self.left = Some(element);
        self
    }

    /// Sets the inline Right panel element.
    pub fn with_right(mut self, element: AnyElement) -> Self {
        self.right = Some(element);
        self
    }

    /// Sets the footing element.
    pub fn with_footing(mut self, element: AnyElement) -> Self {
        self.footing = Some(element);
        self
    }

    /// Sets the floating element.
    pub fn with_floating(mut self, element: AnyElement) -> Self {
        self.floating = Some(element);
        self
    }

    /// The content slot.
    pub fn content(&mut self) -> AnyElement {
        self.content
            .take()
            .unwrap_or_else(|| div().into_any_element())
    }

    /// The navigation, when the shell has one and it is active.
    pub fn nav(&mut self) -> Option<AnyElement> {
        self.nav.take()
    }

    /// The inline Left panel, when it is shown inline.
    pub fn left(&mut self) -> Option<AnyElement> {
        self.left.take()
    }

    /// The inline Right panel, when it is shown inline.
    pub fn right(&mut self) -> Option<AnyElement> {
        self.right.take()
    }

    /// Side panels in overlay mode. Place them above the content.
    pub fn overlays(&mut self) -> Vec<AnyElement> {
        std::mem::take(&mut self.overlays)
    }

    /// The footing row, when the shell has one and it is shown.
    pub fn footing(&mut self) -> Option<AnyElement> {
        self.footing.take()
    }

    /// The floating region, when the shell has one and it is shown.
    pub fn floating(&mut self) -> Option<AnyElement> {
        self.floating.take()
    }

    /// Width class of the content area.
    pub fn room(&self) -> Room {
        self.room
    }

    /// Width class of the window.
    pub fn app_width(&self) -> AppWidth {
        self.app_width
    }

    /// Space the side panels and footing claim.
    pub fn insets(&self) -> Edges<Pixels> {
        self.insets
    }
}

/// Window and app access while composing.
pub struct ShellCx<'a> {
    /// The window being drawn.
    pub window: &'a mut Window,
    /// The app.
    pub app: &'a mut App,
}
