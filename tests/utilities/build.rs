use crate::utilities::PROJECT_DIRECTORY;
use crate::utilities::TEMPORARY_DIRECTORY;
use crate::utilities::assert::ResultExtension as _;
use crate::utilities::assert::assert_no_error_logs;
use crate::utilities::assert::assert_no_stdout;
use crate::utilities::assert::assert_success;
use crate::utilities::command::create_command;
use crate::utilities::command::run_command_in;
use crate::utilities::command::set_environment;
use crate::utilities::ls::DirectoryLayoutDump;
use crate::utilities::ls::dump_directory_layout;
use fs_err::create_dir_all;
use fs_err::os::unix;
use fs_err::read_dir;
use fs_err::remove_dir_all;
use fs_err::remove_file;
use std::fs;
use std::fs::remove_dir;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use walkdir::WalkDir;

fn make_directory_empty(directory: &Path) {
    fs::remove_dir_all(directory)
        .or_else(suppress_not_found)
        .assert_ok();
    fs::create_dir_all(directory).assert_ok();
}

struct BuildDirectories {
    test_root: PathBuf,
    system_image: PathBuf,
    home: PathBuf,
}

fn set_up_build_directories(manifest_basename: &str) -> BuildDirectories {
    let temporary_directory = Path::new(TEMPORARY_DIRECTORY);
    let project_directory = Path::new(PROJECT_DIRECTORY);

    let tests = project_directory.join("tests");
    let test_root = temporary_directory.join(format!("build_{manifest_basename}"));

    make_directory_empty(&test_root);

    let manifest_source = tests
        .join("manifests")
        .join(manifest_basename)
        .with_added_extension("toml");
    let recipes_source = tests.join("recipes");

    let system_image = test_root.join("system_image");
    let home = test_root.join("home");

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
        test_root,
        system_image,
        home,
    }
}

pub fn build(manifest_basename: &str) -> DirectoryLayoutDump {
    let directories = set_up_build_directories(manifest_basename);

    let mut command = create_command();

    command.arg("update");

    command.arg("--root").arg(&directories.system_image);

    // TODO: Don't force landlock here.
    command.args(["--sandbox", "landlock"]);

    set_environment(&mut command, &directories.home);

    let output = run_command_in(command, &directories.test_root);

    assert_success(&output);
    assert_no_error_logs(&output);
    assert_no_stdout(&output);

    // TODO: Allow specifying staging / ledger / &c. location.
    clean_up_system_image(&directories.system_image);

    dump_directory_layout(&directories.system_image)
}

fn clean_up_system_image(image: &Path) {
    // TODO: Support non `/usr` install locations
    let package_manager = image.join("usr/share/package-manager");

    remove_file(package_manager.join("ledger.toml"))
        .or_else(suppress_not_found)
        .assert_ok();
    remove_file(package_manager.join("install-lock.toml"))
        .or_else(suppress_not_found)
        .assert_ok();
    remove_dir_all(package_manager.join("staging"))
        .or_else(suppress_not_found)
        .assert_ok();

    // TODO: Figure out how to handle empty directories in the main binary.

    while let Some(directory) = find_empty_directory(image) {
        remove_dir(directory).assert_ok();
    }
}

fn suppress_not_found(error: io::Error) -> io::Result<()> {
    if error.kind() == io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(error)
    }
}

fn find_empty_directory(directory: &Path) -> Option<PathBuf> {
    for entry in WalkDir::new(directory) {
        let entry = entry.ok()?;

        if entry.relative_path().is_empty() {
            continue;
        }

        if !entry.file_type().is_dir() {
            continue;
        }

        if read_dir(entry.path()).assert_ok().next().is_some() {
            continue;
        }

        return Some(entry.path().to_owned());
    }

    None
}
