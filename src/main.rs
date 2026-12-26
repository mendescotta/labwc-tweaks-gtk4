// SPDX-License-Identifier: GPL-2.0-only
#![forbid(unsafe_code)]

use gtk::glib::ExitCode;
use labwc_tweaks_gtk4::cli::{self, Command};
use labwc_tweaks_gtk4::session::Session;
use labwc_tweaks_gtk4::ui;

fn main() -> ExitCode {
    match cli::parse(std::env::args_os().skip(1)) {
        Ok(Command::Open(folder)) => {
            let session = Session::current();
            let folder = folder.unwrap_or_else(|| session.config_folder());
            return ui::run(folder, session);
        }
        Ok(Command::Version) => println!("labwc-tweaks-gtk4 {}", env!("CARGO_PKG_VERSION")),
        Ok(Command::Help) => println!("{}", cli::USAGE),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
