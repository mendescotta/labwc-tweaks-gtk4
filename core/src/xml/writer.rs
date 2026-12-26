// SPDX-License-Identifier: GPL-2.0-only
use super::{Document, Element, Node};
use alloc::string::String;
use core::fmt;

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";
const INDENT: &str = "  ";

/// What was written last inside an element.
#[derive(PartialEq, Eq)]
enum Last {
    Nothing,
    Markup,
    Text,
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::from(DECLARATION);
        for node in &self.before {
            start_line(&mut out, 0);
            write_node(&mut out, node, 0);
        }
        start_line(&mut out, 0);
        write_element(&mut out, &self.root, 0);
        for node in &self.after {
            start_line(&mut out, 0);
            write_node(&mut out, node, 0);
        }
        f.write_str(&out)
    }
}

fn write_node(out: &mut String, node: &Node, level: usize) {
    let parts = match node {
        Node::Element(element) => return write_element(out, element, level),
        Node::Text(text) => return escape_text(out, text),
        Node::Cdata(text) => ["<![CDATA[", &text.replace("]]>", "]]]]><![CDATA[>"), "]]>"].concat(),
        Node::Comment(text) => ["<!--", text, "-->"].concat(),
        Node::Instruction(text) if text.starts_with('!') => ["<", text, ">"].concat(),
        Node::Instruction(text) => ["<?", text, "?>"].concat(),
    };
    out.push_str(&parts);
}

fn write_element(out: &mut String, element: &Element, level: usize) {
    out.push('<');
    out.push_str(&element.name);
    for (name, value) in &element.attributes {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_attribute(out, value);
        out.push('"');
    }
    if element.children.is_empty() {
        out.push_str(" />");
        return;
    }
    out.push('>');
    let mut last = Last::Nothing;
    for node in &element.children {
        let is_text = node.text().is_some();
        // Next to text, a new line would become part of it.
        if !is_text && last != Last::Text {
            start_line(out, level + 1);
        }
        write_node(out, node, level + 1);
        last = if is_text { Last::Text } else { Last::Markup };
    }
    if last == Last::Markup {
        start_line(out, level);
    }
    out.push_str("</");
    out.push_str(&element.name);
    out.push('>');
}

fn start_line(out: &mut String, level: usize) {
    out.push('\n');
    out.push_str(&INDENT.repeat(level));
}

fn escape_text(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(c),
        }
    }
}

fn escape_attribute(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            '\t' => out.push_str("&#x9;"),
            _ => out.push(c),
        }
    }
}
