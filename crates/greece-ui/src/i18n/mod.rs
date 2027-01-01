//! Fluent localization for Greece.
//!
//! The process-wide resolver used by [`t!`] lives behind [`i18n`]. Framework
//! strings ship in an embedded `en-US` bundle; applications can add their own
//! `.ftl` sources with [`register_ftl`] or a directory of `<locale>.ftl` files
//! with [`register_ftl_dir`]. The `greece` facade wires `App::ftl_dir` into
//! this resolver during startup.
//!
//! Resolution walks the negotiated locale chain and falls back to `en-US` for
//! each message. A key missing from every available bundle returns the key
//! itself and logs `greece: missing i18n key: {key}`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub use fluent_bundle::concurrent::FluentBundle;
pub use fluent_bundle::{FluentArgs, FluentError, FluentResource, FluentValue};
use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use unic_langid::LanguageIdentifier;
use unic_langid::langid;

mod pseudo;

pub use pseudo::{PSEUDO_LOCALE, pseudo_locale_source};

/// The locale used when a key is absent from the active locale.
pub const DEFAULT_LOCALE: &str = "en-US";

/// Embedded framework strings for `en-US`: every `locales/en-US/*.ftl` file,
/// concatenated in a fixed order (`core` first).
pub const EN_US_FTL: &str = concat!(
    include_str!("../../locales/en-US/core.ftl"),
    "\n",
    include_str!("../../locales/en-US/scroll.ftl"),
    "\n",
    include_str!("../../locales/en-US/list.ftl"),
    "\n",
    include_str!("../../locales/en-US/controls.ftl"),
    "\n",
    include_str!("../../locales/en-US/buttons.ftl"),
    "\n",
    include_str!("../../locales/en-US/overlay.ftl"),
    "\n",
    include_str!("../../locales/en-US/feedback.ftl"),
    "\n",
    include_str!("../../locales/en-US/structure.ftl"),
    "\n",
    include_str!("../../locales/en-US/data.ftl"),
    "\n",
    include_str!("../../locales/en-US/settings.ftl"),
    "\n",
    include_str!("../../locales/en-US/interaction.ftl"),
);

fn en_us() -> LanguageIdentifier {
    langid!("en-US")
}

