use std::env;
use std::fmt::{self, Display};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Eq, PartialEq)]
pub struct Roots {
    repository: PathBuf,
    deployment_repository: PathBuf,
    home: PathBuf,
}

impl Roots {
    pub fn new(repository: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        let repository = repository.into();
        Self {
            deployment_repository: repository.clone(),
            repository,
            home: home.into(),
        }
    }

    /// # Errors
    /// Rejects invalid HOME or explicit roots and returns manifest-checkout or current-directory resolution errors.
    pub fn from_environment() -> Result<Self, RootsError> {
        Self::environment(manifest_repository)
    }

    /// # Errors
    /// Rejects invalid HOME or explicit roots and returns current-directory resolution errors.
    pub fn from_environment_for_export() -> Result<Self, RootsError> {
        Self::environment(|_| current_directory())
    }

    fn environment(
        repository_default: impl FnOnce(&Path) -> Result<PathBuf, RootsError>,
    ) -> Result<Self, RootsError> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| RootsError::new("HOME: environment variable is required"))?;
        if home.as_os_str().is_empty() {
            return Err(RootsError::new(
                "HOME: environment variable cannot be empty",
            ));
        }
        if !home.is_absolute() {
            return Err(RootsError::new(
                "HOME: environment variable must be an absolute path",
            ));
        }
        let source_root = env::var_os("ARNES_SOURCE_ROOT")
            .map(|value| explicit_directory(value, "ARNES_SOURCE_ROOT"))
            .transpose()?;
        let repository = match env::var_os("ARNES_REPOSITORY_ROOT") {
            Some(value) => explicit_directory(value, "ARNES_REPOSITORY_ROOT")?,
            None if source_root.is_some() => current_directory()?,
            None => repository_default(&home)?,
        };
        let deployment_repository = source_root.unwrap_or_else(|| repository.clone());
        Ok(Self {
            repository,
            deployment_repository,
            home,
        })
    }

    #[must_use]
    pub fn repository(&self) -> &Path {
        &self.repository
    }

    #[must_use]
    pub fn deployment_repository(&self) -> &Path {
        &self.deployment_repository
    }

    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }
}

fn current_directory() -> Result<PathBuf, RootsError> {
    env::current_dir().map_err(|_| RootsError::new("repository: current directory is unavailable"))
}

fn manifest_repository(home: &Path) -> Result<PathBuf, RootsError> {
    let repository = current_directory()?;
    let path = crate::manifest::path(home).map_err(|error| RootsError::new(error.to_string()))?;
    let manifest = path
        .canonicalize()
        .map_err(|error| repository_not_found(&path, error))?;
    for directory in manifest.ancestors().skip(1) {
        let marker = directory.join(".git");
        match fs::symlink_metadata(&marker) {
            Ok(metadata) if metadata.is_dir() || metadata.is_file() => {
                if directory == repository {
                    return Ok(repository);
                }
                return Err(repository_not_found(
                    &path,
                    format!(
                        "found checkout {} from {}, but the current directory is {}",
                        directory.display(),
                        manifest.display(),
                        repository.display()
                    ),
                ));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Ok(_) => {
                return Err(repository_not_found(
                    &path,
                    format!("{} is not a Git directory or file", marker.display()),
                ));
            }
            Err(error) => {
                return Err(repository_not_found(
                    &path,
                    format!("could not inspect {}: {error}", marker.display()),
                ));
            }
        }
    }
    Err(repository_not_found(
        &path,
        format!(
            "no .git directory or file in ancestors of {}",
            manifest.display()
        ),
    ))
}

fn repository_not_found(manifest: &Path, reason: impl Display) -> RootsError {
    RootsError::new(format!(
        "repository: could not determine the source root from manifest {}: {reason}; set ARNES_REPOSITORY_ROOT to the existing absolute source directory, or ARNES_SOURCE_ROOT for user instruction/skill sources",
        manifest.display()
    ))
}

#[derive(Debug, Eq, PartialEq)]
pub struct RootsError(String);

impl RootsError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl Display for RootsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RootsError {}

fn explicit_directory(value: std::ffi::OsString, name: &str) -> Result<PathBuf, RootsError> {
    let path = PathBuf::from(value);
    if !path.is_absolute() || !path.is_dir() {
        return Err(RootsError::new(format!(
            "{name} must be an existing absolute directory"
        )));
    }
    path.canonicalize()
        .map_err(|error| RootsError::new(error.to_string()))
}
