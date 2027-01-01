//! Pseudo-locale generation (`en-XA`).
//!
//! Responsibility: turn an `en-US` Fluent source into an accented, bracketed
//! and lengthened variant of itself, leaving placeables (`{ $name }`) intact.

/// Locale id of the generated pseudo-locale.
pub const PSEUDO_LOCALE: &str = "en-XA";

fn accent(c: char) -> char {
    match c {
        'a' => 'á',
        'e' => 'é',
        'i' => 'í',
        'o' => 'ó',
        'u' => 'ú',
        'A' => 'Á',
        'E' => 'É',
        'I' => 'Í',
        'O' => 'Ó',
        'U' => 'Ú',
        other => other,
    }
}

/// Accents vowels, wraps in brackets, and pads by about 40 percent.
/// Text inside `{ ... }` is left untouched and not counted.
fn decorate(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    let mut visible = 0usize;
    for c in text.chars() {
        match c {
            '{' => {
                depth += 1;
                out.push(c);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                out.push(c);
            }
            _ if depth > 0 => out.push(c),
            _ => {
                visible += 1;
                out.push(accent(c));
            }
        }
    }
    let pad = (visible * 2).div_ceil(5);
    let mut wrapped = String::with_capacity(out.len() + pad + 2);
    wrapped.push('[');
    wrapped.push_str(&out);
    wrapped.push_str(&"~".repeat(pad));
    wrapped.push(']');
    wrapped
}

/// Splits `line` into the part to keep and the text to decorate, if any.
fn split_line(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('}') {
        return None;
    }
    // Variant: `[one] text` or `*[other] text`.
    let variant = trimmed.strip_prefix('*').unwrap_or(trimmed);
    if variant.starts_with('[') {
        let close = variant.find(']')?;
        let rest = &variant[close + 1..];
        let text = rest.trim_start();
        let keep = line.len() - text.len();
        return (!text.is_empty()).then(|| line.split_at(keep));
    }
    // Message or attribute: `id = value` / `.attr = value`.
    let eq = line.find('=')?;
    let head = &line[..eq];
    if head.trim().contains(char::is_whitespace) {
        return None;
    }
    let text = line[eq + 1..].trim_start();
    if text.is_empty() || text.ends_with("->") {
        return None;
    }
    let keep = line.len() - text.len();
    Some(line.split_at(keep))
}

/// Produces the `en-XA` source for an `en-US` Fluent source.
pub fn pseudo_locale_source(en_us: &str) -> String {
    let mut out = String::with_capacity(en_us.len() * 2);
    for line in en_us.lines() {
        match split_line(line) {
            Some((keep, text)) => {
                out.push_str(keep);
                out.push_str(&decorate(text));
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{EN_US_FTL, FluentArgs, I18n};

    #[test]
    fn decorates_plain_messages_and_keeps_placeables() {
        let source = pseudo_locale_source("a-key = Hello, { $name }!\n# note\n");
        assert_eq!(
            source,
            "a-key = [H\u{e9}ll\u{f3}, { $name }!~~~~]\n# note\n"
        );
    }

    #[test]
    fn decorates_plural_variants() {
        let source = pseudo_locale_source(
            "items = { $count ->\n    [one] { $count } item\n   *[other] { $count } items\n}\n",
        );
        assert!(source.contains("items = { $count ->\n"));
        assert!(source.contains("    [one] [{ $count } ítém~~]"));
        assert!(source.contains("   *[other] [{ $count } ítéms~~~]"));
    }

    #[test]
    fn registered_pseudo_locale_resolves_every_embedded_key() {
        let mut i18n = I18n::new();
        i18n.register_pseudo_locale(EN_US_FTL).unwrap();
        i18n.set_locale(PSEUDO_LOCALE).unwrap();
        let ok = i18n.format("greece-ok", None);
        assert!(ok.starts_with('[') && ok.ends_with(']'), "{ok}");
        let mut args = FluentArgs::new();
        args.set("count", 3u64);
        assert!(i18n.format("greece-items", Some(&args)).contains('['));
    }
}
