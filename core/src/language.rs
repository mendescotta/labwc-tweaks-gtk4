// SPDX-License-Identifier: GPL-2.0-only
use crate::translations::LANGUAGES;

/// The label in the language of a locale such as `pt_BR.UTF-8`, or as it is.
pub fn translate<'a>(label: &'a str, locale: &str) -> &'a str {
    let locale = locale.split(['.', '@']).next().unwrap_or_default();
    let language = locale.split('_').next().unwrap_or_default();
    let labels = |name| LANGUAGES.iter().find(|(other, _)| *other == name);
    let Some((_, labels)) = labels(locale).or_else(|| labels(language)) else {
        return label;
    };
    let translation = labels.iter().find(|(source, _)| *source == label);
    translation.map_or(label, |(_, translation)| translation)
}
