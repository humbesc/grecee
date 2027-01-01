//! The four feedback kinds and the mark that shows them.
//!
//! Responsibility: map a [`FeedbackKind`] to its color, accessible role,
//! spoken prefix and status mark, so toast, notice and badge do not each
//! repeat the same `match`.

use gpui::prelude::*;
use gpui::{Div, Hsla, Role, SharedString, div, img, px, svg};

use crate::components::IconSource;
use crate::msg::Msg;
use crate::theme::Theme;

/// What a feedback component reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FeedbackKind {
    /// Neutral information.
    #[default]
    Info,
    /// An action worked.
    Success,
    /// Something needs attention.
    Warning,
    /// An action failed.
    Error,
}

impl FeedbackKind {
    /// The `status_*` token for this kind.
    pub fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Info => theme.status_info,
            Self::Success => theme.status_success,
            Self::Warning => theme.status_warning,
            Self::Error => theme.status_error,
        }
    }

    /// Live-region role: warnings and errors interrupt, the rest are polite.
    pub fn role(self) -> Role {
        match self {
            Self::Warning | Self::Error => Role::Alert,
            Self::Info | Self::Success => Role::Status,
        }
    }

    /// Message key of the spoken form, `"<Kind>: { $message }"`.
    fn key(self) -> &'static str {
        match self {
            Self::Info => "greece-status-info",
            Self::Success => "greece-status-success",
            Self::Warning => "greece-status-warning",
            Self::Error => "greece-status-error",
        }
    }

    /// The text spoken for `text` of this kind, in the active locale.
    pub(crate) fn announce(self, text: &Msg) -> SharedString {
        Msg::key(self.key())
            .arg("message", text.resolve().to_string())
            .resolve()
    }
}

/// A small round mark in the kind's color, or the caller's icon tinted with it.
///
/// Decorative: it has no role, the text next to it carries the meaning.
pub(crate) fn status_mark(kind: FeedbackKind, icon: Option<&IconSource>, theme: &Theme) -> Div {
    let metrics = &theme.metrics;
    let size = px(metrics.icon_size_sm);
    let color = kind.color(theme);
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(size);
    match icon {
        Some(IconSource::SvgPath(path)) => {
            frame.child(svg().path(path.clone()).size(size).text_color(color))
        }
        Some(IconSource::Image(source)) => frame.child(img(source.clone()).size(size)),
        None => frame.child(
            div()
                .size(px(metrics.spacing_2))
                .rounded(px(metrics.radius_full))
                .bg(color),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_warning_and_error_interrupt() {
        assert_eq!(FeedbackKind::Error.role(), Role::Alert);
        assert_eq!(FeedbackKind::Warning.role(), Role::Alert);
        assert_eq!(FeedbackKind::Info.role(), Role::Status);
        assert_eq!(FeedbackKind::Success.role(), Role::Status);
    }

    #[test]
    fn each_kind_has_its_own_token() {
        let theme = Theme::default();
        let colors = [
            FeedbackKind::Info,
            FeedbackKind::Success,
            FeedbackKind::Warning,
            FeedbackKind::Error,
        ]
        .map(|kind| kind.color(&theme));
        for (i, a) in colors.iter().enumerate() {
            for b in &colors[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
