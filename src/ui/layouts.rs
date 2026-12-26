// SPDX-License-Identifier: GPL-2.0-only
use gtk::glib;
use gtk::prelude::*;
use labwc_tweaks_core::xkb::{self, Item};
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

const RULES: &str = "/usr/share/X11/xkb/rules/evdev.lst";

/// What a list in the environment consists of.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Layouts,
    Switches,
}

/// A button that offers items to add to the list in the entry.
pub(super) fn button(entry: &gtk::Entry, kind: Kind) -> gtk::Button {
    let button = gtk::Button::with_label("Choose…");
    button.connect_clicked(glib::clone!(
        #[weak]
        entry,
        move |_| open(&entry, kind)
    ));
    button
}

fn open(entry: &gtk::Entry, kind: Kind) {
    // Without the list, the entry can still be edited.
    let rules = fs::read_to_string(RULES).unwrap_or_default();
    let (title, items) = match kind {
        Kind::Layouts => ("Add keyboard layout", xkb::layouts(&rules)),
        Kind::Switches => ("Choose layout switch shortcut", xkb::switches(&rules)),
    };
    let dialog = gtk::Window::builder()
        .modal(true)
        .title(title)
        .default_width(600)
        .default_height(480)
        .build();
    let parent = entry.root().and_downcast::<gtk::Window>();
    dialog.set_transient_for(parent.as_ref());

    let items = Rc::new(items);
    let search = gtk::SearchEntry::new();
    let list = list(&items, &search);
    list.connect_row_activated(glib::clone!(
        #[weak]
        entry,
        #[weak]
        dialog,
        move |_, row| {
            if let Some(item) = item(&items, row) {
                entry.set_text(&xkb::with(&entry.text(), item));
                dialog.close();
            }
        }
    ));
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.append(&search);
    content.append(
        &gtk::ScrolledWindow::builder()
            .vexpand(true)
            .child(&list)
            .build(),
    );
    dialog.set_child(Some(&content));
    dialog.present();
}

fn list(items: &Rc<Vec<Item>>, search: &gtk::SearchEntry) -> gtk::ListBox {
    let list = gtk::ListBox::new();
    for item in items.iter() {
        let label = gtk::Label::builder()
            .label(title(item))
            .wrap(true)
            .xalign(0.0)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        list.append(&label);
    }
    let query = Rc::new(RefCell::new(String::new()));
    list.set_filter_func(glib::clone!(
        #[strong]
        items,
        #[strong]
        query,
        move |row| {
            let item = item(&items, row);
            item.is_some_and(|item| title(item).to_lowercase().contains(&*query.borrow()))
        }
    ));
    search.connect_search_changed(glib::clone!(
        #[weak]
        list,
        move |search| {
            *query.borrow_mut() = search.text().to_lowercase();
            list.invalidate_filter();
        }
    ));
    list
}

fn title(item: &Item) -> String {
    format!("{} [{}]", item.description, item.code)
}

fn item<'a>(items: &'a [Item], row: &gtk::ListBoxRow) -> Option<&'a Item> {
    items.get(usize::try_from(row.index()).ok()?)
}
