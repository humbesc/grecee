//! Demos of the Text and media group (owner: agent 15).
//!
//! One demo per component with the states of plan 14.8: every variant, a long
//! and a short case, a busy background where text sits on one, and a note.
//! None of these components is interactive, so there is no keyboard or live
//! readout; the notes say so.

use std::sync::Arc;

use greece::gpui::{
    AnyElement, App, ImageFrame, ImageSource, IntoElement, ParentElement, RenderImage, Styled,
    Window, div, px,
};
use greece::{
    Avatar, AvatarSize, ClippedText, Icon, IconSize, Image, Label, LabelSize, Msg,
    ThemeContextExt as _,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Text,
        status: DONE,
        agent: 15,
        demo,
    };
    vec![
        entry("Label", label),
        entry("ClippedText", clipped_text),
        entry("Icon", icon),
        entry("Image", image),
        entry("Avatar", avatar),
    ]
}

/// A one-pixel image of the accent color, stretched by the component.
fn swatch(cx: &App) -> ImageSource {
    let accent = cx.theme().accent;
    let rgba = accent.to_rgb();
    let byte = |v: f32| (v * 255.0) as u8;
    let frame = ImageFrame::from_bgra(
        1,
        1,
        vec![byte(rgba.b), byte(rgba.g), byte(rgba.r), 255],
        Default::default(),
    )
    .expect("valid one-pixel image");
    ImageSource::Render(Arc::new(RenderImage::from_frames([frame])))
}

fn label(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let sample = || Msg::key("gallery-text-sample");
    let sizes = StateRow::new()
        .state("Xs", Label::new(sample()).id("l-xs").sized(LabelSize::Xs))
        .state("Sm", Label::new(sample()).id("l-sm").sized(LabelSize::Sm))
        .state("Md", Label::new(sample()).id("l-md"))
        .state("Lg", Label::new(sample()).id("l-lg").sized(LabelSize::Lg))
        .state("Xl", Label::new(sample()).id("l-xl").sized(LabelSize::Xl))
        .state(
            "Title",
            Label::new(sample()).id("l-title").sized(LabelSize::Title),
        );
    let states = StateRow::new()
        .state(
            "gallery-text-state-default",
            Label::new(sample()).id("l-default"),
        )
        .state(
            "gallery-text-state-faint",
            Label::new(sample()).id("l-faint").faint(),
        )
        .state(
            "gallery-text-state-emphasized",
            Label::new(sample()).id("l-emph").emphasized(),
        )
        .state(
            "gallery-text-state-disabled",
            Label::new(sample()).id("l-dis").disabled(true),
        )
        .state(
            "gallery-text-state-spoken",
            Label::new("gallery-text-spoken-visible")
                .id("l-spoken")
                .spoken("gallery-text-spoken-read"),
        )
        .state(
            "gallery-text-state-short",
            Label::new("gallery-text-sample-short").id("l-short"),
        )
        .state(
            "gallery-text-state-long",
            div()
                .w(px(320.0))
                .child(Label::new("gallery-text-sample-long").id("l-long")),
        );
    DemoFrame::new("Label", DONE)
        .child(states)
        .child(sizes)
        .child(Note::new("gallery-text-note-label"))
        .into_any_element()
}

fn clipped_text(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let boxed = |child: ClippedText| div().w(px(220.0)).child(child);
    let states = StateRow::new()
        .state(
            "gallery-text-state-fits",
            boxed(ClippedText::new("ct-fits", "gallery-text-sample-short").max_width(px(200.0))),
        )
        .state(
            "gallery-text-state-clipped",
            boxed(ClippedText::new("ct-clipped", "gallery-text-sample-long").max_width(px(200.0))),
        )
        .state(
            "gallery-text-state-short",
            boxed(ClippedText::new("ct-short", "gallery-text-sample-short")),
        )
        .state(
            "gallery-text-state-long",
            boxed(ClippedText::new("ct-long", "gallery-text-sample-long")),
        );
    DemoFrame::new("ClippedText", DONE)
        .child(states)
        .child(Note::new("gallery-text-note-clipped"))
        .into_any_element()
}

fn icon(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let star = || Icon::new("icons/star.svg").alt("gallery-text-alt-icon");
    let states = StateRow::new()
        .state("Sm", star().id("i-sm").sized(IconSize::Sm))
        .state("Md", star().id("i-md"))
        .state("Lg", star().id("i-lg").sized(IconSize::Lg))
        .state(
            "gallery-text-state-surface",
            SurfaceStage::new().child(star().id("i-stage").sized(IconSize::Lg)),
        );
    DemoFrame::new("Icon", DONE)
        .child(states)
        .child(Note::new("gallery-text-note-icon"))
        .into_any_element()
}

fn image(_window: &mut Window, cx: &mut App) -> AnyElement {
    let alt = "gallery-text-alt-image";
    let states = StateRow::new()
        .state(
            "gallery-text-state-small",
            Image::new(swatch(cx)).id("im-sm").size(px(32.0)).alt(alt),
        )
        .state(
            "gallery-text-state-medium",
            Image::new(swatch(cx)).id("im-md").size(px(64.0)).alt(alt),
        )
        .state(
            "gallery-text-state-large",
            Image::new(swatch(cx))
                .id("im-lg")
                .width(px(160.0))
                .height(px(48.0))
                .alt(alt),
        );
    DemoFrame::new("Image", DONE)
        .child(states)
        .child(Note::new("gallery-text-note-image"))
        .into_any_element()
}

fn avatar(_window: &mut Window, cx: &mut App) -> AnyElement {
    let name = || Msg::key("gallery-text-name");
    let states = StateRow::new()
        .state(
            "gallery-text-state-small",
            Avatar::new("av-sm", name()).size(AvatarSize::Sm),
        )
        .state("gallery-text-state-medium", Avatar::new("av-md", name()))
        .state(
            "gallery-text-state-large",
            Avatar::new("av-lg", name()).size(AvatarSize::Lg),
        )
        .state(
            "gallery-text-state-square",
            Avatar::new("av-sq", name()).square(),
        )
        .state(
            "gallery-text-state-short",
            Avatar::new("av-short", "gallery-text-name-short"),
        )
        .state(
            "gallery-text-state-long",
            Avatar::new("av-long", "gallery-text-name-long"),
        )
        .state(
            "gallery-text-state-image",
            Avatar::new("av-img", name()).image(swatch(cx)),
        )
        .state(
            "gallery-text-state-surface",
            SurfaceStage::new().child(Avatar::new("av-stage", name())),
        );
    DemoFrame::new("Avatar", DONE)
        .child(states)
        .child(Note::new("gallery-text-note-avatar"))
        .into_any_element()
}
