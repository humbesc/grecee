//! A key cap, or a row of them, for a keyboard shortcut.
//!
//! Responsibility: draw a shortcut written as `"Ctrl+Shift+K"` as key caps
//! and announce it as text. Names of common keys are messages, so they
//! follow the locale. Any other key is shown as written, in capitals.
//!
//! Layer: `ground` (plan 7.3), level `Frame` (each key cap is the frame). Not interactive: no keys, no focus.
//!
//! ```ignore
//! Kbd::new("save-key", "Mod+S");                    // Cmd on macOS, else Ctrl
//! Kbd::new("find-key", Msg::key("app-find-shortcut"));
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Role, SharedString, Window, div, px};

use crate::Block;
use crate::blocks::{Border, FrameData, Layer, Radius, Shape};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// One key cap of a shortcut.
#[derive(Clone, Debug, PartialEq)]
enum KeyCap {
    /// A key with a translated name, by message key.
    Named(&'static str),
    /// Any other key, shown as written.
    Text(String),
}

impl KeyCap {
    fn resolve(&self) -> SharedString {
        match self {
            Self::Named(key) => Msg::key(*key).resolve(),
            Self::Text(text) => text.clone().into(),
        }
    }
}

/// Message key of a well-known key name, if `token` is one. `mac` decides
/// what `Mod` means.
fn named(token: &str, mac: bool) -> Option<&'static str> {
    Some(match token.to_lowercase().as_str() {
        "ctrl" | "control" => "greece-kbd-ctrl",
        "shift" => "greece-kbd-shift",
        "alt" | "option" => "greece-kbd-alt",
        "cmd" | "meta" | "super" | "win" => "greece-kbd-meta",
        "mod" if mac => "greece-kbd-meta",
        "mod" => "greece-kbd-ctrl",
        "enter" | "return" => "greece-kbd-enter",
        "esc" | "escape" => "greece-kbd-escape",
        "tab" => "greece-kbd-tab",
        "space" => "greece-kbd-space",
        "backspace" => "greece-kbd-backspace",
        "delete" | "del" => "greece-kbd-delete",
        "up" => "greece-kbd-up",
        "down" => "greece-kbd-down",
        "left" => "greece-kbd-left",
        "right" => "greece-kbd-right",
        _ => return None,
    })
}

/// Splits `shortcut` at `+` into key caps. A trailing `+` is the plus key.
fn parse(shortcut: &str, mac: bool) -> Vec<KeyCap> {
    let shortcut = shortcut.trim();
    let (head, plus) = match shortcut.strip_suffix('+') {
        Some(head) => (head, true),
        None => (shortcut, false),
    };
    let mut caps: Vec<KeyCap> = head
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| match named(token, mac) {
            Some(key) => KeyCap::Named(key),
            None => KeyCap::Text(token.to_uppercase()),
        })
        .collect();
    if plus {
        caps.push(KeyCap::Text("+".into()));
    }
    caps
}

/// A key cap row for a shortcut.
#[derive(IntoElement, Block)]
#[block(level = Frame)]
pub struct Kbd {
    base: FrameData,
    id: ElementId,
    shortcut: Msg,
}

impl Kbd {
    /// Creates key caps for `shortcut`, keys joined by `+` (`"Ctrl+K"`).
    /// A `&'static str` is a message key; use `Msg::literal` for literal text.
    pub fn new(id: impl Into<ElementId>, shortcut: impl Into<Msg>) -> Self {
        Self {
            base: FrameData {
                layer: Layer::Ground,
                shape: Shape::new(Radius::Sm, Border::Hairline),
                ..FrameData::default()
            },
            id: id.into(),
            shortcut: shortcut.into(),
        }
    }
}

impl RenderOnce for Kbd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let caps = parse(&self.shortcut.resolve(), cfg!(target_os = "macos"));
        let names: Vec<SharedString> = caps.iter().map(KeyCap::resolve).collect();
        let spoken = names.join(&format!(" {} ", Msg::key("greece-kbd-plus").resolve()));
        let accessibility_id = self.id.to_string();
        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Group)
            .aria_label(spoken)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_1))
            .children(names.into_iter().map(|name| {
                // The layer sets the foreground first; the cap's own color wins.
                self.base
                    .paint(div(), theme, cx)
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(metrics.icon_size_lg))
                    .h(px(metrics.icon_size_lg))
                    .px(px(metrics.spacing_1))
                    .text_color(theme.text_secondary)
                    .text_size(px(metrics.font_size_xs))
                    .child(name)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_names_keys() {
        assert_eq!(
            parse("Ctrl+shift+k", false),
            vec![
                KeyCap::Named("greece-kbd-ctrl"),
                KeyCap::Named("greece-kbd-shift"),
                KeyCap::Text("K".into()),
            ]
        );
    }

    #[test]
    fn mod_depends_on_platform() {
        assert_eq!(parse("Mod+S", true)[0], KeyCap::Named("greece-kbd-meta"));
        assert_eq!(parse("Mod+S", false)[0], KeyCap::Named("greece-kbd-ctrl"));
    }

    #[test]
    fn trailing_plus_is_the_plus_key() {
        assert_eq!(
            parse("Ctrl++", false),
            vec![KeyCap::Named("greece-kbd-ctrl"), KeyCap::Text("+".into())]
        );
        assert_eq!(parse("+", false), vec![KeyCap::Text("+".into())]);
        assert!(parse("", false).is_empty());
    }
}
