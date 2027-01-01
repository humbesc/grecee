//! A line of text that fades out where there is no room.
//!
//! Responsibility: draw one line, fade its end when it is too long, and show
//! the full text in a tooltip.
//!
//! ```ignore
//! ClippedText::new("path", Msg::literal(long_path)).max_width(px(200.0));
//! ```
//!
//! Layer: none; the fade is painted only when the text is wider than the line,
//! and fades into [`ClippedText::fade_to`] (default `surface`), so set it to
//! the color behind the text. The text is plain
//! content with no role of its own; the tooltip carries the full text. Without
//! `max_width` the line fills its parent and the tooltip is always attached.

use gpui::prelude::*;
use gpui::{
    App, Background, Bounds, ElementId, Hsla, Pixels, SharedString, TextRun, Window, canvas, div,
    fill, linear_color_stop, linear_gradient, point, px, size as gsize,
};

use crate::components::overlay::Tooltip;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// A line that fades out where there is no room, in place of an ellipsis.
#[derive(IntoElement)]
pub struct ClippedText {
    id: ElementId,
    text: Msg,
    max_width: Option<Pixels>,
    fade_to: Option<Hsla>,
    color: Option<Hsla>,
}

impl ClippedText {
    /// Creates a clipped line showing `text`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            max_width: None,
            fade_to: None,
            color: None,
        }
    }

    /// Limits the line to this width. The tooltip then appears only when the
    /// text is wider.
    pub fn max_width(mut self, width: Pixels) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Sets the color the end of the line fades into. Default: `surface`.
    pub fn fade_to(mut self, color: Hsla) -> Self {
        self.fade_to = Some(color);
        self
    }

    /// Overrides the theme text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Width of `text` at `size` in the window's current font.
fn measure(window: &Window, text: &SharedString, size: Pixels) -> Pixels {
    let style = window.text_style();
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), size, &[run], None)
        .width
}

/// The strip at the right end of `bounds` to fade, or `None` when the text fits.
fn fade_bounds(bounds: Bounds<Pixels>, text_width: Pixels, fade: Pixels) -> Option<Bounds<Pixels>> {
    if text_width <= bounds.size.width {
        return None;
    }
    let width = fade.min(bounds.size.width);
    Some(Bounds::new(
        point(bounds.right() - width, bounds.origin.y),
        gsize(width, bounds.size.height),
    ))
}

/// Gradient from `color` at zero alpha to `color`. Starting from the same hue
/// keeps the blend free of a gray tint (transparent black would darken it).
fn fade_gradient(color: Hsla) -> Background {
    linear_gradient(
        90.0,
        linear_color_stop(Hsla { a: 0.0, ..color }, 0.0),
        linear_color_stop(color, 1.0),
    )
}

impl RenderOnce for ClippedText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = px(metrics.font_size_md);
        let text = self.text.resolve();
        let overflows = self
            .max_width
            .is_none_or(|max| measure(window, &text, size) > max);
        let fade_color = self.fade_to.unwrap_or(theme.surface);
        let text_width = measure(window, &text, size);
        let fade_width = px(metrics.spacing_5);
        // Painted only when the laid-out line is narrower than the text, so a
        // line that fits never shows a fade, with or without `max_width`.
        let fade = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                if let Some(area) = fade_bounds(bounds, text_width, fade_width) {
                    window.paint_quad(fill(area, fade_gradient(fade_color)));
                }
            },
        )
        .absolute()
        .size_full();

        let mut line = div()
            .id(self.id.clone())
            .relative()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(size)
            .text_color(self.color.unwrap_or(theme.text_primary))
            .child(text.clone());
        line = match self.max_width {
            Some(width) => line.max_w(width),
            None => line.w_full(),
        };
        line = line.child(fade);
        let tooltip_id = SharedString::from(format!("{}-tooltip", self.id));
        if overflows {
            Tooltip::with_id(tooltip_id, Msg::literal(text))
                .child(line)
                .into_any_element()
        } else {
            line.into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Bounds<Pixels> {
        Bounds::new(point(px(10.0), px(0.0)), gsize(px(100.0), px(20.0)))
    }

    #[test]
    fn no_fade_when_text_fits() {
        assert!(fade_bounds(line(), px(40.0), px(16.0)).is_none());
        assert!(fade_bounds(line(), px(100.0), px(16.0)).is_none());
    }

    #[test]
    fn fade_hugs_right_edge_when_text_overflows() {
        let area = fade_bounds(line(), px(300.0), px(16.0)).expect("overflows");
        assert_eq!(area.right(), line().right());
        assert_eq!(area.size.width, px(16.0));
    }
}
