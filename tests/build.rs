// TODO: We should set up some better testing fixtures

use crate::utilities::build::build;
use crate::utilities::serve::serve_tared_fixture;

pub mod utilities;

// TODO: Add a test_build macro.

#[test]
fn build_empty_manifest() {
    build("empty_manifest");
}

#[test]
fn build_empty_recipe() {
    build("empty_recipe");
}

#[test]
fn build_hello_text() {
    serve_tared_fixture("hello_text");

    build("hello_text_tar");
}

#[ignore = "TODO"]
#[test]
fn build_bat() {
    build("bat");
}
