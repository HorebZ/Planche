pub mod auth;
pub mod board;
pub mod cache;
pub mod description;
pub mod domain;
pub mod error;
pub mod github;
pub mod intent;
pub mod issue;
mod platform;
pub mod repositories;
pub mod sync;
pub mod update;

pub use error::{Error, Result};
pub use platform::clipboard::copy as copy_to_clipboard;

#[cfg(test)]
#[path = "_fixtures/mod.rs"]
pub(crate) mod fixtures;
