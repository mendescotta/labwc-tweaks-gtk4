// SPDX-License-Identifier: GPL-2.0-only
use super::{Document, Element, Node};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

const BYTE_ORDER_MARK: char = '\u{feff}';
/// Elements inside each other. The configuration of labwc needs much less.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub problem: Problem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Character,
    Depth,
    /// An attribute that the element already has.
    Duplicate,
    /// The text ends inside of something.
    End,
    EndTag,
    Entity,
    Markup,
    Name,
    /// Not exactly one element around everything.
    Root,
}

struct Parser<'a> {
    rest: &'a str,
}

impl Document {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut parser = Parser {
            rest: text.trim_start_matches(BYTE_ORDER_MARK),
        };
        parser.document().map_err(|problem| {
            let read = text.strip_suffix(parser.rest).unwrap_or_default();
            Error {
                line: read.matches('\n').count() + 1,
                problem,
            }
        })
    }
}

impl<'a> Parser<'a> {
    fn document(&mut self) -> Result<Document, Problem> {
        self.declaration()?;
        let (mut before, mut root, mut after) = (Vec::new(), None, Vec::new());
        loop {
            self.skip_space();
            if self.rest.is_empty() {
                break;
            }
            let is_after = root.is_some();
            if !is_after && self.rest.starts_with("<!DOCTYPE") {
                before.push(self.document_type()?);
                continue;
            }
            match self.markup(0)? {
                Node::Element(_) if is_after => return Err(Problem::Root),
                Node::Element(element) => root = Some(element),
                Node::Text(_) | Node::Cdata(_) => return Err(Problem::Root),
                node if is_after => after.push(node),
                node => before.push(node),
            }
        }
        Ok(Document {
            before,
            root: root.ok_or(Problem::Root)?,
            after,
        })
    }

    fn declaration(&mut self) -> Result<(), Problem> {
        let after = self.rest.strip_prefix("<?xml");
        let Some(after) = after.filter(|rest| rest.starts_with(is_space)) else {
            return Ok(());
        };
        self.rest = after.trim_start_matches(is_space);
        if self.attribute()?.0 != "version" {
            return Err(Problem::Markup);
        }
        self.skip_space();
        while !self.skip("?>") {
            self.attribute()?;
            self.skip_space();
        }
        Ok(())
    }

    fn document_type(&mut self) -> Result<Node, Problem> {
        self.skip("<");
        let text = characters(self.until(">")?)?;
        // Entities of its own would have to be replaced everywhere.
        if text.contains('[') {
            return Err(Problem::Entity);
        }
        let mut parser = Parser { rest: text };
        parser.skip("!DOCTYPE");
        if !parser.skip_space() {
            return Err(Problem::Markup);
        }
        parser.name()?;
        if !parser.skip_space() && !parser.rest.is_empty() {
            return Err(Problem::Markup);
        }
        Ok(Node::Instruction(text.into()))
    }

    fn markup(&mut self, depth: usize) -> Result<Node, Problem> {
        if self.skip("<!--") {
            let text = characters(self.until("--")?)?;
            return if self.skip(">") {
                Ok(Node::Comment(text.into()))
            } else {
                Err(self.unexpected())
            };
        }
        if self.skip("<![CDATA[") {
            return Ok(Node::Cdata(characters(self.until("]]>")?)?.into()));
        }
        if self.skip("<?") {
            return self.instruction();
        }
        if !self.skip("<") {
            return Err(Problem::Markup);
        }
        self.element(depth).map(Node::Element)
    }

    /// Reads an instruction after its `<?`.
    fn instruction(&mut self) -> Result<Node, Problem> {
        let text = characters(self.until("?>")?)?;
        let mut parser = Parser { rest: text };
        let is_declaration = parser.name()? == "xml";
        if is_declaration || !parser.skip_space() && !parser.rest.is_empty() {
            return Err(Problem::Markup);
        }
        Ok(Node::Instruction(text.into()))
    }

