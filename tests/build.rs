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
use std::fs;
use std::os::unix;
use std::path::Path;
use std::path::PathBuf;
use std::thread;
use tiny_http::Method;
use tiny_http::Response;
use tiny_http::Server;

fn make_directory_empty(directory: &Path) {
    fs::remove_dir_all(directory).assert_ok();
    fs::create_dir_all(directory).assert_ok();
}

struct BuildDirectories {
    test: PathBuf,
    system_image: PathBuf,
    home: PathBuf,
}

const TEMPORARY_DIRECTORY: &str = env!("CARGO_TARGET_TMPDIR");
const PROJECT_DIRECTORY: &str = env!("CARGO_MANIFEST_DIR");

fn set_up_build_directories(manifest_basename: &str) -> BuildDirectories {
    let temporary_directory = Path::new(TEMPORARY_DIRECTORY);
    let project_directory = Path::new(PROJECT_DIRECTORY);

    make_directory_empty(temporary_directory);

    let tests = temporary_directory.join(format!("build_{manifest_basename}"));
    let assets = project_directory.join("tests/assets");

    let manifest_source = assets
        .join("manifests")
        .join(manifest_basename)
        .with_added_extension("toml");
    let recipes_source = assets.join("recipes");

    let system_image = tests.join("system_image");
    let home = tests.join("home");

    // TODO: Test that we don't hardcode the package name.
    let config = home.join(".config/package-manager");
    let manifest_target = config.join("manifest.toml");
    let recipes_target = config.join("recipes");

    create_dir_all(&system_image).assert_ok();
    create_dir_all(&home).assert_ok();
    create_dir_all(&config).assert_ok();

    // Symlinks are freaky on some weird OSes, so we need to use the unix module.
    unix::fs::symlink(manifest_source, manifest_target).assert_ok();
    unix::fs::symlink(recipes_source, recipes_target).assert_ok();

    BuildDirectories {
        test: tests,
        system_image,
        home,
    }
}

fn build(manifest_basename: &str) {
    let directories = set_up_build_directories(manifest_basename);

    let mut command = create_command();

    command.arg("update");

    command.arg("--root").arg(&directories.system_image);

    // TODO: Don't force landlock here.
    command.args(["--sandbox", "landlock"]);

    set_environment(&mut command, &directories.home);

    let output = run_command_in(command, &directories.test);

    assert_success(&output);
    assert_no_error_logs(&output);
    assert_no_stdout(&output);
}

fn tar_fixture(path: &Path) -> Vec<u8> {
    const ARCHIVE_ROOT: &str = "";

    let mut builder = tar::Builder::new(Vec::new());

    builder.append_dir_all(ARCHIVE_ROOT, path).assert_ok();

    builder.into_inner().assert_ok()
}

const TEST_SERVER_PORT: u16 = 1337;

fn serve_fixture(fixture: &str) {
    let project_directory = Path::new(PROJECT_DIRECTORY);

    let fixture = project_directory
        .join("tests/assets/fixtures")
        .join(fixture);

    let tarball = tar_fixture(&fixture);

    let server = Server::http(format!("0.0.0.0:{TEST_SERVER_PORT}"))
        .map_err(anyhow::Error::from_boxed)
        .assert_ok();

    thread::spawn(move || {
        loop {
            let request = server.recv().assert_ok();

            assert_eq!(*request.method(), Method::Get);

            assert_eq!(request.url(), "/");

            request
                .respond(Response::from_data(tarball.clone()))
                .assert_ok();
        }
    });
}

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
    serve_fixture("hello_text");

    build("hello_text");
}

#[ignore = "TODO"]
#[test]
fn build_bat() {
    build("bat");
}
