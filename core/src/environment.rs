// SPDX-License-Identifier: GPL-2.0-only
//! Files with one `NAME=value` per line.
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

/// labwc does not read more.
const MAX_VALUE: usize = 1024;

/// What is wrong in which line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Nul,
    NoValue(usize),
    Name(usize),
    TooLong(usize),
}

pub fn check(text: &str) -> Result<(), Error> {
    if text.contains('\0') {
        return Err(Error::Nul);
    }
    for (index, line) in text.lines().enumerate() {
        let (line, number) = (line.trim(), index + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=').ok_or(Error::NoValue(number))?;
        if value.trim().len() > MAX_VALUE {
            return Err(Error::TooLong(number));
        }
        if !is_name(name.trim()) {
            return Err(Error::Name(number));
        }
    }
    Ok(())
}

/// The last value of a variable, which is the one that counts.
pub fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let line = text.lines().rfind(|line| is_assignment(line, name))?;
    line.split_once('=').map(|(_, value)| value.trim())
}

/// The text with one assignment to the variable, at its end.
pub(crate) fn with(text: &str, name: &str, value: &str) -> String {
    let others = text.lines().filter(|line| !is_assignment(line, name));
    let mut lines: Vec<_> = others.map(ToString::to_string).collect();
    lines.push([name, "=", value].concat());
    lines.join("\n") + "\n"
}

fn is_assignment(line: &str, name: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(other, _)| other.trim() == name)
}

fn is_name(name: &str) -> bool {
    let is_valid = |c: char| c.is_ascii_alphanumeric() || c == '_';
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(is_valid)
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nul => write!(f, "Environment cannot contain NUL"),
            Self::NoValue(line) => write!(f, "Line {line} needs NAME=value"),
            Self::Name(line) => write!(f, "Invalid variable on line {line}"),
            Self::TooLong(line) => write!(
                f,
                "Value on line {line} exceeds labwc's {MAX_VALUE}-byte limit"
            ),
        }
    }
}

impl core::error::Error for Error {}
