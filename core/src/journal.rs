// SPDX-License-Identifier: GPL-2.0-only
//! What a save replaces, written before it starts so that it can be undone.
use crate::edits::is_environment_file;
use crate::xml::{self, Document, Element, Node};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write as _};

/// The main file of the configuration.
pub const SETTINGS: &str = "rc.xml";

const ROOT: &str = "transaction";
const COMMITTED: &str = "committed";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Journal {
    pub changes: Vec<Change>,
    /// All files are replaced, so there is nothing to undo.
    pub is_committed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Relative to the folder of the configuration.
    pub name: String,
    /// Without it, the file is new.
    pub old: Option<Vec<u8>>,
    pub new: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Xml(xml::Error),
    NotJournal,
    /// A file that a save never replaces.
    Name,
    Data,
}

pub fn is_target(name: &str) -> bool {
    name == SETTINGS || is_environment_file(name)
}

impl Journal {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let root = Document::parse(text).map_err(Error::Xml)?.root;
        if root.name != ROOT {
            return Err(Error::NotJournal);
        }
        Ok(Self {
            changes: root
                .elements()
                .map(parse_change)
                .collect::<Result<_, _>>()?,
            is_committed: root.attribute("state") == Some(COMMITTED),
        })
    }
}

impl fmt::Display for Journal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut root = Element::new(ROOT);
        if self.is_committed {
            root.set_attribute("state", COMMITTED);
        }
        for change in &self.changes {
            let mut file = Element::with("file", &[("name", &change.name)]);
            if let Some(old) = &change.old {
                file.set_attribute("old", &encode(old)?);
            }
            file.set_attribute("new", &encode(&change.new)?);
            root.children.push(Node::Element(file));
        }
        Document::new(root).fmt(f)
    }
}

fn parse_change(file: &Element) -> Result<Change, Error> {
    let name = file.attribute("name").filter(|name| is_target(name));
    let new = file.attribute("new").and_then(decode);
    let old = match file.attribute("old") {
        Some(old) => Some(decode(old).ok_or(Error::Data)?),
        None => None,
    };
    Ok(Change {
        name: name.ok_or(Error::Name)?.into(),
        old,
        new: new.ok_or(Error::Data)?,
    })
}

fn encode(bytes: &[u8]) -> Result<String, fmt::Error> {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(text, "{byte:02x}")?;
    }
    Ok(text)
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let digit = |digit: u8| char::from(digit).to_digit(16);
    let pairs = text.as_bytes().chunks(2).map(|pair| {
        let &[high, low] = pair else { return None };
        u8::try_from(digit(high)? * 16 + digit(low)?).ok()
    });
    pairs.collect()
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "{error}"),
            Self::NotJournal => write!(f, "Unrecognized save journal"),
            Self::Name => write!(f, "Invalid recovery path"),
            Self::Data => write!(f, "Invalid recovery data"),
        }
    }
}

impl core::error::Error for Error {}
