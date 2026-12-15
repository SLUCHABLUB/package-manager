// TODO: We should set up some better testing fixtures

mod utilities;

use crate::utilities::assert::assert_no_error_logs;
use crate::utilities::assert::assert_no_stdout;
use crate::utilities::assert::assert_success;
use crate::utilities::command::create_command;
use crate::utilities::command::run_command_in;
use crate::utilities::command::set_environment;

use crate::utilities::assert::ResultExtension as _;
use fs_err::create_dir_all;
use std::io;
use std::os::unix;
use std::path::Path;
use std::path::PathBuf;

fn symlink(original: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    // Symlinks are freaky on some weird OSes.
    match unix::fs::symlink(original, to) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        result => result,
    }
}

struct BuildDirectories {
    test: PathBuf,
    system_image: PathBuf,
    home: PathBuf,
}

fn setup_build(directory: &str, manifest_name: &str) -> BuildDirectories {
    let test_directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(directory);
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets");

    let system_image = test_directory.join("system_image");
    let home = test_directory.join("home");

    create_dir_all(&system_image).assert_ok();
    create_dir_all(&home).assert_ok();

    symlink(
        assets.join("manifests").join(manifest_name),
        test_directory.join("manifest.toml"),
    )
    .assert_ok();
    if !test_directory.join("recipes").exists() {
        symlink(assets.join("recipes"), test_directory.join("recipes")).assert_ok();
    }

    BuildDirectories {
        test: test_directory,
        system_image,
        home,
    }
}

fn build(manifest_basename: &str) {
    let directories = setup_build(
        &format!("build_{manifest_basename}"),
        &format!("{manifest_basename}.toml"),
    );

    let mut command = create_command();

    command.arg("update");

    command.args(["--manifest", "manifest.toml"]);
    command.arg("--root").arg(&directories.system_image);

    // TODO: Don't force landlock here.
    command.args(["--sandbox", "landlock"]);

    set_environment(&mut command, &directories.home);

    let output = run_command_in(command, &directories.test);

    assert_success(&output);
    assert_no_error_logs(&output);
    assert_no_stdout(&output);
}

#[test]
fn build_null() {
    build("null");
}

#[ignore = "TODO"]
#[test]
fn build_bat() {
    build("bat");
}
