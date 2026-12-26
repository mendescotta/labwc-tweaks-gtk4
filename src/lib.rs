// SPDX-License-Identifier: GPL-2.0-only
//! Settings of the labwc compositor.
#![forbid(unsafe_code)]

pub mod cli;
pub mod editor;
pub mod error;
mod files;
pub mod saved;
pub mod session;
pub mod storage;
pub mod themes;
pub mod ui;

pub use error::Error;
