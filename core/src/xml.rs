// SPDX-License-Identifier: GPL-2.0-only
//! XML as a tree that keeps comments and the order of attributes. The writer
//! indents elements, and leaves those with text as they are.
mod parser;
mod writer;

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

pub(crate) use parser::is_character;
pub use parser::{Error, Problem};

/// The root element and what is around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    before: Vec<Node>,
    pub root: Element,
    after: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
    Cdata(String),
    Comment(String),
    /// Also has the document type, for example `!DOCTYPE labwc_config`.
    Instruction(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Document {
    pub fn new(root: Element) -> Self {
        Self {
            before: Vec::new(),
            root,
            after: Vec::new(),
        }
    }
}

impl Node {
    pub fn element(&self) -> Option<&Element> {
        match self {
            Self::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn element_mut(&mut self) -> Option<&mut Element> {
        match self {
            Self::Element(element) => Some(element),
            _ => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) | Self::Cdata(text) => Some(text),
            _ => None,
        }
    }
}

impl Element {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn with(name: &str, attributes: &[(&str, &str)]) -> Self {
        let attributes = attributes.iter();
        Self {
            attributes: attributes
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            ..Self::new(name)
        }
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        let attribute = attributes.find(|(other, _)| other == name);
        attribute.map(|(_, value)| value.as_str())
    }

    pub fn set_attribute(&mut self, name: &str, value: &str) {
        let mut attributes = self.attributes.iter_mut();
        match attributes.find(|(other, _)| other == name) {
            Some((_, old)) => value.clone_into(old),
            None => self.attributes.push((name.into(), value.into())),
        }
    }

    pub fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(Node::element)
    }

    /// The element at the indexes of its parents and itself among the children.
    pub fn at_mut(&mut self, path: &[usize]) -> Option<&mut Self> {
        path.iter().try_fold(self, |element, index| {
            element.children.get_mut(*index)?.element_mut()
        })
    }

    /// The first child that fits, which is added if there is none.
    pub(crate) fn child_or_insert(
        &mut self,
        is_child: impl Fn(&Self) -> bool,
        new: impl FnOnce() -> Self,
    ) -> &mut Self {
        let is_child = |node: &Node| node.element().is_some_and(&is_child);
        let index = self.children.iter().position(is_child);
        let index = index.unwrap_or_else(|| {
            self.children.push(Node::Element(new()));
            self.children.len() - 1
        });
        match &mut self.children[index] {
            Node::Element(child) => child,
            _ => unreachable!("found by being an element"),
        }
    }

    /// The text directly in the element, if there is any.
    pub fn text(&self) -> Option<String> {
        let texts: Vec<_> = self.children.iter().filter_map(Node::text).collect();
        (!texts.is_empty()).then(|| texts.concat())
    }

    /// Replaces the text, at the place of the first one. The other children stay.
    pub fn set_text(&mut self, text: &str) {
        let is_text = |node: &Node| node.text().is_some();
        let index = self.children.iter().position(is_text);
        let index = index.unwrap_or(self.children.len());
        self.children.retain(|node| !is_text(node));
        if !text.is_empty() {
            self.children.insert(index, Node::Text(text.into()));
        }
    }
}
