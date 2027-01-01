//! Text, icons, images and avatars.

mod label;
mod clipped_text;
mod icon;
mod image;
mod avatar;

pub use label::{Label, label};
pub use clipped_text::{ClippedText};
pub use icon::{Icon, IconSource, icon};
pub use image::{Image, image};
pub use avatar::{Avatar};