    /// Reads an element after its `<`.
    fn element(&mut self, depth: usize) -> Result<Element, Problem> {
        if depth > MAX_DEPTH {
            return Err(Problem::Depth);
        }
        let mut element = Element::new(self.name()?);
        loop {
            let has_space = self.skip_space();
            if self.skip("/>") {
                return Ok(element);
            }
            if self.skip(">") {
                break;
            }
            if !has_space {
                return Err(self.unexpected());
            }
            let (name, value) = self.attribute()?;
            if element.attribute(name).is_some() {
                return Err(Problem::Duplicate);
            }
            element.attributes.push((name.into(), value));
        }
        while !self.skip("</") {
            if self.rest.starts_with('<') {
                element.children.push(self.markup(depth + 1)?);
                continue;
            }
            let end = self.rest.find('<').ok_or(Problem::End)?;
            let text = self.take(end);
            if text.contains("]]>") {
                return Err(Problem::Markup);
            }
            // Blank text is only layout, unless it continues other text.
            let is_after_text = matches!(element.children.last(), Some(Node::Cdata(_)));
            if is_after_text || !text.trim_matches(is_space).is_empty() {
                element.children.push(Node::Text(decode(text)?));
            }
        }
        if self.name()? != element.name {
            return Err(Problem::EndTag);
        }
        self.skip_space();
        if self.skip(">") {
            Ok(element)
        } else {
            Err(self.unexpected())
        }
    }

    fn attribute(&mut self) -> Result<(&'a str, String), Problem> {
        let name = self.name()?;
        self.skip_space();
        if !self.skip("=") {
            return Err(self.unexpected());
        }
        self.skip_space();
        let value = if self.skip("\"") {
            self.until("\"")?
        } else if self.skip("'") {
            self.until("'")?
        } else {
            return Err(self.unexpected());
        };
        if value.contains('<') {
            return Err(Problem::Markup);
        }
        // In an attribute, only a reference such as `&#10;` is a real line break.
        Ok((name, decode(&value.replace(['\n', '\t'], " "))?))
    }

    fn name(&mut self) -> Result<&'a str, Problem> {
        let is_end = |c: char| !(c.is_alphanumeric() || "_-.:".contains(c));
        let end = self.rest.find(is_end).unwrap_or(self.rest.len());
        let name = self.take(end);
        if name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            Ok(name)
        } else {
            Err(Problem::Name)
        }
    }

    fn unexpected(&self) -> Problem {
        if self.rest.is_empty() {
            Problem::End
        } else {
            Problem::Markup
        }
    }

    fn skip(&mut self, text: &str) -> bool {
        let rest = self.rest.strip_prefix(text);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn skip_space(&mut self) -> bool {
        let rest = self.rest.trim_start_matches(is_space);
        let has_space = rest.len() < self.rest.len();
        self.rest = rest;
        has_space
    }

    /// What is before `end`, which is skipped.
    fn until(&mut self, end: &str) -> Result<&'a str, Problem> {
        let (text, rest) = self.rest.split_once(end).ok_or(Problem::End)?;
        self.rest = rest;
        Ok(text)
    }

    fn take(&mut self, length: usize) -> &'a str {
        let (text, rest) = self.rest.split_at(length);
        self.rest = rest;
        text
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Whether XML can have the character at all.
pub(crate) fn is_character(c: char) -> bool {
    is_space(c) || c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}')
}

fn characters(text: &str) -> Result<&str, Problem> {
    if text.chars().all(is_character) {
        Ok(text)
    } else {
        Err(Problem::Character)
    }
}

/// Replaces the references to characters.
fn decode(text: &str) -> Result<String, Problem> {
    let mut parts = characters(text)?.split('&');
    let mut decoded = String::from(parts.next().unwrap_or_default());
    for part in parts {
        let (name, rest) = part.split_once(';').ok_or(Problem::Entity)?;
        decoded.push(character(name).ok_or(Problem::Entity)?);
        decoded.push_str(rest);
    }
    Ok(decoded)
}

fn character(name: &str) -> Option<char> {
    let code = match name {
        "lt" => return Some('<'),
        "gt" => return Some('>'),
        "amp" => return Some('&'),
        "quot" => return Some('"'),
        "apos" => return Some('\''),
        _ => name.strip_prefix('#')?,
    };
    let code = match code.strip_prefix('x') {
        Some(code) => u32::from_str_radix(code, 16),
        None => code.parse(),
    };
    char::from_u32(code.ok()?).filter(|c| is_character(*c))
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let problem = match self.problem {
            Problem::Character => "a character that XML does not allow",
            Problem::Depth => "too many elements inside each other",
            Problem::Duplicate => "an attribute is repeated",
            Problem::End => "the text ends too early",
            Problem::EndTag => "an end tag does not match its start tag",
            Problem::Entity => "an unknown entity",
            Problem::Markup => "markup that is not valid",
            Problem::Name => "an invalid name",
            Problem::Root => "there must be one root element",
        };
        write!(f, "Malformed XML in line {}: {problem}", self.line)
    }
}

impl core::error::Error for Error {}