/// Errors produced while configuring localization.
#[derive(Debug)]
pub enum I18nError {
    /// A locale string could not be parsed as a BCP-47 language identifier.
    InvalidLocale(String),
    /// A Fluent source contained syntax errors.
    InvalidResource(Vec<String>),
    /// Reading a `.ftl` file or directory failed.
    Io(std::io::Error),
    /// A `.ftl` file name did not contain a usable locale stem.
    MissingLocaleForPath(PathBuf),
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLocale(locale) => write!(f, "greece: invalid locale: {locale}"),
            Self::InvalidResource(errors) => {
                write!(f, "greece: invalid Fluent resource: {}", errors.join("; "))
            }
            Self::Io(error) => write!(f, "greece: failed to read Fluent resource: {error}"),
            Self::MissingLocaleForPath(path) => {
                write!(
                    f,
                    "greece: cannot infer locale from path: {}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for I18nError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for I18nError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// A locale-aware Fluent bundle resolver.
///
/// Each locale owns one [`FluentBundle`]. Multiple resources can be added to a
/// locale, so application strings and framework strings share a resolution
/// path. Formatting requires `&self`; mutation goes through the registration
/// methods.
pub struct I18n {
    requested: Vec<LanguageIdentifier>,
    bundles: BTreeMap<LanguageIdentifier, FluentBundle<FluentResource>>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::new()
    }
}

impl I18n {
    /// Creates a resolver with the embedded `en-US` framework bundle.
    pub fn new() -> Self {
        let mut i18n = Self {
            requested: vec![en_us()],
            bundles: BTreeMap::new(),
        };
        i18n.register_ftl(DEFAULT_LOCALE, EN_US_FTL)
            .expect("embedded en-US Fluent resource must be valid");
        i18n
    }

    /// Registers the pseudo-locale [`PSEUDO_LOCALE`] generated from `en_us`.
    ///
    /// Pass the embedded [`EN_US_FTL`] plus any application source. Switching
    /// to the pseudo-locale then shows untranslated strings (no accents, no
    /// brackets) and layouts that break when text grows.
    pub fn register_pseudo_locale(&mut self, en_us: &str) -> Result<(), I18nError> {
        self.register_ftl(PSEUDO_LOCALE, &pseudo_locale_source(en_us))
    }

    /// Adds or replaces messages for `locale` from an in-memory `.ftl` source.
    ///
    /// Later resources override earlier ones for the same message id, which
    /// lets applications replace framework strings.
    pub fn register_ftl(&mut self, locale: &str, source: &str) -> Result<(), I18nError> {
        let locale = parse_locale(locale)?;
        self.register_resource(locale, source)
    }

    /// Registers a `.ftl` file, inferring its locale from the file stem.
    pub fn register_ftl_file(&mut self, path: impl AsRef<Path>) -> Result<(), I18nError> {
        let path = path.as_ref();
        let locale = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| I18nError::MissingLocaleForPath(path.to_path_buf()))?;
        let source = std::fs::read_to_string(path)?;
        self.register_ftl(locale, &source)
    }

    /// Registers every `*.ftl` file in `dir`, using each file stem as its locale.
    ///
    /// Returns the number of files registered. This is the runtime API the
    /// `App::ftl_dir` builder calls during startup.
    pub fn register_ftl_dir(&mut self, dir: impl AsRef<Path>) -> Result<usize, I18nError> {
        let mut paths = std::fs::read_dir(dir)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()?;
        paths.sort();

        let mut registered = 0;
        for path in paths {
            if path.extension().and_then(|extension| extension.to_str()) != Some("ftl") {
                continue;
            }
            self.register_ftl_file(path)?;
            registered += 1;
        }
        Ok(registered)
    }

    /// Sets the preferred locale, replacing the current locale chain.
    pub fn set_locale(&mut self, locale: &str) -> Result<(), I18nError> {
        self.requested = vec![parse_locale(locale)?];
        Ok(())
    }

    /// Sets the preferred locale chain in priority order.
    pub fn set_locales<I, S>(&mut self, locales: I) -> Result<(), I18nError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let locales = locales
            .into_iter()
            .map(|locale| parse_locale(locale.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        if locales.is_empty() {
            return Err(I18nError::InvalidLocale(String::new()));
        }
        self.requested = locales;
        Ok(())
    }

    /// Returns the preferred locales in priority order.
    pub fn requested_locales(&self) -> &[LanguageIdentifier] {
        &self.requested
    }

    /// Returns all locales that have at least one registered message.
    pub fn available_locales(&self) -> impl Iterator<Item = &LanguageIdentifier> {
        self.bundles.keys()
    }

    /// Computes the locale chain used for lookup.
    ///
    /// `fluent-langneg` orders the registered bundles against the requested
    /// locales. Language-only fallbacks (for example `fr` for `fr-CA`) and
    /// `en-US` are appended so a key missing from the preferred locale still
    /// resolves through the framework bundle.
    pub fn locale_chain(&self) -> Vec<LanguageIdentifier> {
        let available = self.bundles.keys().cloned().collect::<Vec<_>>();
        let default = available.iter().find(|locale| **locale == en_us());
        let mut chain = Vec::new();

        for locale in negotiate_languages(
            &self.requested,
            &available,
            default,
            NegotiationStrategy::Filtering,
        ) {
            if !chain.contains(locale) {
                chain.push(locale.clone());
            }
        }

        let mut fallbacks = Vec::new();
        for locale in &self.requested {
            let mut base = locale.clone();
            base.region = None;
            fallbacks.push(locale.clone());
            fallbacks.push(base);
        }
        fallbacks.push(en_us());
        let mut default_base = en_us();
        default_base.region = None;
        fallbacks.push(default_base);

        for locale in fallbacks {
            if available.contains(&locale) && !chain.contains(&locale) {
                chain.push(locale);
            }
        }

        chain
    }

    /// Resolves `key` with optional Fluent arguments.
    ///
    /// Returns the formatted message from the first locale that contains the
    /// key. If no bundle contains it, returns `key` and logs a warning.
    pub fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> String {
        for locale in self.locale_chain() {
            let Some(bundle) = self.bundles.get(&locale) else {
                continue;
            };
            let Some(message) = bundle.get_message(key) else {
                continue;
            };
            let Some(pattern) = message.value() else {
                continue;
            };

            let mut errors = Vec::new();
            let formatted = bundle.format_pattern(pattern, args, &mut errors);
            if !errors.is_empty() {
                log::warn!("greece: i18n formatting error for key {key}: {errors:?}");
            }
            return formatted.into_owned();
        }

        log::warn!("greece: missing i18n key: {key}");
        key.to_string()
    }

    fn register_resource(
        &mut self,
        locale: LanguageIdentifier,
        source: &str,
    ) -> Result<(), I18nError> {
        let resource = FluentResource::try_new(source.to_owned()).map_err(|(_, errors)| {
            I18nError::InvalidResource(errors.iter().map(ToString::to_string).collect())
        })?;
        let bundle = self.bundles.entry(locale.clone()).or_insert_with(|| {
            let mut bundle = FluentBundle::new_concurrent(vec![locale]);
            // Isolating marks make exact string assertions surprising and are
            // not required for the framework's current bidi handling.
            bundle.set_use_isolating(false);
            bundle
        });
        bundle.add_resource_overriding(resource);
        Ok(())
    }
}

fn parse_locale(locale: &str) -> Result<LanguageIdentifier, I18nError> {
    locale
        .parse()
        .map_err(|_| I18nError::InvalidLocale(locale.to_string()))
}

/// Returns the process-wide localization resolver.
pub fn i18n() -> &'static RwLock<I18n> {
    static I18N: OnceLock<RwLock<I18n>> = OnceLock::new();
    I18N.get_or_init(|| RwLock::new(I18n::new()))
}

fn read_i18n() -> RwLockReadGuard<'static, I18n> {
    i18n()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn write_i18n() -> RwLockWriteGuard<'static, I18n> {
    i18n()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Resolves a key through the process-wide resolver.
pub fn translate(key: &str, args: Option<&FluentArgs<'_>>) -> String {
    read_i18n().format(key, args)
}

/// Sets the process-wide preferred locale.
pub fn set_locale(locale: &str) -> Result<(), I18nError> {
    write_i18n().set_locale(locale)
}

/// Sets the process-wide preferred locale chain.
pub fn set_locales<I, S>(locales: I) -> Result<(), I18nError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    write_i18n().set_locales(locales)
}

