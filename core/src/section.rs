// SPDX-License-Identifier: GPL-2.0-only
//! The parts of rc.xml with any number of records. While one is edited, all elements
//! with its name are inside of one that is only a container.
use crate::setting::number;
use crate::xml::{self, Element, Node};
use alloc::string::String;
use core::fmt;

const CONTAINER: &str = "section";

/// A title, and the name of the elements.
pub const SECTIONS: &[(&str, &str)] = &[
    ("Keyboard bindings", "keyboard"),
    ("Mouse bindings", "mouse"),
    ("Window rules", "windowRules"),
    ("Snap regions", "regions"),
    ("Workspace names", "desktops"),
    ("Fonts by role", "theme"),
    ("Input device categories", "libinput"),
    ("Touch and output mappings", "touch"),
    ("Tablet mappings", "tablet"),
    ("Tablet tools", "tabletTool"),
    ("Output margins", "margin"),
    ("Switcher fields", "windowSwitcher"),
    ("Privileged interfaces", "privilegedInterfaces"),
    ("Core and command hooks", "core"),
    ("Focus", "focus"),
    ("Placement", "placement"),
    ("Resistance", "resistance"),
    ("Snapping", "snapping"),
    ("Resize", "resize"),
    ("Menus", "menu"),
    ("Magnifier", "magnifier"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Character,
    Command,
    FontSize,
    /// The element, and the attribute it lacks.
    Missing(String, &'static str),
    MouseBinding,
    Name,
    /// The setting of a device whose value is outside of its range.
    Range(String),
    Region,
    /// Not a section with this name.
    Unexpected,
}

/// All elements of a section in their container.
pub(crate) fn of(root: &Element, name: &str) -> Element {
    let elements = root.elements().filter(|element| element.name == name);
    Element {
        children: elements.cloned().map(Node::Element).collect(),
        ..Element::new(CONTAINER)
    }
}

pub fn check(name: &str, container: &Element) -> Result<(), Error> {
    let is_known = SECTIONS.iter().any(|(_, section)| *section == name);
    if !is_known || container.elements().any(|element| element.name != name) {
        return Err(Error::Unexpected);
    }
    container.elements().try_for_each(check_element)
}

pub fn is_name(name: &str) -> bool {
    let is_first = |c: char| c.is_ascii_alphabetic() || c == '_';
    let is_valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    name.starts_with(is_first) && name.chars().all(is_valid)
}

fn check_element(element: &Element) -> Result<(), Error> {
    let mut names = element.attributes.iter().map(|(name, _)| name);
    if !is_name(&element.name) || !names.all(|name| is_name(name)) {
        return Err(Error::Name);
    }
    let mut values = element.attributes.iter().map(|(_, value)| value);
    let text = element.text().unwrap_or_default();
    let is_valid = |text: &String| text.chars().all(xml::is_character);
    if !is_valid(&text) || !values.all(is_valid) {
        return Err(Error::Character);
    }
    for name in required_attributes(&element.name) {
        if element
            .attribute(name)
            .is_none_or(|value| value.trim().is_empty())
        {
            return Err(Error::Missing(element.name.clone(), name));
        }
    }
    match element.name.as_str() {
        "region" => check_region(element)?,
        "action" => check_action(element)?,
        "mousebind"
            if element.attribute("button").is_none()
                && element.attribute("direction").is_none() =>
        {
            return Err(Error::MouseBinding);
        }
        "font" => {
            let size = element.attribute("size");
            if size.is_some_and(|size| number(size).is_none_or(|size| size <= 0.0)) {
                return Err(Error::FontSize);
            }
        }
        "device" => check_device(element)?,
        _ => {}
    }
    element.elements().try_for_each(check_element)
}

fn required_attributes(element: &str) -> &'static [&'static str] {
    match element {
        "keybind" => &["key"],
        "context" | "action" => &["name"],
        "region" => &["name", "x", "y", "width", "height"],
        "map" => &["button", "to"],
        _ => &[],
    }
}

fn check_region(region: &Element) -> Result<(), Error> {
    for (name, can_be_zero) in [
        ("x", true),
        ("y", true),
        ("width", false),
        ("height", false),
    ] {
        let value = region
            .attribute(name)
            .and_then(|value| value.strip_suffix('%'));
        let is_valid = value.and_then(number).is_some_and(|percent| {
            (0.0..=100.0).contains(&percent) && (can_be_zero || percent > 0.0)
        });
        if !is_valid {
            return Err(Error::Region);
        }
    }
    Ok(())
}

fn check_action(action: &Element) -> Result<(), Error> {
    let name = action.attribute("name").unwrap_or_default();
    if !name.eq_ignore_ascii_case("Execute") {
        return Ok(());
    }
    let command = action.attribute("command").map(String::from).or_else(|| {
        let mut children = action.elements();
        children.find(|child| child.name == "command")?.text()
    });
    if command.is_none_or(|command| command.trim().is_empty()) {
        return Err(Error::Command);
    }
    Ok(())
}

fn check_device(device: &Element) -> Result<(), Error> {
    for setting in device.elements() {
        let range = match setting.name.as_str() {
            "pointerSpeed" => -1.0..=1.0,
            "rotationAngle" => 0.0..=359.0,
            "scrollFactor" => 0.0..=10000.0,
            _ => continue,
        };
        let value = setting.text().unwrap_or_default();
        if !number(&value).is_some_and(|value| range.contains(&value)) {
            return Err(Error::Range(setting.name.clone()));
        }
    }
    Ok(())
}

/// A new element with the attributes that it usually has.
pub fn template(name: &str) -> Element {
    let attributes: &[_] = match name {
        "keybind" => &[("key", "W-F1")],
        "action" => &[("name", "Execute"), ("command", "")],
        "context" => &[("name", "Root")],
        "mousebind" => &[("button", "Right"), ("action", "Press")],
        "windowRule" => &[("identifier", "app.id")],
        "region" => &[
            ("name", "region"),
            ("x", "0%"),
            ("y", "0%"),
            ("width", "50%"),
            ("height", "100%"),
        ],
        "font" => &[("place", "ActiveWindow")],
        "device" => &[("category", "touchpad")],
        "touch" => &[
            ("deviceName", ""),
            ("mapToOutput", ""),
            ("mouseEmulation", "no"),
        ],
        "tablet" => &[("mapToOutput", ""), ("rotate", "0")],
        "map" => &[("button", "Stylus"), ("to", "Right")],
        _ => &[],
    };
    Element::with(name, attributes)
}

/// Adds a record of the kind that the section is a list of.
pub fn add_record(container: &mut Element, section: &str) {
    let record = match section {
        "keyboard" => "keybind",
        "mouse" => "context",
        "windowRules" => "windowRule",
        "regions" => "region",
        "theme" => "font",
        "libinput" => "device",
        "tablet" => "map",
        "windowSwitcher" => "fields",
        "desktops" => {
            let desktops = child(container, section);
            let mut name = Element::new("name");
            name.set_text("New workspace");
            child(desktops, "names").children.push(Node::Element(name));
            return;
        }
        _ => {
            container.children.push(Node::Element(template(section)));
            return;
        }
    };
    let record = Node::Element(template(record));
    child(container, section).children.push(record);
}

/// The first child with the name, which is added if there is none.
fn child<'a>(parent: &'a mut Element, name: &str) -> &'a mut Element {
    parent.child_or_insert(|child| child.name == name, || template(name))
}

