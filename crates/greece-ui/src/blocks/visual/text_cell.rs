//! Visual block `TextCell`: a label cell that shrinks and truncates.
//!
//! Responsibility: one function for `flex_1 + min_w_0 + truncate`, so a long
//! label never widens its parent (the missing `min_w_0` was a real bug in
//! three places). It also holds [`widest_of`] sizing and [`initials`].

use gpui::prelude::*;
use gpui::{Div, IntoElement, SharedString, div, px};

/// A cell that takes the free width, shrinks below its content and cuts the
/// text with an ellipsis.
pub fn text_cell(child: impl IntoElement) -> Div {
    shrink_cell().truncate().child(child)
}

/// The sizing half of [`text_cell`]: takes the free width and can shrink
/// below its content. It does not truncate, so a container (a shell row or
/// bar) keeps wrapping text inside it, which `truncate` would switch off for
/// every descendant.
pub fn shrink_cell() -> Div {
    div().flex_1().min_w_0()
}

/// A cell as wide as the widest of `labels`, showing `shown`.
///
/// Every label is laid out invisibly at zero height, so changing `shown`
/// never resizes the cell. It still shrinks under a narrow parent.
pub fn widest_of(
    shown: impl Into<SharedString>,
    labels: impl IntoIterator<Item = SharedString>,
) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .children(labels.into_iter().map(|label| {
            div()
                .invisible()
                .h(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(label)
        }))
        .child(div().w_full().truncate().child(shown.into()))
}

/// The initials of `name`: the first letter of its first and last words,
/// upper-cased. One word gives one letter; a blank name gives `?`.
pub fn initials(name: &str) -> SharedString {
    let mut words = name.split_whitespace().filter_map(|w| w.chars().next());
    let first = words.next();
    let last = words.next_back();
    let letters: String = first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect();
    if letters.is_empty() { "?".into() } else { letters.into() }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext, VisualTestContext, Window};

    use super::*;

    #[test]
    fn initials_cases() {
        assert_eq!(initials("").as_ref(), "?");
        assert_eq!(initials("   ").as_ref(), "?");
        assert_eq!(initials("ada").as_ref(), "A");
        assert_eq!(initials("ada lovelace").as_ref(), "AL");
        assert_eq!(initials("  grace   brewster  hopper ").as_ref(), "GH");
        assert_eq!(initials("élan vital").as_ref(), "ÉV");
    }

    struct Host;

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .debug_selector(|| "parent".into())
                .w(px(120.0))
                .flex()
                .child(text_cell("a very long label that cannot possibly fit in the parent"))
        }
    }

    #[test]
    fn long_label_does_not_widen_parent() {
        let mut cx = TestAppContext::single();
        let window = cx.add_window(|_, _| Host);
        let mut vcx = VisualTestContext::from_window(window.into(), &cx);
        for _ in 0..2 {
            vcx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            });
        }
        let b = vcx.debug_bounds("parent").expect("parent laid out");
        assert_eq!(b.size.width, px(120.0));
    }
}
