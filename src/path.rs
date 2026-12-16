use fs_err::canonicalize;
use serde::Deserialize;
use serde::Serialize;
use std::ffi::OsStr;
use std::fmt;
use std::fmt::Display;
use std::mem::transmute;
use std::ops::Deref;
use std::path::MAIN_SEPARATOR_STR;
use std::path::Path;

macro_rules! join_path {
    ($($segment:expr),* $(,)?) => {
        ::const_str::join!(
            &[$($segment),*],
            ::std::path::MAIN_SEPARATOR_STR
        )
    };
}

pub(crate) use join_path;

macro_rules! join_namespaced_path {
    ($($segment:expr),* $(,)?) => {
        $crate::path::join_path!(
            $crate::PACKAGE_NAME,
            $($segment),*
        )
    };
}

pub(crate) use join_namespaced_path;

#[derive(Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Serialize)]
#[repr(transparent)]
struct AbsolutePath(Path);

impl AbsolutePath {
    fn new_unchecked(path: &Path) -> &AbsolutePath {
        // SAFETY: `AbsolutePath` is `repr(transparent)` around `Path`.
        unsafe { &*(std::ptr::from_ref(path) as *const AbsolutePath) }
    }

    fn new_boxed_unchecked(path: Box<Path>) -> Box<AbsolutePath> {
        // SAFETY: `AbsolutePath` is `repr(transparent)` around `Path`.
        unsafe { transmute(path) }
    }

    fn new(path: &Path) -> Option<&AbsolutePath> {
        path.is_absolute().then(|| Self::new_unchecked(path))
    }

    fn new_boxed(path: Box<Path>) -> Result<Box<AbsolutePath>, Box<Path>> {
        if path.is_absolute() {
            Ok(Self::new_boxed_unchecked(path))
        } else {
            Err(path)
        }
    }

    // TODO: Add some, "with_suffixes" variant to add multiple suffixes at once.
    /// Joins a relative path onto the end of this path.
    /// The suffix is assumed to be relative.
    fn with_suffix(&self, suffix: &Path) -> Box<AbsolutePath> {
        let Self(prefix) = self;

        debug_assert!(suffix.is_relative());

        // The conversion to Box should be a no-op since the suffix is relative.
        Self::new_boxed_unchecked(prefix.join(suffix).into_boxed_path())
    }

    fn to_relative(&self) -> &Path {
        let Self(path) = self;
        // TODO: This may panic on some esoteric OSes.
        path.strip_prefix(MAIN_SEPARATOR_STR)
            .expect(const_str::format!(
                "an absolute path should start with `{MAIN_SEPARATOR_STR}`"
            ))
    }
}

impl Display for AbsolutePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let AbsolutePath(path) = self;
        write!(f, "{}", path.display())
    }
}

impl ToOwned for AbsolutePath {
    type Owned = Box<AbsolutePath>;

    fn to_owned(&self) -> Self::Owned {
        let AbsolutePath(path) = self;

        AbsolutePath::new_boxed_unchecked(Box::from(path))
    }
}

#[derive(Eq, PartialEq, Ord, PartialOrd, Debug, Serialize)]
#[repr(transparent)]
#[serde(transparent)]
pub(crate) struct HostPath(AbsolutePath);

impl HostPath {
    fn from_absolute(path: &AbsolutePath) -> &HostPath {
        // SAFETY: `HostPath` is `repr(transparent)` around `AbsolutePath`.
        unsafe { &*(std::ptr::from_ref(path) as *const HostPath) }
    }

    fn from_absolute_boxed(path: Box<AbsolutePath>) -> Box<HostPath> {
        // SAFETY: `HostPath` is `repr(transparent)` around `AbsolutePath`.
        unsafe { transmute(path) }
    }

    pub(crate) fn new(path: &Path) -> Option<&HostPath> {
        AbsolutePath::new(path).map(Self::from_absolute)
    }

    pub(crate) fn new_boxed(path: Box<Path>) -> Result<Box<HostPath>, Box<Path>> {
        AbsolutePath::new_boxed(path).map(Self::from_absolute_boxed)
    }

    pub(crate) fn from_cwd_relative(path: &Path) -> anyhow::Result<Box<HostPath>> {
        let canon = canonicalize(path)?;

        debug_assert!(canon.is_absolute());

        Ok(HostPath::from_absolute_boxed(
            AbsolutePath::new_boxed_unchecked(canon.into_boxed_path()),
        ))
    }

