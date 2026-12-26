// SPDX-License-Identifier: GPL-2.0-only
//! The configuration of labwc and what may be changed in it, without an operating
//! system.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod config;
pub mod curve;
pub mod edits;
pub mod environment;
pub mod journal;
pub mod language;
pub mod section;
pub mod setting;
mod table;
mod translations;
pub mod xkb;
pub mod xml;

pub use config::Config;
pub use edits::Edits;
