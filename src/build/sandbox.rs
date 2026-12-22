use crate::BuildRoot;
use crate::BuildWorkingDirectory;
use crate::HostPath;
use crate::Image;
use crate::PACKAGE_NAME;
use anyhow::bail;
use anyhow::ensure;
use derive_more::FromStr;
use fn_error_context::context;
use landlock::ABI;
use landlock::Access as _;
use landlock::AccessFs;
use landlock::AccessNet;
use landlock::BitFlags;
use landlock::CompatLevel;
use landlock::Compatible as _;
use landlock::LandlockStatus;
use landlock::PathBeneath;
use landlock::PathFd;
use landlock::Ruleset;
use landlock::RulesetAttr as _;
use landlock::RulesetCreated;
use landlock::RulesetCreatedAttr as _;
use landlock::RulesetStatus;
use serde::Deserialize;
use std::path::Path;
use tracing::info;
use tracing::warn;

#[derive(Copy, Clone, Debug, Deserialize, FromStr)]
#[serde(rename_all = "snake_case")]
#[from_str(rename_all = "snake_case")]
pub(crate) enum Sandbox {
    None,
    Landlock,
}

// TODO: We could parameterise this.
// This should be the latest landlock API.
const ABI: ABI = ABI::V10;

#[context("enabling landlock")]
pub(super) fn landlock_current_thread<'dependencies>(
    build_root: BuildRoot,
    working_directory: &BuildWorkingDirectory,
    dependencies: impl IntoIterator<Item = &'dependencies Image>,
    image: &HostPath,
) -> anyhow::Result<()> {
    // TODO: Take this a a parameter.
    let compatibility = CompatLevel::HardRequirement;

    let file_system_access = AccessFs::from_all(ABI);
    let network_access = AccessNet::from_all(ABI);

    let mut ruleset = Ruleset::default()
        .handle_access(file_system_access)?
        .handle_access(network_access)?
        .set_compatibility(compatibility)
        .create()?;

    let BuildRoot(build_root) = build_root;
    ruleset = allow_reading_directory(ruleset, &build_root)?;

    let BuildWorkingDirectory(working_directory) = working_directory;
    ruleset = allow_all_for_directory(ruleset, working_directory)?;

    for image in dependencies {
        let Image(path) = image;
        ruleset = allow_reading_directory(ruleset, path)?;
    }

    ruleset = allow_all_for_directory(ruleset, image)?;

    ruleset = allow_all_for_file(ruleset, "/dev/null")?;

    // TODO: Remove.
    ruleset = allow_reading_file(ruleset, "/lib64/ld-linux-x86-64.so.2")?;

    // TODO: Remove.
    ruleset = allow_reading_file(ruleset, "/lib/crti.o")?;
    ruleset = allow_reading_file(ruleset, "/lib/crtn.o")?;
    ruleset = allow_reading_file(ruleset, "/lib/libc.so")?;
    ruleset = allow_reading_file(ruleset, "/lib/libdl.a")?;
    ruleset = allow_reading_file(ruleset, "/lib/libgcc_s.so.1")?;
    ruleset = allow_reading_file(ruleset, "/lib/libm.so")?;
    ruleset = allow_reading_file(ruleset, "/lib/libpthread.a")?;
    ruleset = allow_reading_file(ruleset, "/lib/librt.a")?;
    ruleset = allow_reading_file(ruleset, "/lib/libutil.a")?;
    ruleset = allow_reading_file(ruleset, "/lib/Scrt1.o")?;
    ruleset = allow_reading_file(ruleset, "/usr/lib/libc.so.6")?;
    ruleset = allow_reading_file(ruleset, "/usr/lib/libm.so.6")?;
    ruleset = allow_reading_file(ruleset, "/usr/lib/libmvec.so.1")?;
    ruleset = allow_reading_file(ruleset, "/usr/lib/libc_nonshared.a")?;

    let status = ruleset.restrict_self()?;

    match status.landlock {
        LandlockStatus::NotEnabled => bail!("landlock is disabled in the kernel"),
        LandlockStatus::NotImplemented => bail!("landlock is not compiled into the kernel"),
        LandlockStatus::Available {
            effective_abi,
            kernel_abi: None,
        } => {
            debug_assert!(effective_abi <= ABI);

            ensure!(
                effective_abi < ABI,
                "the kernel doesn't support the latest landlock ABI (version {ABI}), \
                only version {effective_abi}"
            );
        }
        LandlockStatus::Available {
            effective_abi,
            kernel_abi: Some(kernel_abi),
        } => {
            debug_assert_eq!(effective_abi, ABI);
            warn!(
                "the kernel supports a newer landlock ABI (version {kernel_abi}) \
                than {PACKAGE_NAME} (which supports version {ABI}), \
                please file an issue to update {PACKAGE_NAME}"
            );
        }
    }

    match status.ruleset {
        RulesetStatus::FullyEnforced => info!("landlock fully enabled"),
        // TODO: Take a parameter to determine if this is an error or warning.
        RulesetStatus::PartiallyEnforced => bail!("not all rules could be enforced"),
        RulesetStatus::NotEnforced => bail!("no rules could be enforced"),
    }

    ensure!(
        status.no_new_privs,
        "unable to prevent privilege escalation"
    );

    debug_assert!(!status.all_threads, "only this thread should be landlocked");

    Ok(())
}

fn allow_all_for_file(
    ruleset: RulesetCreated,
    path: impl AsRef<Path>,
) -> anyhow::Result<RulesetCreated> {
    give_access(ruleset, path.as_ref(), AccessFs::from_file(ABI))
}

fn allow_reading_file(
    ruleset: RulesetCreated,
    path: impl AsRef<Path>,
) -> anyhow::Result<RulesetCreated> {
    give_access(
        ruleset,
        path.as_ref(),
        AccessFs::from_read(ABI) & AccessFs::from_file(ABI),
    )
}

fn allow_all_for_directory(
    ruleset: RulesetCreated,
    directory: &HostPath,
) -> anyhow::Result<RulesetCreated> {
    give_access(ruleset, directory, AccessFs::from_all(ABI))
}

fn allow_reading_directory(
    ruleset: RulesetCreated,
    directory: &HostPath,
) -> anyhow::Result<RulesetCreated> {
    give_access(ruleset, directory, AccessFs::from_read(ABI))
}

fn give_access(
    mut ruleset: RulesetCreated,
    path: &Path,
    access: BitFlags<AccessFs>,
) -> anyhow::Result<RulesetCreated> {
    if !path.exists() {
        return Ok(ruleset);
    }

    let descriptor = PathFd::new(path)?;

    let rule = PathBeneath::new(descriptor, access);

    ruleset = ruleset.add_rule(rule)?;

    Ok(ruleset)
}
