use crate::utilities::build::build;
use indoc::indoc;
use pretty_assertions::assert_eq;

pub mod utilities;

const EXPECTED_CARGO_DIRECTORY_LAYOUT: &str = indoc! {"
    755 usr
    755 usr/bin
    755 usr/bin/hello-world 441040
"};

#[test]
#[cfg_attr(
    not(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")),
    ignore = "uses x86_64 linux gnu specific recipes"
)]
fn build_with_cargo() {
    let dump = build("hello.rs");

    assert_eq!(dump.to_string(), EXPECTED_CARGO_DIRECTORY_LAYOUT);
}

// TODO: Test configure make build.
