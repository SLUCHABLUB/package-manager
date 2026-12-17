// TODO: We should set up some better testing fixtures

use crate::utilities::build::build;
use crate::utilities::serve::serve_fixture;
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
    serve_fixture("hello_text", 30_000);

    build("hello_text");
}

#[test]
fn build_hello_text_tar() {
    serve_tared_fixture("hello_text", 30_001);

    build("hello_text_tar");
}

#[ignore = "TODO"]
#[test]
fn build_bat() {
    build("bat");
}