    pub(crate) fn parent(&self) -> Option<&HostPath> {
        // The parent of an absolute path should be absolute.
        (**self)
            .parent()
            .map(AbsolutePath::new_unchecked)
            .map(Self::from_absolute)
    }

    pub(crate) fn to_target_path(&self) -> &TargetPath {
        let HostPath(absolute) = self;
        TargetPath::from_absolute(absolute)
    }

    /// Joins a relative path onto the end of this path.
    /// The suffix is assumed to be relative.
    pub(crate) fn with_suffix<Suffix>(&self, suffix: Suffix) -> Box<HostPath>
    where
        Suffix: AsRef<Path>,
    {
        let HostPath(prefix) = self;
        HostPath::from_absolute_boxed(prefix.with_suffix(suffix.as_ref()))
    }
}

impl Clone for Box<HostPath> {
    fn clone(&self) -> Self {
        let HostPath(AbsolutePath(path)) = &**self;
        let path = Box::<Path>::from(path);
        HostPath::from_absolute_boxed(AbsolutePath::new_boxed_unchecked(path))
    }
}

impl Display for HostPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let HostPath(path) = self;
        write!(f, "{path}")
    }
}

impl ToOwned for HostPath {
    type Owned = Box<HostPath>;

    fn to_owned(&self) -> Self::Owned {
        let HostPath(path) = self;

        HostPath::from_absolute_boxed(path.to_owned())
    }
}

impl AsRef<OsStr> for HostPath {
    fn as_ref(&self) -> &OsStr {
        let HostPath(AbsolutePath(path)) = self;
        path.as_os_str()
    }
}

impl AsRef<Path> for HostPath {
    fn as_ref(&self) -> &Path {
        let HostPath(AbsolutePath(path)) = self;
        path
    }
}

impl AsRef<OsStr> for Box<HostPath> {
    fn as_ref(&self) -> &OsStr {
        let HostPath(AbsolutePath(path)) = self.as_ref();
        path.as_os_str()
    }
}

impl AsRef<Path> for Box<HostPath> {
    fn as_ref(&self) -> &Path {
        let HostPath(AbsolutePath(path)) = self.as_ref();
        path
    }
}

impl Deref for HostPath {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        let HostPath(AbsolutePath(path)) = self;
        path
    }
}

impl From<&HostPath> for Box<HostPath> {
    fn from(path: &HostPath) -> Self {
        HostPath::from_absolute_boxed(AbsolutePath::new_boxed_unchecked(Box::from(&**path)))
    }
}

impl<'de> Deserialize<'de> for Box<HostPath> {
    fn deserialize<D>(deserialiser: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Box::<Path>::deserialize(deserialiser).and_then(|path| {
            HostPath::new_boxed(path).map_err(|path| {
                serde::de::Error::custom(format!("the path `{}` is not absolute", path.display()))
            })
        })
    }
}

#[derive(Eq, PartialEq, Hash, Debug, Serialize)]
#[repr(transparent)]
#[serde(transparent)]
pub(crate) struct TargetPath(AbsolutePath);

impl TargetPath {
    fn from_absolute(path: &AbsolutePath) -> &TargetPath {
        // SAFETY: `TargetPath is `repr(transparent)` around `AbsolutePath`.
        unsafe { &*(std::ptr::from_ref(path) as *const TargetPath) }
    }

    fn from_absolute_boxed(path: Box<AbsolutePath>) -> Box<TargetPath> {
        // SAFETY: `TargetPath` is `repr(transparent)` around `AbsolutePath`.
        unsafe { transmute(path) }
    }

    pub(crate) fn new(path: &Path) -> Option<&TargetPath> {
        AbsolutePath::new(path).map(Self::from_absolute)
    }

    pub(crate) fn new_boxed(path: Box<Path>) -> Result<Box<TargetPath>, Box<Path>> {
        AbsolutePath::new_boxed(path).map(Self::from_absolute_boxed)
    }

    // TODO: Returning a `Box` here is a skill issue.
    pub(crate) fn from_path_and_root(path: &HostPath, root: &HostPath) -> Box<TargetPath> {
        let HostPath(AbsolutePath(path)) = path;
        let HostPath(AbsolutePath(root)) = root;

        // This takes into account `root` ending with `/`.
        let relative = path
            .strip_prefix(root)
            .expect("path should start with root");

        let root = TargetPath::from_absolute(AbsolutePath::new_unchecked(Path::new("/")));

        root.with_suffix(relative)
    }

    // This is deliberately not `AsRef` to avoid accidental misuse.
    fn to_path(&self) -> &Path {
        let TargetPath(AbsolutePath(path)) = self;
        path
    }

