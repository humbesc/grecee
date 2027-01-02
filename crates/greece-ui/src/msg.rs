//! Messages: text that is resolved when it is drawn.
//!
//! Responsibility: carry either an i18n key with Fluent arguments or literal
//! text, and resolve it with the active locale. Components store a [`Msg`] and
//! call [`Msg::resolve`] inside `render`, never in a constructor, because the
//! locale can change between construction and render.
//!
//! ```ignore
//! Button::new("save").label("greece-save");          // a key
//! Label::new(Msg::literal(user.name));               // data, not translated
//! Label::new(Msg::key("greece-items").arg("count", 3));
//! ```

use std::sync::Arc;

use gpui::SharedString;

use crate::i18n::{FluentArgs, FluentValue, translate};

/// Ordered Fluent arguments of a message. Cheap to clone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MsgArgs(Option<Arc<Vec<(&'static str, FluentValue<'static>)>>>);

impl MsgArgs {
    /// Whether no argument is set.
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Returns these arguments with `name` set to `value`, replacing an older value.
    fn with(&self, name: &'static str, value: FluentValue<'static>) -> Self {
        let mut pairs = self.0.as_deref().cloned().unwrap_or_default();
        pairs.retain(|(existing, _)| *existing != name);
        pairs.push((name, value));
        // shortcut: FluentValue is not Sync; Msg is only used on the UI thread. Upgrade if Msg must cross threads.
        #[allow(clippy::arc_with_non_send_sync)]
        let shared = Arc::new(pairs);
        Self(Some(shared))
    }

    fn to_fluent(&self) -> Option<FluentArgs<'static>> {
        let pairs = self.0.as_ref()?;
        let mut args = FluentArgs::new();
        for (name, value) in pairs.iter() {
            args.set(*name, value.clone());
        }
        Some(args)
    }
}

/// Text that is resolved at render time.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// An i18n key, with optional Fluent arguments.
    Key {
        /// The message id.
        key: SharedString,
        /// Fluent arguments.
        args: MsgArgs,
    },
    /// Text that must not be translated (user data, file names).
    Literal(SharedString),
}

impl Msg {
    /// A message looked up by `key`.
    pub fn key(key: impl Into<SharedString>) -> Self {
        Msg::Key {
            key: key.into(),
            args: MsgArgs::default(),
        }
    }

    /// Text shown as given.
    pub fn literal(text: impl Into<SharedString>) -> Self {
        Msg::Literal(text.into())
    }

    /// Sets a Fluent argument. Has no effect on a literal.
    pub fn arg(self, name: &'static str, value: impl Into<FluentValue<'static>>) -> Self {
        match self {
            Msg::Key { key, args } => Msg::Key {
                key,
                args: args.with(name, value.into()),
            },
            literal @ Msg::Literal(_) => literal,
        }
    }

    /// Resolves with the active locale. Call only from `render`.
    ///
    /// A missing key returns the key itself and logs once, as [`translate`] does.
    pub fn resolve(&self) -> SharedString {
        match self {
            Msg::Key { key, args } => translate(key, args.to_fluent().as_ref()).into(),
            Msg::Literal(text) => text.clone(),
        }
    }
}

/// A `&'static str` is an i18n key.
impl From<&'static str> for Msg {
    fn from(key: &'static str) -> Self {
        Msg::key(key)
    }
}

/// A `String` is literal text.
impl From<String> for Msg {
    fn from(text: String) -> Self {
        Msg::literal(text)
    }
}

/// A `SharedString` is literal text.
impl From<SharedString> for Msg {
    fn from(text: SharedString) -> Self {
        Msg::literal(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_str_is_a_key_and_string_is_literal() {
        assert_eq!(Msg::from("greece-ok").resolve(), "OK");
        assert_eq!(Msg::from(String::from("greece-ok")).resolve(), "greece-ok");
        assert_eq!(Msg::literal("Ada").resolve(), "Ada");
    }

    #[test]
    fn arguments_reach_fluent_and_later_values_replace_earlier_ones() {
        assert_eq!(Msg::key("greece-items").arg("count", 1).resolve(), "1 item");
        assert_eq!(
            Msg::key("greece-items")
                .arg("count", 1)
                .arg("count", 4)
                .resolve(),
            "4 items"
        );
        assert_eq!(
            Msg::key("greece-greeting").arg("name", "Ada").resolve(),
            "Hello, Ada!"
        );
    }

    #[test]
    fn missing_key_returns_the_key() {
        assert_eq!(
            Msg::key("greece-no-such-key").resolve(),
            "greece-no-such-key"
        );
    }
}
