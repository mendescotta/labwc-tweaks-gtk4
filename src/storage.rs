// SPDX-License-Identifier: GPL-2.0-only
//! The files in the folder of the configuration. A save replaces all of them or none.
use crate::{Error, files};
use labwc_tweaks_core::edits::{ENVIRONMENT, FRAGMENT_END, FRAGMENTS, is_fragment};
use labwc_tweaks_core::journal::{Change, Journal, SETTINGS};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

const LOCK: &str = ".labwc-tweaks-lock";
const JOURNAL: &str = ".labwc-tweaks-journal";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Files {
    /// By their name in the folder.
    pub contents: BTreeMap<String, Vec<u8>>,
    /// Names of files that labwc reads, but which are not text.
    pub unsupported: Vec<String>,
}

impl Files {
    pub fn read(folder: &Path) -> Result<Self, Error> {
        let mut files = Self::default();
        let mut names = vec![SETTINGS.into(), ENVIRONMENT.into()];
        for name in fragments(&folder.join(FRAGMENTS))? {
            match name.to_str() {
                Some(name) if is_fragment(name) => names.push(format!("{FRAGMENTS}{name}")),
                _ => files.unsupported.push(name.to_string_lossy().into_owned()),
            }
        }
        for name in names {
            if let Some(content) = files::read(&folder.join(&name))? {
                files.contents.insert(name, content);
            }
        }
        files.unsupported.sort();
        Ok(files)
    }
}

/// The names of the environment files that labwc reads in a folder.
fn fragments(folder: &Path) -> Result<Vec<OsString>, Error> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::File(folder.into(), error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Error::file(folder))?;
        let name = entry.file_name();
        let is_fragment = name.as_encoded_bytes().ends_with(FRAGMENT_END.as_bytes());
        if is_fragment && entry.path().is_file() {
            names.push(name);
        }
    }
    Ok(names)
}

/// Keeps other editors from saving until it is dropped.
pub fn lock(folder: &Path) -> Result<File, Error> {
    let path = folder.join(LOCK);
    fs::create_dir_all(folder).map_err(Error::file(folder))?;
    files::check_file(&path)?;
    let mut options = OpenOptions::new();
    let options = options.create(true).truncate(false).write(true);
    let file = options.open(&path).map_err(Error::file(&path))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Error::Locked),
        Err(TryLockError::Error(error)) => Err(Error::File(path, error)),
    }
}

/// Puts the old files back if a save was interrupted.
pub fn recover(folder: &Path) -> Result<(), Error> {
    let path = folder.join(JOURNAL);
    files::check_file(&path)?;
    let Some(content) = files::read(&path)? else {
        return Ok(());
    };
    let text = String::from_utf8(content).map_err(|_| Error::NotText(path.clone()))?;
    let journal = Journal::parse(&text).map_err(|error| Error::Journal(path.clone(), error))?;
    if !journal.is_committed {
        restore(folder, &journal.changes)?;
    }
    files::remove(&path)
}

fn restore(folder: &Path, changes: &[Change]) -> Result<(), Error> {
    for change in changes {
        let path = check_target(folder, &change.name)?;
        let current = files::read(&path)?;
        if current != change.old && current.as_ref() != Some(&change.new) {
            return Err(Error::Recovery(path));
        }
    }
    for change in changes {
        let path = folder.join(&change.name);
        match &change.old {
            Some(old) => files::write(&path, old)?,
            None => files::remove(&path)?,
        }
    }
    Ok(())
}

/// Replaces the files, after a backup of each.
pub fn save(folder: &Path, changes: Vec<Change>) -> Result<(), Error> {
    check_unchanged(folder, &changes)?;
    for change in &changes {
        if let Some(parent) = folder.join(&change.name).parent() {
            fs::create_dir_all(parent).map_err(Error::file(parent))?;
        }
        if let Some(old) = &change.old {
            files::write(&folder.join(format!("{}.bak", change.name)), old)?;
        }
    }
    let journal = Journal {
        changes,
        is_committed: false,
    };
    write_journal(folder, &journal)?;
    replace(folder, journal).map_err(|error| {
        let recovery = recover(folder).err().map(Box::new);
        Error::Save(Box::new(error), recovery)
    })
}

fn replace(folder: &Path, mut journal: Journal) -> Result<(), Error> {
    check_unchanged(folder, &journal.changes)?;
    for change in &journal.changes {
        files::write(&folder.join(&change.name), &change.new)?;
    }
    journal.is_committed = true;
    write_journal(folder, &journal)?;
    recover(folder)
}

fn check_unchanged(folder: &Path, changes: &[Change]) -> Result<(), Error> {
    for change in changes {
        if files::read(&check_target(folder, &change.name)?)? != change.old {
            return Err(Error::Changed);
        }
    }
    Ok(())
}

/// The path of a file to replace. Neither it nor its folder may be a link.
fn check_target(folder: &Path, name: &str) -> Result<PathBuf, Error> {
    let path = folder.join(name);
    if let Some(parent) = path.parent().filter(|parent| *parent != folder) {
        files::check_folder(parent)?;
    }
    files::check_file(&path)?;
    Ok(path)
}

fn write_journal(folder: &Path, journal: &Journal) -> Result<(), Error> {
    files::write(&folder.join(JOURNAL), journal.to_string().as_bytes())
}
