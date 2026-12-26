// SPDX-License-Identifier: GPL-2.0-only
use labwc_tweaks_core::edits::Problem;
use labwc_tweaks_core::{journal, xml};
use std::path::{Path, PathBuf};
use std::{fmt, io};

#[derive(Debug)]
pub enum Error {
    File(PathBuf, io::Error),
    /// A file or folder that is something else, such as a symbolic link.
    Kind(PathBuf),
    NotText(PathBuf),
    Xml(PathBuf, xml::Error),
    /// XML that is not the configuration of labwc.
    NotSettings(PathBuf),
    Locked,
    /// Another program changed the configuration.
    Changed,
    Edits(Problem),
    /// Names of environment files that could undo the changes.
    Unsupported(Vec<String>),
    Journal(PathBuf, journal::Error),
    /// The file was changed after an interrupted save.
    Recovery(PathBuf),
    /// The save failed, and so did putting the old files back if there is a second error.
    Save(Box<Self>, Option<Box<Self>>),
}

impl Error {
    pub(crate) fn file(path: &Path) -> impl FnOnce(io::Error) -> Self {
        |error| Self::File(path.into(), error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Kind(path) => write!(
                f,
                "{} must be a real file or folder, not a symbolic link or something else",
                path.display()
            ),
            Self::NotText(path) => write!(f, "{} is not UTF-8 text", path.display()),
            Self::Xml(path, error) => write!(f, "{}: {error}", path.display()),
            Self::NotSettings(path) => {
                write!(f, "{}: expected labwc_config as XML root", path.display())
            }
            Self::Locked => write!(f, "Another editor is saving this configuration"),
            Self::Changed => write!(
                f,
                "The configuration was changed by another program; reopen before saving"
            ),
            Self::Edits(problem) => write!(f, "{problem}"),
            Self::Unsupported(names) => write!(
                f,
                "Cannot edit environment settings: unsupported file name(s) in environment.d would override them: {}",
                names.join(", ")
            ),
            Self::Journal(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Recovery(path) => write!(
                f,
                "Recovery paused: {} was changed by another program; the save journal is kept",
                path.display()
            ),
            Self::Save(error, None) => {
                write!(f, "{error}. The original files were restored")
            }
            Self::Save(error, Some(recovery)) => write!(f, "{error}. {recovery}"),
        }
    }
}

impl std::error::Error for Error {}
