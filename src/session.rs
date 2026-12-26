// SPDX-License-Identifier: GPL-2.0-only
use labwc_tweaks_core::journal::SETTINGS;
use labwc_tweaks_core::setting::Theme;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

const XFCE: &str = "xfce";

/// The environment of the program.
#[derive(Debug, Clone, Default)]
pub struct Session {
    home: PathBuf,
    variables: BTreeMap<OsString, OsString>,
}

impl Session {
    pub fn new(home: PathBuf, variables: BTreeMap<OsString, OsString>) -> Self {
        Self { home, variables }
    }

    pub fn current() -> Self {
        Self::new(gtk::glib::home_dir(), std::env::vars_os().collect())
    }

    /// Where labwc looks for its configuration first.
    pub fn config_folder(&self) -> PathBuf {
        if let Some(folder) = self.get("LABWC_CONFIG_DIR") {
            return folder.into();
        }
        let base = self.folder("XDG_CONFIG_HOME", ".config");
        let xfce = base.join("xfce4/labwc");
        let desktops = self.text("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let is_xfce = desktops
            .split(':')
            .any(|name| name.eq_ignore_ascii_case(XFCE));
        if is_xfce && xfce.join(SETTINGS).is_file() {
            xfce
        } else {
            base.join("labwc")
        }
    }

    /// The files that labwc reads if the user has none.
    pub(crate) fn system_settings(&self) -> impl Iterator<Item = PathBuf> {
        let folders = self.folders("XDG_CONFIG_DIRS", "/etc/xdg");
        folders.map(|folder| folder.join("labwc").join(SETTINGS))
    }

    pub fn theme_folders(&self, theme: Theme) -> Vec<PathBuf> {
        let name = match theme {
            Theme::Window => "themes",
            Theme::Icon | Theme::Cursor => "icons",
        };
        let user = [
            self.home.join(format!(".{name}")),
            self.folder("XDG_DATA_HOME", ".local/share").join(name),
        ];
        let system = self.folders("XDG_DATA_DIRS", "/usr/local/share:/usr/share");
        let system = system.map(|folder| folder.join(name));
        user.into_iter().chain(system).collect()
    }

    /// The variables that are text.
    pub(crate) fn variables(&self) -> BTreeMap<String, String> {
        let variables = self.variables.iter().filter_map(|(name, value)| {
            Some((name.to_str()?.to_string(), value.to_str()?.to_string()))
        });
        variables.collect()
    }

    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        self.get(name)?.to_str()
    }

    pub(crate) fn locale(&self) -> &str {
        let mut names = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter();
        let locale = names.find_map(|name| self.text(name));
        locale.unwrap_or_default()
    }

    fn get(&self, name: &str) -> Option<&OsString> {
        let value = self.variables.get(&OsString::from(name));
        value.filter(|value| !value.is_empty())
    }

    /// A folder of the user. The XDG specification only allows absolute paths.
    fn folder(&self, name: &str, default: &str) -> PathBuf {
        let folder = self.get(name).map(PathBuf::from);
        let folder = folder.filter(|folder| folder.is_absolute());
        folder.unwrap_or_else(|| self.home.join(default))
    }

    fn folders(&self, name: &str, default: &str) -> impl Iterator<Item = PathBuf> {
        let folders = self.get(name).cloned().unwrap_or_else(|| default.into());
        let folders: Vec<_> = std::env::split_paths(&folders).collect();
        folders.into_iter().filter(|folder| folder.is_absolute())
    }
}
