// SPDX-License-Identifier: GPL-2.0-only
use crate::editor::Editor;
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::curve::Curve;
use std::rc::Rc;

pub(super) fn row(editor: &Rc<Editor>, name: &'static str) -> gtk::Box {
    let saved = editor.config().curve(name);
    let define = gtk::CheckButton::with_label(&format!("Define {name}"));
    define.set_active(saved.is_some());
    let saved = saved.unwrap_or_default();
    let step = entry("Step > 0", &saved.step);
    let points = entry("2–32 non-negative points", &saved.points);

    let row = gtk::Box::new(gtk::Orientation::Vertical, 6);
    row.append(&define);
    for entry in [&step, &points] {
        define
            .bind_property("active", entry, "sensitive")
            .sync_create()
            .build();
        row.append(entry);
    }

    let update: Rc<dyn Fn()> = Rc::new(glib::clone!(
        #[strong]
        editor,
        #[weak]
        define,
        #[weak]
        step,
        #[weak]
        points,
        move || {
            let curve = define.is_active().then(|| Curve {
                step: step.text().into(),
                points: points.text().into(),
            });
            editor.set_curve(name, curve);
        }
    ));
    for entry in [&step, &points] {
        let update = update.clone();
        entry.connect_changed(move |_| update());
    }
    define.connect_toggled(move |_| update());
    row
}

fn entry(placeholder: &str, text: &str) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(placeholder));
    entry.set_text(text);
    entry
}
