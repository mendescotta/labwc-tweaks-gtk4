// SPDX-License-Identifier: GPL-2.0-only
use crate::Error;
use crate::saved::Saved;
use crate::session::Session;
use labwc_tweaks_core::curve::Curve;
use labwc_tweaks_core::edits::Problem;
use labwc_tweaks_core::setting::Setting;
use labwc_tweaks_core::xml::Element;
use labwc_tweaks_core::{Config, Edits};
use std::cell::{Ref, RefCell};

type Listener = Box<dyn Fn(&Edits, Option<&Problem>)>;

/// The saved configuration and what the user changed since.
pub struct Editor {
    pub session: Session,
    saved: Saved,
    edits: RefCell<Edits>,
    listener: RefCell<Option<Listener>>,
    drafts: RefCell<Vec<Box<dyn Fn() -> bool>>>,
}

impl Editor {
    pub fn new(session: Session, saved: Saved) -> Self {
        Self {
            session,
            saved,
            edits: RefCell::default(),
            listener: RefCell::default(),
            drafts: RefCell::default(),
        }
    }

    pub fn saved(&self) -> &Saved {
        &self.saved
    }

    pub fn config(&self) -> &Config {
        self.saved.config()
    }

    pub fn edits(&self) -> Ref<'_, Edits> {
        self.edits.borrow()
    }

    /// Calls the function after each edit, with what is wrong with all of them.
    pub fn on_change(&self, listener: impl Fn(&Edits, Option<&Problem>) + 'static) {
        *self.listener.borrow_mut() = Some(Box::new(listener));
    }

    /// Adds a check for text that was changed, but which is not in the edits yet.
    pub fn add_draft(&self, is_changed: impl Fn() -> bool + 'static) {
        self.drafts.borrow_mut().push(Box::new(is_changed));
    }

    pub fn has_drafts(&self) -> bool {
        self.drafts.borrow().iter().any(|is_changed| is_changed())
    }

    /// The saved value of a setting, or its default.
    pub fn value(&self, setting: &Setting) -> String {
        let value = self.config().value(setting.key);
        value.unwrap_or_else(|| setting.default.into())
    }

    pub fn set(&self, setting: &Setting, value: String) {
        let is_saved = value == self.value(setting);
        let mut edits = self.edits.borrow_mut();
        if is_saved {
            edits.settings.remove(setting.key);
        } else {
            edits.settings.insert(setting.key, value);
        }
        drop(edits);
        self.notify();
    }

    pub fn set_curve(&self, name: &'static str, curve: Option<Curve>) {
        let is_saved = curve == self.config().curve(name);
        let mut edits = self.edits.borrow_mut();
        if is_saved {
            edits.curves.remove(name);
        } else {
            edits.curves.insert(name, curve);
        }
        drop(edits);
        self.notify();
    }

    pub fn section(&self, name: &str) -> Element {
        let edited = self.edits.borrow().sections.get(name).cloned();
        edited.unwrap_or_else(|| self.config().section(name))
    }

    pub fn stage_section(&self, name: &'static str, section: Element) -> Result<(), Problem> {
        let is_saved = section == self.config().section(name);
        self.stage(|edits| {
            if is_saved {
                edits.sections.remove(name);
            } else {
                edits.sections.insert(name, section);
            }
        })
    }

    /// The text of an environment file, if it exists.
    pub fn file(&self, name: &str) -> Option<String> {
        let edited = self.edits.borrow().files.get(name).cloned();
        edited.or_else(|| self.config().files.get(name).cloned())
    }

    pub fn stage_file(&self, name: &str, text: &str) -> Result<(), Problem> {
        self.stage(|edits| {
            edits.files.insert(name.into(), text.into());
        })
    }

    pub fn save(&self) -> Result<(), Error> {
        self.saved.save(&self.edits.borrow())
    }

    /// Makes an edit only if all edits are valid with it.
    fn stage(&self, edit: impl FnOnce(&mut Edits)) -> Result<(), Problem> {
        let mut edits = self.edits.borrow().clone();
        edit(&mut edits);
        edits.check(self.config())?;
        *self.edits.borrow_mut() = edits;
        self.notify();
        Ok(())
    }

    fn notify(&self) {
        let edits = self.edits.borrow();
        let problem = edits.check(self.config()).err();
        if let Some(listener) = &*self.listener.borrow() {
            listener(&edits, problem.as_ref());
        }
    }
}
