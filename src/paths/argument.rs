use crate::HostPath;
use crate::paths::user_manifest_path;
use bon::Builder;
use std::borrow::Cow;
use std::path::Path;

fn resolve_manifest_path(manifest: Option<Box<Path>>) -> anyhow::Result<Cow<'static, HostPath>> {
    Ok(match manifest {
        Some(manifest) => Cow::Owned(HostPath::from_cwd_relative(&manifest)?),
        None => Cow::Borrowed(user_manifest_path()?),
    })
}

#[derive(Builder)]
pub(crate) struct ArgumentPaths {
    #[builder(with = |path: Option<Box<Path>>| -> anyhow::Result<_> { resolve_manifest_path(path) })]
    pub manifest: Cow<'static, HostPath>,
    #[builder(with = |path: &Path| -> anyhow::Result<_> { HostPath::from_cwd_relative(path) })]
    pub installation_root: Box<HostPath>,
}
