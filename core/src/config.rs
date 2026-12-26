// SPDX-License-Identifier: GPL-2.0-only
use crate::curve::{self, Curve};
use crate::edits::{ENVIRONMENT, Edits};
use crate::setting::{LAYOUT, LAYOUT_VARIANT, POINTER_SPEED, is_variable};
use crate::xml::{Document, Element, Node};
use crate::{environment, section, xkb};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

const ROOT: &str = "labwc_config";

/// The content of the files that labwc reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub document: Document,
    /// The text of each environment file. Later ones count more.
    pub files: BTreeMap<String, String>,
    /// The variables of the running session, for those that no file has.
    pub session: BTreeMap<String, String>,
}

impl Config {
    pub fn is_valid(document: &Document) -> bool {
        document.root.name == ROOT
    }

    pub fn value(&self, key: &str) -> Option<String> {
        if key == LAYOUT {
            let layouts = self.variable(LAYOUT)?;
            let variants = self.variable(LAYOUT_VARIANT).unwrap_or_default();
            return Some(xkb::merge(layouts, variants));
        }
        if is_variable(key) {
            return self.variable(key).map(String::from);
        }
        if let Some((parent, name)) = key.rsplit_once("/@") {
            return self.find(parent)?.attribute(name).map(String::from);
        }
        // labwc reads a setting from an attribute as well as from an element.
        let attribute = key.rsplit_once('/').and_then(|(parent, name)| {
            let attributes = &self.find(parent)?.attributes;
            attributes
                .iter()
                .find(|(other, _)| other.eq_ignore_ascii_case(name))
        });
        match attribute {
            Some((_, value)) => Some(value.clone()),
            None => self.find(key)?.text(),
        }
    }

    pub fn curve(&self, name: &str) -> Option<Curve> {
        let path = curve_path(name);
        self.find(&path)?;
        let default = Curve::default();
        Some(Curve {
            step: self
                .value(&[&path, "/step"].concat())
                .unwrap_or(default.step),
            points: self
                .value(&[&path, "/points"].concat())
                .unwrap_or(default.points),
        })
    }

    /// All elements of a section in one container.
    pub fn section(&self, name: &str) -> Element {
        section::of(&self.document.root, name)
    }

    /// The configuration after edits that were checked.
    pub fn with(&self, edits: &Edits) -> Self {
        let mut config = self.clone();
        for (name, text) in &edits.files {
            config.files.insert(name.clone(), text.clone());
        }
        for (name, container) in &edits.sections {
            config.replace_section(name, container);
        }
        let has_custom_curves = edits.has_custom_curves(self);
        for (key, value) in &edits.settings {
            if is_variable(key) {
                config.set_variable(key, value);
            } else if *key != POINTER_SPEED || !has_custom_curves {
                config.set(key, value);
            }
        }
        if edits.settings.contains_key(LAYOUT) {
            config.clear_variants();
        }
        for (name, curve) in edits.curves.iter().filter(|_| has_custom_curves) {
            config.set_curve(name, curve.as_ref());
        }
        config
    }

    fn variable(&self, name: &str) -> Option<&str> {
        // The name sorts before the files in the folder.
        let mut files = self.files.values().rev();
        let value = files.find_map(|text| environment::value(text, name));
        value.or_else(|| self.session.get(name).map(String::as_str))
    }

    fn set_variable(&mut self, name: &str, value: &str) {
        let mut files = self.files.values_mut().rev();
        let file = files.find(|text| environment::value(text, name).is_some());
        let text = match file {
            Some(text) => text,
            None => self.files.entry(ENVIRONMENT.into()).or_default(),
        };
        *text = environment::with(text, name, value);
    }

    /// The layouts have their variants with them now.
    fn clear_variants(&mut self) {
        self.files.entry(ENVIRONMENT.into()).or_default();
        for (name, text) in &mut self.files {
            if name == ENVIRONMENT || environment::value(text, LAYOUT_VARIANT).is_some() {
                *text = environment::with(text, LAYOUT_VARIANT, "");
            }
        }
    }

    fn find(&self, path: &str) -> Option<&Element> {
        let root = &self.document.root;
        path.split('/').try_fold(root, |element, name| {
            element.elements().find(|child| matches(child, name))
        })
    }

    /// The element at a path. Those that are missing are added.
    fn create(&mut self, path: &str) -> &mut Element {
        let root = &mut self.document.root;
        path.split('/').fold(root, |element, name| {
            element.child_or_insert(|child| matches(child, name), || new_element(name))
        })
    }

    fn set(&mut self, key: &str, value: &str) {
        if let Some((parent, name)) = key.rsplit_once("/@") {
            self.create(parent).set_attribute(name, value);
            return;
        }
        if let Some((parent, name)) = key.rsplit_once('/') {
            let attributes = &mut self.create(parent).attributes;
            attributes.retain(|(other, _)| !other.eq_ignore_ascii_case(name));
        }
        let element = self.create(key);
        let is_text = |node: &Node| matches!(node, Node::Text(_) | Node::Cdata(_));
        element.children.retain(|node| !is_text(node));
        element.children.push(Node::Text(value.into()));
    }

    fn set_curve(&mut self, name: &str, curve: Option<&Curve>) {
        let Some(curve) = curve else {
            let device = self.create(curve::DEVICE);
            let is_curve = |node: &Node| node.element().is_some_and(|child| matches(child, name));
            device.children.retain(|node| !is_curve(node));
            return;
        };
        let element = self.create(&curve_path(name));
        for (name, value) in [("points", &curve.points), ("step", &curve.step)] {
            let is_value = |node: &Node| node.element().is_some_and(|child| matches(child, name));
            element.children.retain(|node| !is_value(node));
            let mut attributes = element.attributes.iter_mut();
            match attributes.find(|(other, _)| other.eq_ignore_ascii_case(name)) {
                Some((_, old)) => old.clone_from(value),
                None => element.attributes.push((name.into(), value.clone())),
            }
        }
    }

    fn replace_section(&mut self, name: &str, container: &Element) {
        let children = &mut self.document.root.children;
        let is_section = |node: &Node| node.element().is_some_and(|child| child.name == name);
        let index = children.iter().position(is_section);
        let index = index.unwrap_or(children.len());
        children.retain(|node| !is_section(node));
        let new: Vec<_> = container.elements().cloned().map(Node::Element).collect();
        children.splice(index..index, new);
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            document: Document::new(Element::new(ROOT)),
            files: BTreeMap::new(),
            session: BTreeMap::new(),
        }
    }
}

fn curve_path(name: &str) -> String {
    [curve::DEVICE, "/", name].concat()
}

/// Settings of input devices are those for all devices, not for one kind or name.
fn matches(element: &Element, name: &str) -> bool {
    element.name.eq_ignore_ascii_case(name)
        && (name != "device"
            || element
                .attribute("category")
                .is_none_or(|kind| kind == "default")
                && element.attribute("name").is_none())
}

fn new_element(name: &str) -> Element {
    match name {
        "device" => Element::with(name, &[("category", "default")]),
        _ => Element::new(name),
    }
}
