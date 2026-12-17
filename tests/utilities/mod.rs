#![allow(clippy::missing_panics_doc)]

pub mod assert;
pub mod build;
pub mod command;
pub mod ls;
pub mod serve;

const TEMPORARY_DIRECTORY: &str = env!("CARGO_TARGET_TMPDIR");
const PROJECT_DIRECTORY: &str = env!("CARGO_MANIFEST_DIR");
