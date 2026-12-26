// SPDX-License-Identifier: GPL-2.0-only
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

pub const USAGE: &str =
    "Usage: labwc-tweaks-gtk4 [-C DIRECTORY | --config-dir DIRECTORY] [--version]";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Opens the window for this folder, or for the one that labwc uses.
    Open(Option<PathBuf>),
    Version,
    Help,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NoFolder,
    Unknown(OsString),
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Command, Error> {
    let mut arguments = arguments.into_iter();
    let mut folder = None;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("-C" | "--config-dir") => {
                folder = Some(arguments.next().ok_or(Error::NoFolder)?.into());
            }
            Some("--version") => return Ok(Command::Version),
            Some("-h" | "--help") => return Ok(Command::Help),
            _ => return Err(Error::Unknown(argument)),
        }
    }
    Ok(Command::Open(folder))
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder => write!(f, "--config-dir requires a directory"),
            Self::Unknown(option) => write!(f, "Unknown option: {}", option.display()),
        }
    }
}

impl std::error::Error for Error {}
