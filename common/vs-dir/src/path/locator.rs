use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};

use super::utils::{absolute_path, absolute_start};
use crate::config::DirConfig;

/// The rule that selected an application directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirSource {
    /// An explicit final path.
    ExactOverride,
    /// The configured environment variable provided the base directory.
    Environment,
    /// An app directory in the current directory.
    CurrentDir,
    /// An app directory at the Git root.
    GitRoot,
    /// An app directory at the nearest Cargo package root.
    CargoRoot,
    /// The user's home directory fallback.
    Home,
}

/// A resolved directory and the rule that selected it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDir {
    /// Selected application path.
    pub path: PathBuf,
    /// Rule that supplied the path.
    pub source: DirSource,
}

/// Owns directory resolution for one configured application and launch cwd.
#[derive(Clone, Debug)]
pub struct DirLocator<'a> {
    config: DirConfig<'a>,
    cwd: PathBuf,
    exact_path: Option<PathBuf>,
}

impl<'a> DirLocator<'a> {
    /// Create a locator rooted at `cwd`.
    pub fn new(config: DirConfig<'a>, cwd: &Path) -> Result<Self> {
        let launch_cwd = env::current_dir().context("resolving current directory")?;
        Ok(Self {
            config,
            cwd: absolute_path(cwd.to_path_buf(), &launch_cwd),
            exact_path: None,
        })
    }

    /// Override the final application path without appending the dot directory.
    /// Relative paths resolve against the locator's working directory.
    pub fn with_exact_path(mut self, path: &Path) -> Self {
        self.exact_path = Some(absolute_path(path.to_path_buf(), &self.cwd));
        self
    }

    /// Resolve the user home directory using HOME, then USERPROFILE.
    pub fn home_dir() -> Result<PathBuf> {
        ["HOME", "USERPROFILE"]
            .into_iter()
            .filter_map(env::var_os)
            .find(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| anyhow!("neither HOME nor USERPROFILE is set"))
    }

    /// Resolve the app directory and create it if needed.
    pub fn app_dir(&self) -> Result<PathBuf> {
        self.ensure_dir(&self.app_dir_path()?)
    }

    /// Resolve the app directory path without creating it.
    pub fn app_dir_path(&self) -> Result<PathBuf> {
        Ok(self.resolve()?.path)
    }

    /// Resolve the app directory and report the winning rule without creating it.
    pub fn resolve(&self) -> Result<ResolvedDir> {
        if let Some(path) = &self.exact_path {
            return Ok(ResolvedDir {
                path: path.clone(),
                source: DirSource::ExactOverride,
            });
        }

        let dot = self.config.dot_path()?;
        if let Some(base) = self.config.env_base(&self.cwd) {
            return Ok(ResolvedDir {
                path: base.join(&dot),
                source: DirSource::Environment,
            });
        }

        let cwd = absolute_start(&self.cwd, &self.cwd);
        let git = git_root_from(&cwd);
        let cargo = cargo_crate_root_from(&cwd);
        let candidates = [
            (Some(cwd), DirSource::CurrentDir),
            (git, DirSource::GitRoot),
            (cargo, DirSource::CargoRoot),
        ];
        for (base, source) in candidates {
            if let Some(path) = base
                .map(|base| base.join(&dot))
                .filter(|path| path.is_dir())
            {
                return Ok(ResolvedDir { path, source });
            }
        }

        Ok(ResolvedDir {
            path: Self::home_dir()?.join(dot),
            source: DirSource::Home,
        })
    }

    /// Resolve and create the app logs directory.
    pub fn logs_dir(&self) -> Result<PathBuf> {
        self.ensure_dir(&self.app_dir()?.join("logs"))
    }

    /// Resolve and create the app data directory.
    pub fn data_dir(&self) -> Result<PathBuf> {
        self.ensure_dir(&self.app_dir()?.join("data"))
    }

    /// Create one selected directory and return it.
    pub fn ensure_dir(&self, path: &Path) -> Result<PathBuf> {
        fs::create_dir_all(path)
            .with_context(|| format!("creating directory {}", path.display()))?;
        Ok(path.to_path_buf())
    }
}

fn git_root_from(start: &Path) -> Option<PathBuf> {
    nearest_ancestor(start, |path| {
        path.join(".git").is_dir() || path.join(".git").is_file()
    })
}

fn cargo_crate_root_from(start: &Path) -> Option<PathBuf> {
    nearest_ancestor(start, |path| {
        fs::read_to_string(path.join("Cargo.toml"))
            .map(|manifest| manifest.lines().any(|line| line.trim() == "[package]"))
            .unwrap_or(false)
    })
}

fn nearest_ancestor<F>(start: &Path, matches: F) -> Option<PathBuf>
where
    F: Fn(&Path) -> bool,
{
    let mut current = Some(start);
    while let Some(path) = current {
        if matches(path) {
            return Some(path.to_path_buf());
        }
        current = path.parent();
    }
    None
}
