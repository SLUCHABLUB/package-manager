pub mod utilities;

use crate::utilities::build::build;
use indoc::indoc;
use pretty_assertions::assert_eq;

const EXPECTED_DIRECTORY_LAYOUT: &str = indoc! {"
    755 usr
    755 usr/share
    644 usr/share/hello.txt 14
"};

#[test]
fn download_single_file() {
    let dump = build("hello_text");

    assert_eq!(dump.to_string(), EXPECTED_DIRECTORY_LAYOUT);
}

// TODO: Test compression.
#[test]
fn download_tarball() {
    let dump = build("hello_text_tar");

    assert_eq!(dump.to_string(), EXPECTED_DIRECTORY_LAYOUT);
}

// TODO: Test git download.

// TODO: Test tarball index download.
