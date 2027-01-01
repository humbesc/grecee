//! Text, icons, images and avatars.

mod avatar;
mod clipped_text;
mod icon;
mod image;
mod label;

pub use avatar::{Avatar, AvatarSize, initials};
pub use clipped_text::ClippedText;
pub use icon::{Icon, IconSize, IconSource, icon};
pub use image::{Image, image};
pub use label::{Label, LabelSize, label};
