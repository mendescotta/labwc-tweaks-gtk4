// SPDX-License-Identifier: GPL-2.0-only
use crate::curve::Curve;
use crate::xml::Element;
use crate::{Config, curve, environment, section, setting};
use alloc::collections::BTreeMap;
use alloc::string::String;
use core::fmt;
use setting::{ACCEL_PROFILE, CUSTOM, PAGES};

/// The file with the variables of the session, and the folder with more such files.
pub const ENVIRONMENT: &str = "environment";
pub const FRAGMENTS: &str = "environment.d/";
pub const FRAGMENT_END: &str = ".env";

/// Changes to a configuration that are not saved yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edits {
    /// By the key of the setting.
    pub settings: BTreeMap<&'static str, String>,
    /// By name. Without a value, the curve is removed.
    pub curves: BTreeMap<&'static str, Option<Curve>>,
    /// The elements that replace all those with the name.
    pub sections: BTreeMap<&'static str, Element>,
    /// The text of environment files.
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Buttons,
    Choice(&'static str),
    ControlCharacter,
    Curve(&'static str),
    Environment(environment::Error),
    FileName,
    /// The settings of an environment file are also changed one by one.
    MixedFiles,
    /// The settings of a section are also changed one by one.
    MixedSection(&'static str),
    Matrix,
    NoLayout,
    Range(&'static str, f64, f64),
    Section(section::Error),
    Switch(&'static str),
    Whole(&'static str),
}

/// Whether labwc reads a file with this name, relative to its folder.
pub fn is_environment_file(name: &str) -> bool {
    name == ENVIRONMENT || name.strip_prefix(FRAGMENTS).is_some_and(is_fragment)
}

pub fn is_fragment(name: &str) -> bool {
    name.len() > FRAGMENT_END.len()
        && name.ends_with(FRAGMENT_END)
        && !name.contains(|c: char| c == '/' || c.is_control())
}

impl Edits {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn changes_environment(&self) -> bool {
        !self.files.is_empty() || self.changes_variables()
    }

    /// Whether they could run programs or make the session unusable.
    pub fn need_confirmation(&self) -> bool {
        let settings = &self.settings;
        let is_changed = |key| settings.contains_key(key);
        let events = settings.get("libinput/device/sendEventsMode");
        !self.sections.is_empty()
            || !self.files.is_empty()
            || events.is_some_and(|mode| mode == "no")
            || is_changed("core/autoEnableOutputs")
            || is_changed("core/promptCommand")
            || is_changed("core/errorCommand")
    }

    pub fn check(&self, config: &Config) -> Result<(), Problem> {
        for (name, text) in &self.files {
            if !is_environment_file(name) {
                return Err(Problem::FileName);
            }
            environment::check(text).map_err(Problem::Environment)?;
        }
        if !self.files.is_empty() && self.changes_variables() {
            return Err(Problem::MixedFiles);
        }
        for (name, element) in &self.sections {
            section::check(name, element).map_err(Problem::Section)?;
            if self.changes_inside(name) {
                return Err(Problem::MixedSection(name));
            }
        }
        for setting in PAGES.iter().flat_map(|page| page.settings) {
            if let Some(value) = self.settings.get(setting.key) {
                setting.check(value)?;
            }
        }
        self.check_curves(config)
    }

    fn check_curves(&self, config: &Config) -> Result<(), Problem> {
        if !self.has_custom_curves(config) {
            return Ok(());
        }
        for name in curve::NAMES {
            let curve = match self.curves.get(name) {
                Some(curve) => curve.clone(),
                None => config.curve(name),
            };
            if curve.is_some_and(|curve| !curve.is_valid()) {
                return Err(Problem::Curve(name));
            }
        }
        Ok(())
    }

    pub(crate) fn has_custom_curves(&self, config: &Config) -> bool {
        let profile = self.settings.get(ACCEL_PROFILE).cloned();
        let profile = profile.or_else(|| config.value(ACCEL_PROFILE));
        profile.as_deref() == Some(CUSTOM)
    }

    fn changes_variables(&self) -> bool {
        self.settings.keys().any(|key| setting::is_variable(key))
    }

    fn changes_inside(&self, section: &str) -> bool {
        let is_inside = |key: &str| key.split('/').next() == Some(section);
        self.settings.keys().any(|key| is_inside(key))
            || !self.curves.is_empty() && is_inside(curve::DEVICE)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Buttons => write!(
                f,
                "Titlebar layout needs one colon and unique valid button names"
            ),
            Self::Choice(label) => write!(f, "Invalid choice for {label}"),
            Self::ControlCharacter => write!(f, "Values cannot contain control characters"),
            Self::Curve(name) => write!(
                f,
                "{name}: use a positive Step and 2–32 finite, non-negative Points"
            ),
            Self::Environment(error) => write!(f, "{error}"),
            Self::FileName => write!(f, "Invalid environment file name"),
            Self::MixedFiles => write!(
                f,
                "Apply or discard keyboard/cursor changes before staging environment files"
            ),
            Self::MixedSection(name) => write!(
                f,
                "Apply or discard scalar changes in {name} before staging its collection"
            ),
            Self::Matrix => write!(f, "Calibration matrix requires six finite numbers"),
            Self::NoLayout => write!(f, "Keyboard layout cannot be empty"),
            Self::Range(label, min, max) => write!(f, "{label} must be between {min} and {max}"),
            Self::Section(error) => write!(f, "{error}"),
            Self::Switch(label) => write!(f, "Invalid boolean for {label}"),
            Self::Whole(label) => write!(f, "{label} requires an integer"),
        }
    }
}

impl core::error::Error for Problem {}
