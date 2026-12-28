//! BlackBox OS packages: format, signed repositories, dependency resolution and
//! transactions that either finish or leave the system as it was.
pub mod db;
pub mod format;
pub mod manager;
pub mod repo;
pub mod resolver;
pub mod transaction;

pub use manager::Manager;

/// Progress callback: (stage, detail, percent 0-100).
pub type Progress<'a> = &'a mut dyn FnMut(&str, &str, u32);
