use crate::utilities::assert::ResultExtension;
use std::fmt::Display;
use std::fmt::Write as _;
use std::fs::read_link;
use std::path::Path;
use walkdir::WalkDir;
use walkdir::os::unix::PermissionsExt as _;

const PERMISSION_MASK: u32 = 0o777;

#[must_use]
pub struct DirectoryLayoutDump(String);

// TODO: Disallow std assert_eq in clippy.
/// Prints the internal dump directly; this allows nice diffing by [`pretty_assertions`].
impl Display for DirectoryLayoutDump {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl PartialEq<&str> for DirectoryLayoutDump {
    fn eq(&self, other: &&str) -> bool {
        &self.0 == other
    }
}

pub fn dump_directory_layout(directory: &Path) -> DirectoryLayoutDump {
    let walker = WalkDir::new(directory).sort_by_file_name();

    let mut dump = String::new();

    for entry in walker {
        let entry = entry.assert_ok();

        let metadata = entry.metadata().assert_ok();
        let permissions = metadata.permissions();
        let path = entry.relative_path();

        if path.is_empty() {
            continue;
        }

        write!(
            dump,
            "{:o} {}",
            permissions.mode() & PERMISSION_MASK,
            path.display()
        )
        .assert_ok();

        let file_type = entry.file_type();

        // TODO: Test symlink output.
        if file_type.is_file() {
            let size = metadata.len();

            writeln!(dump, " {size}").assert_ok();
        } else if file_type.is_symlink() {
            let target = read_link(path).assert_ok();

            writeln!(dump, " -> {}", target.display()).assert_ok();
        } else {
            writeln!(dump).assert_ok();
        }
    }

    DirectoryLayoutDump(dump)
}