/// Registers an in-memory `.ftl` source for `locale` in the global resolver.
pub fn register_ftl(locale: &str, source: &str) -> Result<(), I18nError> {
    write_i18n().register_ftl(locale, source)
}

/// Registers a single `<locale>.ftl` file in the global resolver.
pub fn register_ftl_file(path: impl AsRef<Path>) -> Result<(), I18nError> {
    write_i18n().register_ftl_file(path)
}

/// Registers every `<locale>.ftl` file from `dir` in the global resolver.
pub fn register_ftl_dir(dir: impl AsRef<Path>) -> Result<usize, I18nError> {
    write_i18n().register_ftl_dir(dir)
}

/// Returns the process-wide locale chain used for lookup.
pub fn locale_chain() -> Vec<LanguageIdentifier> {
    read_i18n().locale_chain()
}

/// Returns the process-wide registered locales.
pub fn available_locales() -> Vec<LanguageIdentifier> {
    read_i18n().available_locales().cloned().collect()
}

/// Resolves a localized string from the active locale.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(greece::t!("greece-ok"), "OK");
/// assert_eq!(greece::t!("greece-items", count = 2), "2 items");
/// assert_eq!(greece::t!("greece-greeting", name = "Ada"), "Hello, Ada!");
/// ```
#[macro_export]
macro_rules! t {
    ($key:expr $(,)?) => {
        $crate::i18n::translate($key, ::core::option::Option::None)
    };
    ($key:expr, $($var:ident = $val:expr),+ $(,)?) => {{
        let mut args = $crate::i18n::FluentArgs::new();
        $(
            $crate::i18n::FluentArgs::set(
                &mut args,
                ::core::stringify!($var),
                $crate::i18n::FluentValue::from($val),
            );
        )+
        $crate::i18n::translate($key, ::core::option::Option::Some(&args))
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_FTL: &str = "test-plural = { $count ->\n    [one] One item\n   *[other] { $count } items\n}\ntest-hello = Hello, { $name }!\n";

    fn test_i18n() -> I18n {
        let mut i18n = I18n::new();
        i18n.register_ftl("en-US", TEST_FTL).unwrap();
        i18n
    }

    fn count_args(count: u64) -> FluentArgs<'static> {
        let mut args = FluentArgs::new();
        args.set("count", count);
        args
    }

    #[test]
    fn embedded_en_us_bundle_resolves_framework_strings() {
        let i18n = I18n::new();
        assert_eq!(i18n.format("greece-ok", None), "OK");
        assert_eq!(i18n.format("greece-cancel", None), "Cancel");
        assert_eq!(i18n.format("greece-items", Some(&count_args(1))), "1 item");
        assert_eq!(i18n.format("greece-items", Some(&count_args(7))), "7 items");

        let mut args = FluentArgs::new();
        args.set("name", "Ada");
        assert_eq!(i18n.format("greece-greeting", Some(&args)), "Hello, Ada!");
    }

    #[test]
    fn active_locale_falls_back_to_en_us_per_key() {
        let mut i18n = I18n::new();
        i18n.register_ftl("fr-FR", "greece-ok = D'accord").unwrap();
        i18n.set_locale("fr-FR").unwrap();

        assert_eq!(i18n.format("greece-ok", None), "D'accord");
        // Not present in fr-FR, so the en-US value is used.
        assert_eq!(i18n.format("greece-cancel", None), "Cancel");
    }

    #[test]
    fn language_only_locale_is_used_before_en_us() {
        let mut i18n = I18n::new();
        i18n.register_ftl("fr", "greece-ok = OK FR").unwrap();
        i18n.set_locale("fr-CA").unwrap();

        assert_eq!(i18n.format("greece-ok", None), "OK FR");
        assert!(i18n.locale_chain().contains(&langid!("fr")));
        assert!(i18n.locale_chain().contains(&en_us()));
    }

    #[test]
    fn missing_key_returns_key_and_plural_forms_match_cldr() {
        let i18n = test_i18n();
        assert_eq!(i18n.format("greece-not-a-key", None), "greece-not-a-key");
        assert_eq!(i18n.format("test-plural", Some(&count_args(0))), "0 items");
        assert_eq!(i18n.format("test-plural", Some(&count_args(1))), "One item");
        assert_eq!(i18n.format("test-plural", Some(&count_args(2))), "2 items");
    }

    #[test]
    fn register_ftl_dir_loads_locale_named_files() {
        let dir = std::env::temp_dir().join(format!("greece-i18n-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("de-DE.ftl"), "greece-ok = OK DE\n").unwrap();
        std::fs::write(dir.join("ignored.txt"), "greece-ok = Nope\n").unwrap();

        let mut i18n = I18n::new();
        assert_eq!(i18n.register_ftl_dir(&dir).unwrap(), 1);
        i18n.set_locale("de-DE").unwrap();
        assert_eq!(i18n.format("greece-ok", None), "OK DE");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t_macro_uses_global_resolver() {
        assert_eq!(t!("greece-ok"), "OK");
        assert_eq!(t!("greece-items", count = 1), "1 item");
        assert_eq!(t!("greece-items", count = 3), "3 items");
        assert_eq!(t!("greece-greeting", name = "Ada"), "Hello, Ada!");
        assert_eq!(t!("greece-not-a-key"), "greece-not-a-key");
    }

    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        // Feature: greece-framework, Property 10: Fluent plural correctness
        #[test]
        fn property_10_fluent_plural_correctness(count in 0u64..1_000_000) {
            let i18n = test_i18n();
            let actual = i18n.format("test-plural", Some(&count_args(count)));
            let expected = if count == 1 {
                "One item".to_string()
            } else {
                format!("{count} items")
            };
            prop_assert_eq!(actual, expected);
        }
    }
}
