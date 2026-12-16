use crate::HostPath;
use crate::PACKAGE_NAME;
use crate::TargetDirectories;
use crate::directories::HOME_DETECTION_CONTEXT;
use crate::directories::XDG_CACHE_HOME;
use crate::directories::XDG_CONFIG_HOME;
use crate::path::join_namespaced_path;
use anyhow::Context;
use once_cell::sync::Lazy as LazyLock;

static USER_MANIFEST_PATH: LazyLock<Option<Box<HostPath>>> = LazyLock::new(|| {
    Some(
        XDG_CONFIG_HOME
            .as_ref()?
            .with_suffix(join_namespaced_path!("manifest.toml")),
    )
});

pub(crate) fn user_manifest_path() -> anyhow::Result<&'static HostPath> {
    USER_MANIFEST_PATH
        .as_deref()
        .context(HOME_DETECTION_CONTEXT)
}

// TODO: Maybe break out everything that isn't
// TODO: Rename this to *Paths.
// TODO: Make this opaque.
#[derive(Debug)]
pub(crate) struct HostDirectories {
    pub(crate) download_locks: Box<HostPath>,
    pub(crate) repositories: Box<HostPath>,
    pub(crate) sources: Box<HostPath>,
    pub(crate) working: Box<HostPath>,
    pub(crate) images: Box<HostPath>,

    // TODO: This should depend on the install location/installation root.
    // TODO: Use RAII for this.
    pub(crate) staging: Box<HostPath>,

    // TODO: We should have locks on other things such as downloading, building and staging.
    pub(crate) lock_file: Box<HostPath>,
    pub(crate) journal_file: Box<HostPath>,
    /// The directory containing the journal file.
    pub(crate) journal_directory: Box<HostPath>,

    pub(crate) installation_root: Box<HostPath>,
}

impl HostDirectories {
    pub(crate) fn new(
        target: &TargetDirectories,
        installation_root: Box<HostPath>,
    ) -> anyhow::Result<HostDirectories> {
        Self::new_inner(target, installation_root).context(HOME_DETECTION_CONTEXT)
    }

    fn new_inner(
        target: &TargetDirectories,
        installation_root: Box<HostPath>,
    ) -> Option<HostDirectories> {
        let cache_directory = XDG_CACHE_HOME.as_ref()?;

        // Data is relative to the install location.
        let data_directory = target.data().with_root(&installation_root);

        Some(HostDirectories {
            download_locks: cache_directory.with_suffix(join_namespaced_path!("download-locks")),
            repositories: cache_directory.with_suffix(join_namespaced_path!("repositories")),
            sources: cache_directory.with_suffix(join_namespaced_path!("sources")),
            working: cache_directory.with_suffix(join_namespaced_path!("build")),

            images: cache_directory.with_suffix(join_namespaced_path!("images")),

            staging: data_directory.with_suffix(join_namespaced_path!("staging")),
            lock_file: data_directory.with_suffix(join_namespaced_path!("install-lock.toml")),
            journal_file: data_directory.with_suffix(join_namespaced_path!("install-journal.toml")),
            journal_directory: data_directory.with_suffix(PACKAGE_NAME),

            installation_root,
        })
    }
}
