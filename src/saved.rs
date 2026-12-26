// SPDX-License-Identifier: GPL-2.0-only
use crate::session::Session;
use crate::storage::{self, Files};
use crate::{Error, files};
use labwc_tweaks_core::journal::{Change, SETTINGS};
use labwc_tweaks_core::xml::Document;
use labwc_tweaks_core::{Config, Edits};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The configuration as it is on disk.
#[derive(Debug)]
pub struct Saved {
    folder: PathBuf,
    config: Config,
    files: Files,
}

impl Saved {
    pub fn load(folder: PathBuf, session: &Session) -> Result<Self, Error> {
        // Without a folder there is nothing to protect, and reading does not create one.
        let _lock = folder
            .is_dir()
            .then(|| storage::lock(&folder))
            .transpose()?;
        storage::recover(&folder)?;
        let files = Files::read(&folder)?;
        let mut texts = BTreeMap::new();
        for (name, content) in &files.contents {
            texts.insert(name.clone(), text(&folder.join(name), content.clone())?);
        }
        let document = match texts.remove(SETTINGS) {
            Some(text) => Some(parse(&folder.join(SETTINGS), &text)?),
            None => system_settings(session)?,
        };
        let default = Config::default();
        Ok(Self {
            folder,
            config: Config {
                document: document.unwrap_or(default.document),
                files: texts,
                session: session.variables(),
            },
            files,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Names of environment files that cannot be shown, but which labwc reads.
    pub fn unsupported(&self) -> &[String] {
        &self.files.unsupported
    }

    /// Writes the files that the edits change.
    pub fn save(&self, edits: &Edits) -> Result<(), Error> {
        edits.check(&self.config).map_err(Error::Edits)?;
        if edits.changes_environment() && !self.files.unsupported.is_empty() {
            return Err(Error::Unsupported(self.files.unsupported.clone()));
        }
        let _lock = storage::lock(&self.folder)?;
        storage::recover(&self.folder)?;
        if Files::read(&self.folder)? != self.files {
            return Err(Error::Changed);
        }
        storage::save(&self.folder, self.changes(edits))
    }

    fn changes(&self, edits: &Edits) -> Vec<Change> {
        let config = self.config.with(edits);
        let mut texts = config.files;
        texts.retain(|name, text| self.config.files.get(name) != Some(text));
        if config.document != self.config.document {
            texts.insert(SETTINGS.into(), config.document.to_string());
        }
        let changes = texts.into_iter().map(|(name, text)| Change {
            old: self.files.contents.get(&name).cloned(),
            new: text.into_bytes(),
            name,
        });
        changes.collect()
    }
}

fn system_settings(session: &Session) -> Result<Option<Document>, Error> {
    for path in session.system_settings() {
        if let Some(content) = files::read(&path)? {
            return parse(&path, &text(&path, content)?).map(Some);
        }
    }
    Ok(None)
}

fn text(path: &Path, content: Vec<u8>) -> Result<String, Error> {
    String::from_utf8(content).map_err(|_| Error::NotText(path.into()))
}

fn parse(path: &Path, text: &str) -> Result<Document, Error> {
    let document = Document::parse(text).map_err(|error| Error::Xml(path.into(), error))?;
    if Config::is_valid(&document) {
        Ok(document)
    } else {
        Err(Error::NotSettings(path.into()))
    }
}
