pub mod utilities;

use crate::utilities::build::build;
use pretty_assertions::assert_eq;

const EXPECTED_DIRECTORY_LAYOUT: &str = "";

#[test]
fn build_empty_manifest() {
    let dump = build("empty_manifest");

    assert_eq!(dump.to_string(), EXPECTED_DIRECTORY_LAYOUT);
}

#[test]
fn build_empty_recipe() {
    let dump = build("empty_recipe");

    assert_eq!(dump.to_string(), EXPECTED_DIRECTORY_LAYOUT);
}
