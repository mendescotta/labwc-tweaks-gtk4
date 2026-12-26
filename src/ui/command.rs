// SPDX-License-Identifier: GPL-2.0-only
use gtk::gio::{Subprocess, SubprocessFlags};
use gtk::glib;
use std::ffi::OsStr;

const LABWC: &str = "labwc";

/// Makes the running compositor read its configuration again.
pub(super) async fn reload() -> String {
    let labwc = match start("-r", SubprocessFlags::STDERR_SILENCE) {
        Ok(labwc) => labwc,
        Err(error) => return format!("Saved; could not reload labwc: {error}"),
    };
    match labwc.wait_check_future().await {
        Ok(()) => "Saved and reloaded. Environment changes may require signing in again.".into(),
        Err(error) => format!("Saved; labwc reload failed: {error}"),
    }
}

pub(super) async fn build_information() -> String {
    let pipes = SubprocessFlags::STDOUT_PIPE | SubprocessFlags::STDERR_PIPE;
    let Ok(labwc) = start("-v", pipes) else {
        return "Compositor build information unavailable (labwc not installed)".into();
    };
    match labwc.communicate_utf8_future(None).await {
        Ok((output, errors)) => {
            let [output, errors] = [output, errors].map(Option::unwrap_or_default);
            format!("Compositor build: {output} {errors}")
        }
        Err(error) => format!("Build information unavailable: {error}"),
    }
}

fn start(option: &str, flags: SubprocessFlags) -> Result<Subprocess, glib::Error> {
    Subprocess::newv(&[OsStr::new(LABWC), OsStr::new(option)], flags)
}
