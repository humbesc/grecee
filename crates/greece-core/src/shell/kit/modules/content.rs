//! The content module: the Center slot that shows the current screen.

use gpui::{AnyElement, AnyView, IntoElement, ParentElement, Pixels, SharedString, Styled, div};
use greece_ui::ScrollArea;
use greece_ui::blocks::shrink_cell;
use greece_ui::ui_memory::UiScope;

/// The Center slot.
///
/// With [`Content::scroll`] the view sits in a scroll area of its own, so the
/// shell root can stay clipped. Without it the view is placed as is.
pub struct Content {
    view: Option<AnyView>,
    /// Name of the screen `view` shows, when it is one.
    screen: Option<SharedString>,
    center: Option<AnyView>,
    scroll: bool,
    max_width: Option<Pixels>,
    padding: Option<Pixels>,
}

impl Default for Content {
    fn default() -> Self {
        Self::new()
    }
}

impl Content {
    /// An empty content slot that does not scroll.
    pub fn new() -> Self {
        Self {
            view: None,
            screen: None,
            center: None,
            scroll: false,
            max_width: None,
            padding: None,
        }
    }

    /// Wraps the view in a scroll area.
    pub fn scroll(mut self, scroll: bool) -> Self {
        self.scroll = scroll;
        self
    }

    /// Caps the content width and centers it.
    pub fn max_width(mut self, max_width: Pixels) -> Self {
        self.max_width = Some(max_width);
        self
    }

    /// Adds padding around the view.
    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the current view.
    pub fn set_view(&mut self, view: AnyView) {
        self.screen = crate::screen::screen_view_name(&view);
        self.view = Some(view);
    }

    /// Sets a view that replaces the current one (the Center region panel).
    pub fn set_center(&mut self, view: Option<AnyView>) {
        self.center = view;
    }

    /// The view that will be drawn: the Center panel, else the current view.
    pub fn view(&self) -> Option<&AnyView> {
        self.center.as_ref().or(self.view.as_ref())
    }

    /// Draws the slot.
    pub fn render(&self) -> AnyElement {
        let view = self.view().cloned();
        if !self.scroll {
            let element =
                view.map_or_else(|| div().into_any_element(), IntoElement::into_any_element);
            return self.wrap(element);
        }
        let mut center = shrink_cell().min_h_0().h_full();
        if let Some(view) = view {
            // Each screen has its own scroll handle and saved offset (8.7). The
            // scope is held while the area is built, where it reads its key.
            let _scope = self.screen.as_ref().map(|name| UiScope::enter(name));
            center = center.child(
                ScrollArea::new(self.scroll_id())
                    .keyboard(false)
                    .size_full()
                    .child(self.wrap(view.into_any_element())),
            );
        }
        center.into_any_element()
    }

    /// `greece-scroll-center`, plus the screen name when the view is a screen.
    pub(crate) fn scroll_id(&self) -> SharedString {
        match &self.screen {
            Some(name) => SharedString::from(format!("greece-scroll-center:{name}")),
            None => SharedString::from("greece-scroll-center"),
        }
    }

    /// Applies `padding` and `max_width` around `element`.
    fn wrap(&self, element: AnyElement) -> AnyElement {
        if self.padding.is_none() && self.max_width.is_none() {
            return element;
        }
        let mut column = div().size_full();
        if let Some(padding) = self.padding {
            column = column.p(padding);
        }
        if let Some(max_width) = self.max_width {
            column = column.max_w(max_width).mx_auto();
        }
        column.child(element).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_panel_replaces_the_current_view() {
        let content = Content::new();
        assert!(content.view().is_none());
    }

    #[test]
    fn builders_set_options() {
        let content = Content::new().scroll(true).max_width(gpui::px(600.0));
        assert!(content.scroll);
        assert_eq!(content.max_width, Some(gpui::px(600.0)));
    }
}
