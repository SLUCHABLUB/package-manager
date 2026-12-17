pub mod utilities;

use crate::utilities::build::build;
use crate::utilities::serve::serve_fixture;
use crate::utilities::serve::serve_tared_fixture;

#[test]
fn download_single_file() {
    serve_fixture("hello_text", 30_000);

    build("hello_text");
}

#[test]
fn download_tarball() {
    serve_tared_fixture("hello_text", 30_001);

    build("hello_text_tar");
}

// TODO: Test git download.

// TODO: Test tarball index download.
