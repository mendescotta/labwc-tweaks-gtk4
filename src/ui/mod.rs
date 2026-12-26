// SPDX-License-Identifier: GPL-2.0-only
mod about;
mod command;
mod curves;
mod dialog;
mod environment;
mod layouts;
mod sections;
mod settings;
mod tree;
mod window;

use crate::session::Session;
use gtk::gio::ApplicationFlags;
use gtk::glib;
use gtk::prelude::*;
use std::path::PathBuf;

const APP_ID: &str = "org.labwc.TweaksGtk4";

pub fn run(folder: PathBuf, session: Session) -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(move |app| match app.active_window() {
        Some(window) => window.present(),
        None => window::open(app, folder.clone(), &session).window.present(),
    });
    app.run_with_args::<&str>(&[])
}

fn wrapped_label(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).wrap(true).build()
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().child(child).build()
}
