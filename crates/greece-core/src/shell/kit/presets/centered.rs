//! A centered column, for onboarding and focused screens.

use gpui::{IntoElement, ParentElement, Pixels, Styled, div};

use crate::shell::kit::ShellSpec;
use crate::shell::kit::modules::{Content, TitleBar};

/// Content in a column at most `max_width` wide, centered in the window.
pub fn centered(max_width: Pixels) -> ShellSpec {
    ShellSpec::new("Centered")
        .title_bar(TitleBar::controls_only())
        .content(Content::new().scroll(true))
        .compose(move |parts, _cx| {
            div()
                .size_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(max_width)
                        .h_full()
                        .child(parts.content()),
                )
                .into_any_element()
        })
}
