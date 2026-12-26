// SPDX-License-Identifier: GPL-2.0-only
use labwc_tweaks_core::setting::Theme;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// It comes with GTK, so it is there without files.
const BUILT_IN: &str = "Adwaita";
const CURSORS: &str = "cursors";

/// The names of installed themes, after an empty one for none.
pub fn names(theme: Theme, folders: &[PathBuf]) -> BTreeSet<String> {
    let mut names = BTreeSet::from([String::new(), BUILT_IN.into()]);
    // A folder that cannot be read has no themes to offer.
    let entries = folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok());
    for entry in entries.flatten().flatten() {
        if is_theme(theme, &entry.path()) {
            names.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names
}

fn is_theme(theme: Theme, folder: &Path) -> bool {
    match theme {
        Theme::Window => {
            let is_file = |name| folder.join(name).is_file();
            is_file("labwc/themerc") || is_file("openbox-3/themerc")
        }
        Theme::Cursor => folder.join(CURSORS).is_dir(),
        Theme::Icon => folder.join("index.theme").is_file() && has_icons(folder),
    }
}

/// Whether there is more than cursors.
fn has_icons(folder: &Path) -> bool {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut folders = entries.filter(|entry| entry.path().is_dir());
    folders.any(|entry| entry.file_name() != CURSORS)
}
