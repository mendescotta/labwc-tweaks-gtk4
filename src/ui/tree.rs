// SPDX-License-Identifier: GPL-2.0-only
//! An editor for an element and all that is inside of it.
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::section::{is_name, suggestions, template};
use labwc_tweaks_core::xml::{Element, Node};
use std::cell::{Ref, RefCell};
use std::rc::Rc;

/// The indexes of the parents and the element among the children.
type Path = Vec<usize>;

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Up,
    Down,
}

/// A list of all elements, and a form for the selected one.
pub(super) struct Tree {
    pub(super) list: gtk::ListBox,
    pub(super) form: gtk::Box,
    root: RefCell<Element>,
}

impl Tree {
    pub(super) fn new(root: Element) -> Rc<Self> {
        let tree = Rc::new(Self {
            list: gtk::ListBox::new(),
            form: gtk::Box::new(gtk::Orientation::Vertical, 6),
            root: RefCell::new(root),
        });
        tree.fill_list();
        tree.list.connect_row_selected(glib::clone!(
            #[weak]
            tree,
            move |_, _| tree.fill_form()
        ));
        tree
    }

    pub(super) fn root(&self) -> Ref<'_, Element> {
        self.root.borrow()
    }

    /// Changes which elements there are.
    pub(super) fn restructure(&self, change: impl FnOnce(&mut Element)) {
        change(&mut self.root.borrow_mut());
        self.fill_list();
    }

    pub(super) fn remove_selected(&self) {
        if let Some((index, parent)) = self.selected().as_deref().and_then(<[_]>::split_last) {
            self.restructure(|root| {
                if let Some(parent) = root.at_mut(parent) {
                    parent.children.remove(*index);
                }
            });
        }
    }

    pub(super) fn move_selected(&self, direction: Direction) {
        let Some(path) = self.selected() else { return };
        let Some((&index, parent)) = path.split_last() else {
            return;
        };
        let other = match direction {
            Direction::Up => index.checked_sub(1),
            Direction::Down => index.checked_add(1),
        };
        self.restructure(|root| {
            if let (Some(parent), Some(other)) = (root.at_mut(parent), other)
                && other < parent.children.len()
            {
                parent.children.swap(index, other);
            }
        });
    }

    fn selected(&self) -> Option<Path> {
        let index = usize::try_from(self.list.selected_row()?.index()).ok()?;
        let mut paths = Vec::new();
        visit_elements(&self.root(), &mut Path::new(), &mut |path, _| {
            paths.push(path.clone());
        });
        paths.into_iter().nth(index)
    }

    fn edit_selected(&self, edit: impl FnOnce(&mut Element)) {
        let Some(path) = self.selected() else { return };
        if let Some(element) = self.root.borrow_mut().at_mut(&path) {
            edit(element);
        }
    }

    fn fill_list(&self) {
        remove_children(&self.list, gtk::ListBox::remove);
        let mut titles = Vec::new();
        visit_elements(&self.root(), &mut Path::new(), &mut |path, element| {
            titles.push("  ".repeat(path.len()) + &title(element));
        });
        for title in titles {
            let label = gtk::Label::builder()
                .label(title)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            self.list.append(&label);
        }
    }

    fn fill_form(self: &Rc<Self>) {
        remove_children(&self.form, gtk::Box::remove);
        let mut selected = None;
        self.edit_selected(|element| selected = Some(element.clone()));
        let Some(element) = selected else { return };
        self.form.append(&gtk::Label::new(Some(&element.name)));
        for (name, value) in &element.attributes {
            self.form.append(&self.attribute_row(name, value));
        }
        let text = self.add_entry("Element text");
        text.set_text(&element.text().unwrap_or_default());
        text.connect_changed(glib::clone!(
            #[weak(rename_to = tree)]
            self,
            move |entry| tree.edit_selected(|element| element.set_text(&entry.text()))
        ));
        self.add_new_attribute();
        self.add_new_child(suggestions(&element.name));
    }

    fn attribute_row(self: &Rc<Self>, name: &str, value: &str) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let entry = gtk::Entry::builder().text(value).hexpand(true).build();
        let remove = gtk::Button::with_label("Remove");
        row.append(&gtk::Label::new(Some(name)));
        row.append(&entry);
        row.append(&remove);
        let name: Rc<str> = name.into();
        entry.connect_changed(glib::clone!(
            #[weak(rename_to = tree)]
            self,
            #[strong]
            name,
            move |entry| {
                tree.edit_selected(|element| element.set_attribute(&name, &entry.text()));
            }
        ));
        remove.connect_clicked(glib::clone!(
            #[weak(rename_to = tree)]
            self,
            move |_| {
                tree.edit_selected(|element| {
                    element.attributes.retain(|(other, _)| **other != *name);
                });
                tree.fill_form();
            }
        ));
        row
    }

    fn add_new_attribute(self: &Rc<Self>) {
        let name = self.add_entry("New attribute name");
        let value = self.add_entry("New attribute value");
        self.add_button("Add attribute", move |tree| {
            if is_name(&name.text()) {
                tree.edit_selected(|element| element.set_attribute(&name.text(), &value.text()));
                tree.fill_form();
            }
        });
    }

    fn add_new_child(self: &Rc<Self>, suggestions: &str) {
        let name = self.add_entry(suggestions);
        self.add_button("Add child", move |tree| {
            if is_name(&name.text()) {
                let child = Node::Element(template(&name.text()));
                tree.edit_selected(|element| element.children.push(child));
                tree.fill_list();
            }
        });
    }

    fn add_entry(&self, placeholder: &str) -> gtk::Entry {
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some(placeholder));
        self.form.append(&entry);
        entry
    }

    fn add_button(self: &Rc<Self>, label: &str, on_click: impl Fn(&Rc<Self>) + 'static) {
        let button = gtk::Button::with_label(label);
        button.connect_clicked(glib::clone!(
            #[weak(rename_to = tree)]
            self,
            move |_| on_click(&tree)
        ));
        self.form.append(&button);
    }
}

/// Visits the element and all inside of it, in the order of the text.
fn visit_elements(element: &Element, path: &mut Path, visit: &mut impl FnMut(&Path, &Element)) {
    visit(path, element);
    for (index, child) in element.children.iter().enumerate() {
        if let Node::Element(child) = child {
            path.push(index);
            visit_elements(child, path, visit);
            path.pop();
        }
    }
}

fn title(element: &Element) -> String {
    let attributes = element.attributes.iter();
    let attributes: Vec<_> = attributes
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    format!("{} {}", element.name, attributes.join(" "))
}

fn remove_children<T: IsA<gtk::Widget>>(parent: &T, remove: fn(&T, &gtk::Widget)) {
    while let Some(child) = parent.first_child() {
        remove(parent, &child);
    }
}
