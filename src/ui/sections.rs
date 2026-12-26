// SPDX-License-Identifier: GPL-2.0-only
//! The page and windows for the parts of rc.xml with any number of records.
use super::tree::{Direction, Tree};
use super::{dialog, wrapped_label};
use crate::editor::Editor;
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::section::{self, SECTIONS};
use std::rc::Rc;

const HELP: &str = "Edit collections and advanced options. Select a node to edit text and attributes; add, remove or reorder nested elements. Stage changes here, then Apply in the main window. Command hooks and Execute actions run when labwc invokes them.";

pub(super) fn page(parent: &gtk::ApplicationWindow, editor: &Rc<Editor>) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.append(&wrapped_label(HELP));
    for (title, name) in SECTIONS {
        let button = gtk::Button::with_label(title);
        button.connect_clicked(glib::clone!(
            #[weak]
            parent,
            #[strong]
            editor,
            move |_| open(&parent, &editor, title, name)
        ));
        page.append(&button);
    }
    for (address, title) in [
        (
            "https://labwc.github.io/labwc-config.5.html",
            "Configuration reference",
        ),
        (
            "https://labwc.github.io/labwc-actions.5.html",
            "Available actions and arguments",
        ),
    ] {
        page.append(&gtk::LinkButton::with_label(address, title));
    }
    page
}

fn open(
    parent: &gtk::ApplicationWindow,
    editor: &Rc<Editor>,
    title: &'static str,
    name: &'static str,
) {
    let root = editor.section(name);
    if let Err(error) = section::check(name, &root) {
        let detail = format!(
            "The existing configuration fails validation: {error}. Fix it in rc.xml by hand."
        );
        dialog::show_error(
            parent,
            "This section cannot be opened in the editor",
            &detail,
        );
        return;
    }
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(title)
        .default_width(960)
        .default_height(680)
        .build();
    let tree = Tree::new(root.clone());
    let status = wrapped_label("");
    let tools = tools(&tree, name);
    tools.append(&stage_button(editor, &window, &tree, &status, name));

    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let list = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&tree.list)
        .build();
    let form = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .child(&tree.form)
        .build();
    columns.append(&list);
    columns.append(&form);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.append(&columns);
    content.append(&status);
    content.append(&tools);
    window.set_child(Some(&content));

    // The window is modal, so nothing else can be applied while it is open.
    window.connect_close_request(move |window| {
        if *tree.root() == root {
            return glib::Propagation::Proceed;
        }
        let closed = window.clone();
        dialog::confirm(
            window,
            "Discard unstaged edits in this collection?",
            "Use Stage collection to keep them.",
            move || closed.destroy(),
        );
        glib::Propagation::Stop
    });
    window.present();
}

fn tools(tree: &Rc<Tree>, name: &'static str) -> gtk::Box {
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let add = |label, action: Box<dyn Fn(&Tree)>| {
        let button = gtk::Button::with_label(label);
        button.connect_clicked(glib::clone!(
            #[weak]
            tree,
            move |_| action(&tree)
        ));
        tools.append(&button);
    };
    add("Remove selected", Box::new(Tree::remove_selected));
    add(
        "Move up",
        Box::new(|tree| tree.move_selected(Direction::Up)),
    );
    add(
        "Move down",
        Box::new(|tree| tree.move_selected(Direction::Down)),
    );
    add(
        "Add record",
        Box::new(move |tree| tree.restructure(|root| section::add_record(root, name))),
    );
    tools
}

fn stage_button(
    editor: &Rc<Editor>,
    window: &gtk::Window,
    tree: &Rc<Tree>,
    status: &gtk::Label,
    name: &'static str,
) -> gtk::Button {
    let button = gtk::Button::with_label("Stage collection");
    button.connect_clicked(glib::clone!(
        #[strong]
        editor,
        #[weak]
        window,
        #[weak]
        tree,
        #[weak]
        status,
        move |_| {
            let section = tree.root().clone();
            match editor.stage_section(name, section) {
                Ok(()) => window.destroy(),
                Err(problem) => status.set_text(&problem.to_string()),
            }
        }
    ));
    button
}