/// The children that an element can have.
pub fn suggestions(element: &str) -> &'static str {
    match element {
        CONTAINER => "Add a record using the button below the tree",
        "keyboard" => "keybind, default, repeatRate, repeatDelay",
        "keybind" | "mousebind" | "windowRule" => "action",
        "mouse" => "context, default, doubleClickTime",
        "context" => "mousebind",
        "windowRules" => "windowRule",
        "regions" => "region",
        "desktops" => "names, initial, popupTime, prefix",
        "names" => "name",
        "theme" => "font, titlebar, name, cornerRadius",
        "font" => "name, size, slant, weight",
        "libinput" => "device",
        "device" => "naturalScroll, pointerSpeed, accelProfile, tap, scrollFactor",
        "tablet" => "area, map",
        "windowSwitcher" => "osd, fields",
        "fields" => "field",
        _ => "Enter a child setting name from labwc-config(5)",
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character => write!(f, "A value has a character that XML does not allow"),
            Self::Command => write!(f, "Execute action requires a command"),
            Self::FontSize => write!(f, "Font size must be positive"),
            Self::Missing(element, attribute) => write!(f, "{element} requires {attribute}"),
            Self::MouseBinding => write!(f, "Mouse binding requires a button or scroll direction"),
            Self::Name => write!(f, "Invalid element or attribute name"),
            Self::Range(name) => write!(f, "Invalid {name} for input device"),
            Self::Region => write!(
                f,
                "Region geometry requires percentages from 0 to 100, with positive size"
            ),
            Self::Unexpected => write!(f, "Unexpected collection element"),
        }
    }
}

impl core::error::Error for Error {}
