// SPDX-License-Identifier: GPL-2.0-only
//! The page that edits environment files as text.
use super::{dialog, wrapped_label};
use crate::editor::Editor;
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::edits::ENVIRONMENT;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

const HELP: &str = "Environment assignments are read at session startup. Files in environment.d ending in .env override environment in filename order. Values are saved as text; this editor does not execute them.";

struct Page {
    editor: Rc<Editor>,
    name: gtk::Entry,
    text: gtk::TextView,
    status: gtk::Label,
    /// The file that the text is from, and how it was then.
    loaded: RefCell<(String, String)>,
}

pub(super) fn page(editor: &Rc<Editor>) -> gtk::Box {
    let page = Rc::new(Page {
        editor: editor.clone(),
        name: gtk::Entry::builder()
            .placeholder_text("environment or environment.d/90-local.env")
            .text(ENVIRONMENT)
            .build(),
        text: gtk::TextView::builder().monospace(true).build(),
        status: wrapped_label(""),
        loaded: RefCell::default(),
    });
    page.show_file(ENVIRONMENT);
    editor.add_draft(glib::clone!(
        #[weak]
        page,
        #[upgrade_or]
        false,
        move || page.is_changed()
    ));
    let load = gtk::Button::with_label("Load file (new name starts an empty file)");
    load.connect_clicked(glib::clone!(
        #[strong]
        page,
        move |_| page.load()
    ));
    let stage = gtk::Button::with_label("Stage environment file");
    stage.connect_clicked(glib::clone!(
        #[strong]
        page,
        move |_| page.stage()
    ));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.append(&wrapped_label(HELP));
    append_names(&content, editor);
    content.append(&page.name);
    content.append(&load);
    content.append(
        &gtk::ScrolledWindow::builder()
            .vexpand(true)
            .child(&page.text)
            .build(),
    );
    content.append(&page.status);
    content.append(&stage);
    content
}

fn append_names(content: &gtk::Box, editor: &Editor) {
    let files = editor.config().files.keys().map(String::as_str);
    let names: BTreeSet<_> = files.chain([ENVIRONMENT]).collect();
    let names: Vec<_> = names.into_iter().collect();
    content.append(&wrapped_label(&format!(
        "Existing files: {}",
        names.join(", ")
    )));
    let unsupported = editor.saved().unsupported();
    if !unsupported.is_empty() {
        content.append(&wrapped_label(&format!(
            "Unsupported file names in environment.d (they may override values, and environment edits are blocked until renamed): {}",
            unsupported.join(", ")
        )));
    }
}

impl Page {
    fn text(&self) -> String {
        let buffer = self.text.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        text.into()
    }

    fn is_changed(&self) -> bool {
        self.text() != self.loaded.borrow().1
    }

    fn show_file(&self, name: &str) {
        let text = self.editor.file(name).unwrap_or_default();
        self.text.buffer().set_text(&text);
        *self.loaded.borrow_mut() = (name.into(), text);
    }

    fn load(self: &Rc<Self>) {
        let name = self.name.text().trim().to_string();
        let page = self.clone();
        let load = move || {
            page.show_file(&name);
            page.status.set_text(&format!("Loaded {name}."));
        };
        if self.is_changed() {
            self.confirm(
                "Discard the unstaged environment text?",
                "Loading another file replaces the text you have edited but not staged.",
                load,
            );
        } else {
            load();
        }
    }

    fn stage(self: &Rc<Self>) {
        let name = self.name.text().trim().to_string();
        let loaded = self.loaded.borrow().0.clone();
        if loaded == name || self.editor.file(&name).is_none() {
            self.stage_as(&name);
            return;
        }
        let question = format!("Replace the existing file {name}?");
        let detail = format!(
            "The text was loaded from {loaded}. Staging it as {name} replaces that file's contents when applied."
        );
        let page = self.clone();
        self.confirm(&question, &detail, move || page.stage_as(&name));
    }

    fn stage_as(&self, name: &str) {
        let text = self.text();
        let status = match self.editor.stage_file(name, &text) {
            Ok(()) => {
                *self.loaded.borrow_mut() = (name.into(), text);
                format!(
                    "Staged {name}. Use Apply to save; sign in again to use environment changes."
                )
            }
            Err(problem) => problem.to_string(),
        };
        self.status.set_text(&status);
    }

    fn confirm(&self, question: &str, detail: &str, on_yes: impl Fn() + 'static) {
        if let Some(window) = self.name.root().and_downcast::<gtk::Window>() {
            dialog::confirm(&window, question, detail, on_yes);
        }
    }
}
