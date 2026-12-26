// SPDX-License-Identifier: GPL-2.0-only
use super::{command, wrapped_label};
use crate::editor::Editor;
use gtk::glib;
use gtk::prelude::*;

const TEXTS: &[&str] = &[
    "Labwc Tweaks GTK4",
    env!("CARGO_PKG_VERSION"),
    "Native GTK4 desktop settings • GPL-2.0-only",
    "An independent project, not affiliated with or endorsed by labwc.\nBased on labwc-tweaks and labwc-tweaks-gtk.",
];
const VARIABLES: &[&str] = &[
    "LABWC_VER",
    "LABWC_PID",
    "XDG_CURRENT_DESKTOP",
    "WAYLAND_DISPLAY",
];

pub(super) fn page(editor: &Editor) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    for text in TEXTS {
        page.append(&wrapped_label(text));
    }
    page.append(&gtk::LinkButton::with_label(
        "https://github.com/labwc/labwc-tweaks",
        "Upstream labwc-tweaks",
    ));
    append_detail(&page, &editor.saved().folder().display().to_string());
    for name in VARIABLES {
        let value = editor.session.text(name).unwrap_or("Unknown");
        append_detail(&page, &format!("{name}: {value}"));
    }
    let build = append_detail(&page, "Reading compositor build information…");
    glib::MainContext::default().spawn_local(async move {
        build.set_text(&command::build_information().await);
    });
    page
}

/// Text that is useful to copy.
fn append_detail(page: &gtk::Box, text: &str) -> gtk::Label {
    let label = wrapped_label(text);
    label.set_selectable(true);
    page.append(&label);
    label
}
