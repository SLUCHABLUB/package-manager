pub mod utilities;

use crate::utilities::build::build;
use crate::utilities::serve::serve_fixture;
use crate::utilities::serve::serve_tared_fixture;
use indoc::indoc;
use pretty_assertions::assert_eq;

const EXPECTED_DIRECTORY_LAYOUT: &str = indoc! {"
    755 usr
    755 usr/share
    644 usr/share/hello.txt 14
"};

#[test]
fn download_single_file() {
    serve_fixture("hello_text", 30_000);

    let dump = build("hello_text");

    assert_eq!(dump.to_string(), EXPECTED_DIRECTORY_LAYOUT);
}

// TODO: Test compression.
#[test]
fn download_tarball() {
    serve_tared_fixture("hello_text", 30_001);

    let dump = build("hello_text_tar");

    assert_eq!(dump.to_string(), EXPECTED_DIRECTORY_LAYOUT);
}

// TODO: Test git download.

// TODO: Test tarball index download.
