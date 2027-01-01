//! Accessibility tests for the text and media group.

use gpui::{
    Context, ImageFrame, ImageSource, IntoElement, ParentElement, Render, Role, Styled,
    TestAppContext, Window, div, px,
};
use greece_ui::{Avatar, ClippedText, Icon, Image, Label, Msg, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let frame = ImageFrame::from_bgra(1, 1, vec![0, 0, 0, 255], Default::default())
            .expect("valid test image");
        let image = std::sync::Arc::new(gpui::RenderImage::from_frames([frame]));
        div()
            .flex()
            .flex_col()
            .child(
                Label::new(Msg::literal("3"))
                    .id("badge")
                    .spoken(Msg::literal("3 unread")),
            )
            .child(Label::new(Msg::literal("Plain")).id("plain").faint())
            .child(
                Icon::new("icons/star.svg")
                    .id("star")
                    .alt(Msg::literal("Star")),
            )
            .child(
                Image::new(ImageSource::Render(image.clone()))
                    .id("pic")
                    .alt(Msg::literal("Picture")),
            )
            .child(Avatar::new("ada", Msg::literal("Ada Lovelace")))
            .child(Avatar::new("img", Msg::literal("Bob")).image(ImageSource::Render(image)))
            .child(
                div().w(px(100.0)).child(
                    ClippedText::new("clip", Msg::literal("A long line that will not fit"))
                        .max_width(px(100.0)),
                ),
            )
    }
}

#[test]
fn text_and_media_are_named() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);
    for (role, label) in [
        (Role::Label, "3 unread"),
        (Role::Label, "Plain"),
        (Role::Image, "Star"),
        (Role::Image, "Picture"),
        (Role::Image, "Ada Lovelace"),
        (Role::Image, "Bob"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
