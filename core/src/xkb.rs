// SPDX-License-Identifier: GPL-2.0-only
//! The list of keyboard layouts that comes with xkeyboard-config.
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The options that switch between layouts.
const SWITCH: &str = "grp:";

/// What the environment takes, and its description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub code: String,
    pub description: String,
}

/// The layouts, then their variants as `layout(variant)`.
pub fn layouts(list: &str) -> Vec<Item> {
    let layouts = section(list, "layout").map(|(code, description)| Item {
        code: code.into(),
        description: description.into(),
    });
    let variants = section(list, "variant").filter_map(|(code, text)| {
        let (layout, description) = text.split_once(':')?;
        Some(Item {
            code: format!("{}({code})", layout.trim()),
            description: description.trim().into(),
        })
    });
    layouts.chain(variants).collect()
}

pub fn switches(list: &str) -> Vec<Item> {
    let options = section(list, "option").filter(|(code, _)| code.starts_with(SWITCH));
    let items = options.map(|(code, description)| Item {
        code: code.into(),
        description: description.into(),
    });
    items.collect()
}

/// A list with one more item. There is only one option that switches layouts.
pub fn with(list: &str, item: &Item) -> String {
    let is_switch = item.code.starts_with(SWITCH);
    let codes = list.split(',').filter(|code| {
        let is_replaced = is_switch && code.starts_with(SWITCH);
        !code.is_empty() && !is_replaced
    });
    let mut codes: Vec<_> = codes.collect();
    if !codes.contains(&item.code.as_str()) {
        codes.push(&item.code);
    }
    codes.join(",")
}

/// Layouts with the variants of a separate list, as `layout(variant)`.
pub(crate) fn merge(layouts: &str, variants: &str) -> String {
    let mut variants = variants.split(',');
    let merged = layouts.split(',').map(|layout| {
        let variant = variants.next().unwrap_or_default();
        if layout.contains('(') || variant.is_empty() {
            layout.into()
        } else {
            format!("{layout}({variant})")
        }
    });
    merged.collect::<Vec<_>>().join(",")
}

/// The code and text of each line in a section, which begins with `! name`.
fn section<'a>(list: &'a str, name: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let lines = list.lines().map(str::trim);
    let lines = lines.skip_while(move |line| line.strip_prefix("! ") != Some(name));
    let lines = lines.skip(1).take_while(|line| !line.starts_with("! "));
    lines.filter_map(|line| {
        let (code, text) = line.split_once(char::is_whitespace)?;
        Some((code, text.trim()))
    })
}
