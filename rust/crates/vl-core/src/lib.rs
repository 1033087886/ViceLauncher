//! Platform-neutral models and rules for ViceLauncher.

pub mod controller;
mod error;
pub mod paths;
pub mod recipe;
pub mod runner;
pub mod settings;
pub mod theme;

pub use error::CoreError;

/// "1 file", "3 files".
pub fn count_text(count: impl std::fmt::Display, noun: &str) -> String {
    let count = count.to_string();
    let plural = if count == "1" { "" } else { "s" };
    format!("{count} {noun}{plural}")
}
