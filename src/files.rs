// SPDX-License-Identifier: GPL-2.0-only
//! Files that are replaced as a whole or not at all.
use crate::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const PRIVATE: u32 = 0o600;

/// The content, or nothing if there is no such file.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    optional(fs::read(path)).map_err(Error::file(path))
}

pub(crate) fn check_file(path: &Path) -> Result<(), Error> {
    check(path, fs::FileType::is_file)
}

pub(crate) fn check_folder(path: &Path) -> Result<(), Error> {
    check(path, fs::FileType::is_dir)
}

/// Whether the path has the right type, if it exists. Links are not followed.
fn check(path: &Path, is_right: fn(&fs::FileType) -> bool) -> Result<(), Error> {
    let metadata = optional(fs::symlink_metadata(path)).map_err(Error::file(path))?;
    match metadata {
        Some(metadata) if !is_right(&metadata.file_type()) => Err(Error::Kind(path.into())),
        _ => Ok(()),
    }
}

/// Replaces the file and keeps its permissions.
pub(crate) fn write(path: &Path, content: &[u8]) -> Result<(), Error> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let new = path.with_file_name(name);
    let result = write_new(&new, path, content).map_err(Error::file(path));
    if result.is_err() {
        // The first error is the one to report.
        let _ = fs::remove_file(&new);
    }
    result
}

fn write_new(new: &Path, path: &Path, content: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    let options = options.write(true).create_new(true).mode(PRIVATE);
    let mut file = options.open(new)?;
    if let Some(metadata) = optional(fs::metadata(path))? {
        file.set_permissions(metadata.permissions())?;
    }
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(new, path)?;
    sync_parent(path)
}

pub(crate) fn remove(path: &Path) -> Result<(), Error> {
    optional(fs::remove_file(path)).map_err(Error::file(path))?;
    sync_parent(path).map_err(Error::file(path))
}

fn sync_parent(path: &Path) -> io::Result<()> {
    path.parent()
        .map_or(Ok(()), |folder| File::open(folder)?.sync_all())
}

fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
