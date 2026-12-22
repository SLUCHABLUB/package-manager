use crate::utilities::build::build;
use crate::utilities::serve::serve_tared_fixture;
use indoc::indoc;
use pretty_assertions::assert_eq;

pub mod utilities;

const EXPECTED_CARGO_DIRECTORY_LAYOUT: &str = indoc! {"
    755 usr
    755 usr/bin
    755 usr/bin/hello-world 444920
"};

#[test]
#[cfg_attr(
    not(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")),
    ignore = "uses x86_64 linux gnu specific recipes"
)]
fn build_with_cargo() {
    serve_tared_fixture("hello-rs", 30_002);
    serve_tared_fixture("cargo", 30_003);
    serve_tared_fixture("cc", 30_004);
    serve_tared_fixture("ld", 30_005);

    let dump = build("hello.rs");

    assert_eq!(dump.to_string(), EXPECTED_CARGO_DIRECTORY_LAYOUT);
}

// TODO: Test configure make build.
