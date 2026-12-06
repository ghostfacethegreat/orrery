//! .Bat terminal workstation manager.
//!
//! This crate is the native implementation of the `dotbat` CLI. The Python
//! implementation remains in `lib/orrery` until feature parity is verified.

pub mod backup;
pub mod banner;
pub mod brew;
pub mod catalog;
pub mod config;
pub mod doctor;
pub mod install;
pub mod paths;
pub mod projects;
pub mod setup;
pub mod state;
pub mod system;
pub mod ui;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PRODUCT: &str = ".Bat";
pub const TAGLINE: &str = "One environment. One installation. Complete control.";
