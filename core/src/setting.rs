// SPDX-License-Identifier: GPL-2.0-only
use crate::edits::Problem;
use crate::table;
use alloc::collections::BTreeSet;

pub use table::PAGES;

pub const LAYOUT: &str = "XKB_DEFAULT_LAYOUT";
pub const LAYOUT_OPTIONS: &str = "XKB_DEFAULT_OPTIONS";
pub const LAYOUT_VARIANT: &str = "XKB_DEFAULT_VARIANT";
pub const ACCEL_PROFILE: &str = "libinput/device/accelProfile";
pub const POINTER_SPEED: &str = "libinput/device/pointerSpeed";
/// The profile with which the curves count instead of the pointer speed.
pub const CUSTOM: &str = "custom";

/// The rotations by a quarter turn.
pub const MATRICES: &[&str] = &[
    "",
    "1 0 0 0 1 0",
    "0 -1 1 1 0 0",
    "0 1 0 -1 0 1",
    "-1 0 1 0 -1 1",
];
const MATRIX_NUMBERS: usize = 6;
const BUTTONS: [&str; 7] = ["icon", "menu", "iconify", "max", "close", "shade", "desk"];

pub struct Page {
    pub title: &'static str,
    pub settings: &'static [Setting],
}

/// One value. Its key is the path in rc.xml, where `@` marks an attribute, or the name
/// of an environment variable.
#[derive(Debug)]
pub struct Setting {
    pub label: &'static str,
    pub key: &'static str,
    pub default: &'static str,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Switch,
    /// Minimum, maximum and step.
    Whole(f64, f64, f64),
    /// Minimum, maximum and step.
    Decimal(f64, f64, f64),
    Choice(&'static [&'static str]),
    /// An installed theme, or any other name.
    Theme(Theme),
    Matrix,
    /// The buttons to the left and right of the title.
    Buttons,
    Layouts,
    LayoutOptions,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Window,
    Icon,
    Cursor,
}

pub fn find(key: &str) -> Option<&'static Setting> {
    let mut settings = PAGES.iter().flat_map(|page| page.settings);
    settings.find(|setting| setting.key == key)
}

/// Whether the key is that of an environment variable.
pub fn is_variable(key: &str) -> bool {
    !key.contains('/')
}

impl Setting {
    pub fn check(&self, value: &str) -> Result<(), Problem> {
        let label = self.label;
        if value.contains(char::is_control) {
            return Err(Problem::ControlCharacter);
        }
        match self.kind {
            Kind::Switch if !matches!(value, "yes" | "no") => Err(Problem::Switch(label)),
            Kind::Choice(all) if !all.contains(&value) => Err(Problem::Choice(label)),
            Kind::Whole(..) if value.parse::<i32>().is_err() => Err(Problem::Whole(label)),
            Kind::Whole(min, max, _) | Kind::Decimal(min, max, _) => {
                if number(value).is_some_and(|number| (min..=max).contains(&number)) {
                    Ok(())
                } else {
                    Err(Problem::Range(label, min, max))
                }
            }
            Kind::Matrix if !is_matrix(value) => Err(Problem::Matrix),
            Kind::Buttons if !are_buttons(value) => Err(Problem::Buttons),
            Kind::Layouts if value.trim().is_empty() => Err(Problem::NoLayout),
            _ => Ok(()),
        }
    }
}

pub(crate) fn number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|number: &f64| number.is_finite())
}

fn is_matrix(value: &str) -> bool {
    let mut numbers = value.split_whitespace();
    value.is_empty()
        || numbers.clone().count() == MATRIX_NUMBERS && numbers.all(|text| number(text).is_some())
}

fn are_buttons(value: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut buttons = value.split([':', ',']).filter(|name| !name.is_empty());
    value.matches(':').count() == 1
        && buttons.all(|name| BUTTONS.contains(&name) && seen.insert(name))
}