    // This is deliberately not `AsRef` to avoid accidental misuse.
    pub(crate) fn to_os_str(&self) -> &OsStr {
        self.to_path().as_os_str()
    }

    /// Joins a relative path onto the end of this path.
    /// The suffix is assumed to be relative.
    pub(crate) fn with_suffix<Suffix>(&self, suffix: Suffix) -> Box<TargetPath>
    where
        Suffix: AsRef<Path>,
    {
        let TargetPath(prefix) = self;
        TargetPath::from_absolute_boxed(prefix.with_suffix(suffix.as_ref()))
    }

    pub(crate) fn with_root(&self, root: &HostPath) -> Box<HostPath> {
        let TargetPath(path) = self;
        root.with_suffix(path.to_relative())
    }

    pub(crate) fn with_extension(&self, extension: &str) -> Box<TargetPath> {
        TargetPath::from_absolute_boxed(AbsolutePath::new_boxed_unchecked(
            self.to_path()
                .with_added_extension(extension)
                .into_boxed_path(),
        ))
    }
}

impl Clone for Box<TargetPath> {
    fn clone(&self) -> Self {
        let TargetPath(AbsolutePath(path)) = &**self;
        let path = Box::<Path>::from(path);
        TargetPath::from_absolute_boxed(AbsolutePath::new_boxed_unchecked(path))
    }
}

impl Display for TargetPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let TargetPath(path) = self;
        write!(f, "{path}")
    }
}

impl From<&TargetPath> for Box<TargetPath> {
    fn from(path: &TargetPath) -> Self {
        TargetPath::from_absolute_boxed(AbsolutePath::new_boxed_unchecked(Box::from(
            path.to_path(),
        )))
    }
}

impl<'de> Deserialize<'de> for Box<TargetPath> {
    fn deserialize<D>(deserialiser: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Box::<Path>::deserialize(deserialiser).and_then(|path| {
            TargetPath::new_boxed(path).map_err(|path| {
                serde::de::Error::custom(format!("the path `{}` is not absolute", path.display()))
            })
        })
    }
}

#[derive(Eq, PartialEq, Hash, Debug, Serialize)]
#[repr(transparent)]
pub struct RelativePath(Path);

impl RelativePath {
    pub(crate) fn new_unchecked(path: &Path) -> &RelativePath {
        // SAFETY: `RelativePath` is `repr(transparent)` around `Path`.
        unsafe { &*(std::ptr::from_ref(path) as *const RelativePath) }
    }

    pub(crate) fn new_boxed_unchecked(path: Box<Path>) -> Box<RelativePath> {
        // SAFETY: `RelativePath` is `repr(transparent)` around `Path`.
        unsafe { transmute(path) }
    }

    pub(crate) fn new<P>(path: &P) -> Option<&RelativePath>
    where
        P: AsRef<Path> + ?Sized,
    {
        let path = path.as_ref();
        path.is_relative().then(|| Self::new_unchecked(path))
    }

    pub(crate) fn new_boxed(path: Box<Path>) -> Result<Box<RelativePath>, Box<Path>> {
        if path.is_relative() {
            Ok(Self::new_boxed_unchecked(path))
        } else {
            Err(path)
        }
    }

    pub(crate) fn relative_to_host(&self, root: &HostPath) -> Box<HostPath> {
        let RelativePath(suffix) = self;
        root.with_suffix(suffix)
    }

    pub(crate) fn relative_to_target(&self, root: &TargetPath) -> Box<TargetPath> {
        let RelativePath(suffix) = self;
        root.with_suffix(suffix)
    }
}

impl Clone for Box<RelativePath> {
    fn clone(&self) -> Self {
        let RelativePath(path) = self.as_ref();
        let path = Box::<Path>::from(path);
        RelativePath::new_boxed_unchecked(path)
    }
}

impl Display for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let RelativePath(path) = self;
        write!(f, "{}", path.display())
    }
}

impl ToOwned for RelativePath {
    type Owned = Box<RelativePath>;

    fn to_owned(&self) -> Self::Owned {
        let RelativePath(path) = self;

        RelativePath::new_boxed_unchecked(Box::from(path))
    }
}

impl<'de> Deserialize<'de> for Box<RelativePath> {
    fn deserialize<D>(deserialiser: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Box::<Path>::deserialize(deserialiser).and_then(|path| {
            RelativePath::new_boxed(path).map_err(|path| {
                serde::de::Error::custom(format!("the path `{}` is not relative", path.display()))
            })
        })
    }
}
