pub mod utilities;

use crate::utilities::build::build;

#[test]
fn build_empty_manifest() {
    build("empty_manifest");
}

#[test]
fn build_empty_recipe() {
    build("empty_recipe");
}
