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

// TODO: Test git download.

// TODO: Test tarball index download.

// TODO: Test tarball index download.

// TODO: Test cargo build.

// TODO: Test configure make build.

// TODO: Remove
#[ignore = "TODO"]
#[test]
fn build_bat() {
    build("bat");
}
