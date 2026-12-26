// SPDX-License-Identifier: GPL-2.0-only
use super::{about, command, dialog, environment, scrolled, sections, settings, wrapped_label};
use crate::editor::Editor;
use crate::saved::Saved;
use crate::session::Session;
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::language::translate;
use std::path::PathBuf;
use std::rc::Rc;

pub(super) struct Window {
    pub(super) window: gtk::ApplicationWindow,
    status: gtk::Label,
    pages: gtk::Stack,
}

/// Creates a window for the configuration in the folder.
pub(super) fn open(app: &gtk::Application, folder: PathBuf, session: &Session) -> Rc<Window> {
    let status = wrapped_label("");
    status.set_margin_top(12);
    status.set_margin_bottom(12);
    let window = Rc::new(Window {
        window: gtk::ApplicationWindow::builder()
            .application(app)
            .title("Labwc Tweaks")
            .default_width(820)
            .default_height(620)
            .build(),
        status,
        pages: gtk::Stack::builder().hexpand(true).vexpand(true).build(),
    });
    let apply = gtk::Button::builder()
        .label(translate("Apply", session.locale()))
        .sensitive(false)
        .build();
    apply.add_css_class("suggested-action");
    let header = gtk::HeaderBar::new();
    header.pack_end(&apply);
    window.window.set_titlebar(Some(&header));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.window.set_child(Some(&content));
    match Saved::load(folder, session) {
        Ok(saved) => {
            let editor = Rc::new(Editor::new(session.clone(), saved));
            content.append(&window.body());
            window.fill(&editor);
            window.connect(&editor, &apply);
        }
        Err(error) => {
            let text = format!("Cannot load configuration: {error}");
            window.status.set_text(&text);
        }
    }
    content.append(&window.status);
    window
}

impl Window {
    fn body(&self) -> gtk::Box {
        let sidebar = gtk::StackSidebar::new();
        sidebar.set_stack(&self.pages);
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        body.append(&sidebar);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&self.pages);
        body
    }

    fn fill(&self, editor: &Rc<Editor>) {
        settings::add_pages(&self.pages, editor);
        let add = |page: &gtk::Widget, name: &str| {
            let title = translate(name, editor.session.locale());
            self.pages.add_titled(page, Some(name), title);
        };
        let sections = scrolled(&sections::page(&self.window, editor));
        add(sections.upcast_ref(), "Collections");
        add(environment::page(editor).upcast_ref(), "Environment");
        add(about::page(editor).upcast_ref(), "About");
        let folder = editor.saved().folder().display();
        let text = format!("{folder} • Changes are saved when you apply.");
        self.status.set_text(&text);
    }

    fn connect(self: &Rc<Self>, editor: &Rc<Editor>, apply: &gtk::Button) {
        editor.on_change(glib::clone!(
            #[weak]
            apply,
            move |edits, problem| {
                let problem = problem.map(ToString::to_string);
                apply.set_tooltip_text(problem.as_deref());
                apply.set_sensitive(!edits.is_empty() && problem.is_none());
            }
        ));
        apply.connect_clicked(glib::clone!(
            #[strong(rename_to = window)]
            self,
            #[strong]
            editor,
            move |_| window.apply(&editor)
        ));
        let editor = editor.clone();
        self.window.connect_close_request(move |window| {
            if editor.edits().is_empty() && !editor.has_drafts() {
                return glib::Propagation::Proceed;
            }
            let closed = window.clone();
            dialog::confirm(window, "Discard unsaved changes?", "", move || {
                closed.destroy();
            });
            glib::Propagation::Stop
        });
    }

    fn apply(self: &Rc<Self>, editor: &Rc<Editor>) {
        if !editor.has_drafts() {
            self.confirm_and_save(editor);
            return;
        }
        let (window, editor) = (self.clone(), editor.clone());
        dialog::confirm(
            &self.window,
            "Unstaged edits will be lost",
            "Applying rebuilds the window. Environment text that is not staged would be discarded. Apply anyway?",
            move || window.confirm_and_save(&editor),
        );
    }

    fn confirm_and_save(self: &Rc<Self>, editor: &Rc<Editor>) {
        if !editor.edits().need_confirmation() {
            self.save(editor);
            return;
        }
        let (window, editor) = (self.clone(), editor.clone());
        dialog::confirm(
            &self.window,
            "Apply advanced configuration changes?",
            "Bindings and command hooks can execute programs; device/output settings can disable interaction. Confirm the staged changes before saving. Backups and interrupted-save recovery are available.",
            move || window.save(&editor),
        );
    }

    /// Saves and replaces the window with one for the new configuration.
    fn save(&self, editor: &Editor) {
        if let Err(error) = editor.save() {
            self.status.set_text(&format!("Save failed: {error}"));
            return;
        }
        let Some(app) = self.window.application() else {
            return;
        };
        let folder = editor.saved().folder().to_path_buf();
        let new = open(&app, folder, &editor.session);
        if let Some(page) = self.pages.visible_child_name() {
            new.pages.set_visible_child_name(&page);
        }
        new.window.present();
        self.window.destroy();
        new.status.set_text("Saved. Reloading labwc…");
        glib::MainContext::default().spawn_local(async move {
            new.status.set_text(&command::reload().await);
        });
    }
}
