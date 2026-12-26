// SPDX-License-Identifier: GPL-2.0-only
use gtk::prelude::*;

/// Asks a question whose safe answer is No.
pub(super) fn confirm(
    parent: &impl IsA<gtk::Window>,
    text: &str,
    detail: &str,
    on_yes: impl Fn() + 'static,
) {
    let dialog = message(parent, text, detail, gtk::ButtonsType::YesNo);
    dialog.set_default_response(gtk::ResponseType::No);
    dialog.connect_response(move |dialog, response| {
        dialog.close();
        if response == gtk::ResponseType::Yes {
            on_yes();
        }
    });
    dialog.present();
}

pub(super) fn show_error(parent: &impl IsA<gtk::Window>, text: &str, detail: &str) {
    let dialog = message(parent, text, detail, gtk::ButtonsType::Close);
    dialog.connect_response(|dialog, _| dialog.close());
    dialog.present();
}

fn message(
    parent: &impl IsA<gtk::Window>,
    text: &str,
    detail: &str,
    buttons: gtk::ButtonsType,
) -> gtk::MessageDialog {
    let dialog = gtk::MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .text(text)
        .buttons(buttons)
        .build();
    if !detail.is_empty() {
        dialog.set_secondary_text(Some(detail));
    }
    dialog
}
