// SPDX-License-Identifier: GPL-2.0-only
//! The pages with one row per setting.
use super::layouts::{self, Kind as List};
use super::{curves, scrolled};
use crate::editor::Editor;
use crate::themes;
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::curve;
use labwc_tweaks_core::language::translate;
use labwc_tweaks_core::setting::{ACCEL_PROFILE, CUSTOM, Kind, MATRICES, PAGES, Setting};
use labwc_tweaks_core::setting::{POINTER_SPEED, Page};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The page that also has the curves.
const CURVES: &str = "Mouse";
const DECIMALS: u32 = 2;
/// Switches, and the settings that only count while they are on.
const DEPENDENT: &[(&str, &[&str])] = &[
    ("theme/dropShadows", &["theme/dropShadowsOnTiled"]),
    (
        "focus/followMouse",
        &[
            "focus/followMouseRequiresMovement",
            "focus/raiseOnFocus",
            "focus/raiseOnFocusDelay",
        ],
    ),
];

type Controls = BTreeMap<&'static str, gtk::Widget>;

pub(super) fn add_pages(stack: &gtk::Stack, editor: &Rc<Editor>) {
    let mut controls = Controls::new();
    for page in PAGES {
        let grid = grid(editor, page, &mut controls);
        let title = translate(page.title, editor.session.locale());
        stack.add_titled(&scrolled(&grid), Some(page.title), title);
    }
    bind_dependent(&controls);
    bind_profile(&controls);
}

fn grid(editor: &Rc<Editor>, page: &Page, controls: &mut Controls) -> gtk::Grid {
    let grid = gtk::Grid::builder()
        .row_spacing(16)
        .column_spacing(28)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();
    let mut rows = 0..;
    for (setting, row) in page.settings.iter().zip(&mut rows) {
        let label = gtk::Label::builder()
            .label(translate(setting.label, editor.session.locale()))
            .halign(gtk::Align::Start)
            .wrap(true)
            .max_width_chars(38)
            .build();
        let control = control(editor, setting);
        grid.attach(&label, 0, row, 1, 1);
        grid.attach(&control, 1, row, 1, 1);
        controls.insert(setting.key, control);
    }
    if page.title == CURVES {
        for (name, row) in curve::NAMES.into_iter().zip(rows) {
            let curve = curves::row(editor, name);
            grid.attach(&curve, 0, row, 2, 1);
            controls.insert(name, curve.upcast());
        }
    }
    grid
}

fn control(editor: &Rc<Editor>, setting: &'static Setting) -> gtk::Widget {
    match setting.kind {
        Kind::Switch => switch(editor, setting).upcast(),
        Kind::Whole(min, max, step) => number(editor, setting, (min, max, step), 0).upcast(),
        Kind::Decimal(min, max, step) => {
            number(editor, setting, (min, max, step), DECIMALS).upcast()
        }
        Kind::Choice(all) => choice(editor, setting, all.iter().copied()).upcast(),
        Kind::Matrix => choice(editor, setting, MATRICES.iter().copied()).upcast(),
        Kind::Theme(theme) => {
            let names = themes::names(theme, &editor.session.theme_folders(theme));
            choice(editor, setting, names.iter().map(String::as_str)).upcast()
        }
        Kind::Layouts => list(editor, setting, List::Layouts).upcast(),
        Kind::LayoutOptions => list(editor, setting, List::Switches).upcast(),
        Kind::Buttons | Kind::Text => entry(editor, setting).upcast(),
    }
}

fn switch(editor: &Rc<Editor>, setting: &'static Setting) -> gtk::Switch {
    let value = editor.value(setting).trim().to_ascii_lowercase();
    let switch = gtk::Switch::builder()
        .halign(gtk::Align::End)
        .active(matches!(value.as_str(), "yes" | "true" | "on" | "1"))
        .build();
    let editor = editor.clone();
    switch.connect_active_notify(move |switch| {
        let value = if switch.is_active() { "yes" } else { "no" };
        editor.set(setting, value.into());
    });
    switch
}

fn number(
    editor: &Rc<Editor>,
    setting: &'static Setting,
    (min, max, step): (f64, f64, f64),
    decimals: u32,
) -> gtk::SpinButton {
    let value = editor.value(setting).parse().unwrap_or(min);
    let button = gtk::SpinButton::with_range(min.min(value), max.max(value), step);
    button.set_digits(decimals);
    button.set_value(value);
    let editor = editor.clone();
    button.connect_value_changed(move |button| {
        // Steps add up to numbers such as 0.30000000000000004.
        let scale = f64::from(10_u32.pow(decimals));
        let value = (button.value() * scale).round() / scale;
        editor.set(setting, value.to_string());
    });
    button
}

fn choice<'a>(
    editor: &Rc<Editor>,
    setting: &'static Setting,
    all: impl Iterator<Item = &'a str>,
) -> gtk::DropDown {
    let saved = editor.value(setting);
    let mut all: Vec<&str> = all.collect();
    if !all.contains(&saved.as_str()) {
        all.push(&saved);
    }
    let control = gtk::DropDown::from_strings(&all);
    let selected = all.iter().zip(0..).find(|(value, _)| **value == saved);
    control.set_selected(selected.map_or(0, |(_, index)| index));
    control.set_hexpand(true);
    let editor = editor.clone();
    control.connect_selected_notify(move |control| {
        if let Some(value) = selected_text(control) {
            editor.set(setting, value.into());
        }
    });
    control
}

fn selected_text(control: &gtk::DropDown) -> Option<glib::GString> {
    let item = control.selected_item().and_downcast::<gtk::StringObject>();
    item.map(|item| item.string())
}

fn entry(editor: &Rc<Editor>, setting: &'static Setting) -> gtk::Entry {
    let entry = gtk::Entry::builder()
        .text(editor.value(setting))
        .hexpand(true)
        .build();
    let editor = editor.clone();
    entry.connect_changed(move |entry| editor.set(setting, entry.text().into()));
    entry
}

fn list(editor: &Rc<Editor>, setting: &'static Setting, kind: List) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let entry = entry(editor, setting);
    row.append(&entry);
    row.append(&layouts::button(&entry, kind));
    row
}

fn bind_dependent(controls: &Controls) {
    for (switch, dependent) in DEPENDENT {
        for key in *dependent {
            if let (Some(switch), Some(control)) = (controls.get(switch), controls.get(key)) {
                switch
                    .bind_property("active", control, "sensitive")
                    .sync_create()
                    .build();
            }
        }
    }
}

/// Lets the user change either the speed or the curves, whichever the profile uses.
fn bind_profile(controls: &Controls) {
    let profile = controls.get(ACCEL_PROFILE);
    let Some(profile) = profile.and_then(|control| control.downcast_ref::<gtk::DropDown>()) else {
        return;
    };
    let speed = controls.get(POINTER_SPEED).cloned();
    let curves = curve::NAMES.map(|name| controls.get(name).cloned());
    let update = move |profile: &gtk::DropDown| {
        let is_custom = selected_text(profile).is_some_and(|name| name == CUSTOM);
        if let Some(speed) = &speed {
            speed.set_sensitive(!is_custom);
        }
        for control in curves.iter().flatten() {
            control.set_sensitive(is_custom);
        }
    };
    update(profile);
    profile.connect_selected_notify(update);
}
