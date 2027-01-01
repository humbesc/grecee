//! Embedded icon files for the gallery.
//!
//! Without an asset source gpui draws no svg and says nothing. Every
//! `icons/<group>.svg` nav entry falls back to `icons/group.svg`.

use std::borrow::Cow;

use greece::gpui::{AssetSource, Result, SharedString};

const FILES: &[(&str, &str)] = &[
    ("icons/demo.svg", include_str!("../assets/icons/demo.svg")),
    ("icons/star.svg", include_str!("../assets/icons/star.svg")),
    (
        "icons/overview.svg",
        include_str!("../assets/icons/overview.svg"),
    ),
    ("icons/group.svg", include_str!("../assets/icons/group.svg")),
];

/// Serves the files in `assets/icons`.
pub struct GalleryAssets;

impl AssetSource for GalleryAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let exact = FILES.iter().find(|(name, _)| *name == path);
        // shortcut: any other icons/*.svg is a demo-group nav icon; give it the group glyph.
        let found = exact.or_else(|| {
            (path.starts_with("icons/") && path.ends_with(".svg"))
                .then(|| FILES.iter().find(|(name, _)| *name == "icons/group.svg"))
                .flatten()
        });
        Ok(found.map(|(_, svg)| Cow::Borrowed(svg.as_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(FILES.iter().map(|(name, _)| (*name).into()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gallery_icon_resolves_to_an_svg() {
        for path in [
            "icons/demo.svg",
            "icons/star.svg",
            "icons/overview.svg",
            "icons/buttons.svg",
        ] {
            let bytes = GalleryAssets
                .load(path)
                .unwrap()
                .unwrap_or_else(|| panic!("{path} missing"));
            assert!(
                std::str::from_utf8(&bytes).unwrap().contains("<svg"),
                "{path}"
            );
        }
    }
}
