//! Loading the configuration file and turning it, with the command-line flags, into the
//! rules and fail threshold of a run (`docs/user/configuration.md`).

mod exclude;

use std::fmt;
use std::path::{Path, PathBuf};

use kubelint_config::{Config, Level, Spanned};
use kubelint_diagnostics::Severity;
use kubelint_linter::{EnabledRule, RuleSelection, SelectionError, SelectorList};
use kubelint_schema::{KubernetesVersion, VERSIONS};
use kubelint_source::{SourceFile, TextRange};

pub use exclude::Exclude;
pub use kubelint_config::FILE_NAMES;

#[derive(Debug, Clone)]
pub enum ConfigSource {
    /// Look for `kubelint.toml` or `.kubelint.toml` from the working directory upwards.
    Discover,
    /// This file, which must exist (`--config`).
    File(PathBuf),
    /// No configuration file (`--isolated`).
    None,
}

/// Rule selection flags from the command line. Each one that is set replaces the
/// configuration file's value.
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub select: Option<Vec<String>>,
    pub ignore: Option<Vec<String>>,
    pub fail_on: Option<Severity>,
    pub kubernetes_version: Option<String>,
}

#[derive(Debug)]
pub struct Settings {
    pub rules: Vec<EnabledRule>,
    pub fail_on: Severity,
    pub exclude: Option<Exclude>,
    pub kubernetes_version: KubernetesVersion,
}

#[derive(Debug)]
pub enum SettingsError {
    /// The configuration file cannot be read.
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    /// The configuration or a selector is invalid. `file` is the configuration file
    /// when the problem is in it, with the problem's `range` when it is known, and
    /// `None` when the value came from a flag.
    Invalid {
        message: String,
        file: Option<Box<SourceFile>>,
        range: Option<TextRange>,
    },
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::Io { path, error } => {
                write!(
                    f,
                    "cannot read the configuration {}: {error}",
                    path.display()
                )
            }
            SettingsError::Invalid { message, .. } => f.write_str(message),
        }
    }
}

impl std::error::Error for SettingsError {}

/// Loads the configuration and resolves the rules to run. The configuration file's path
/// is relative to `cwd` when it is below it.
pub fn load(
    source: ConfigSource,
    overrides: &Overrides,
    cwd: &Path,
) -> Result<Settings, SettingsError> {
    let path = match source {
        ConfigSource::Discover => kubelint_config::find(cwd),
        ConfigSource::File(path) => Some(path),
        ConfigSource::None => None,
    };
    let (file, config, dir) = match path {
        None => (None, Config::default(), None),
        Some(path) => {
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) => return Err(SettingsError::Io { path, error }),
            };
            let file = SourceFile::new(path.strip_prefix(cwd).unwrap_or(&path), text);
            let config = match kubelint_config::parse(file.text()) {
                Ok(config) => config,
                Err(err) => {
                    return Err(SettingsError::Invalid {
                        message: err.message,
                        file: Some(Box::new(file)),
                        range: err.range,
                    });
                }
            };
            let dir = path.parent().map(Path::to_path_buf);
            (Some(file), config, dir)
        }
    };
    settings(&config, overrides, dir.as_deref(), cwd).map_err(|(message, range)| {
        SettingsError::Invalid {
            message,
            file: range.and(file).map(Box::new),
            range,
        }
    })
}

/// The settings of a parsed configuration and the flags. An error's range is in the
/// configuration file, `None` when the value came from a flag.
fn settings(
    config: &Config,
    overrides: &Overrides,
    dir: Option<&Path>,
    cwd: &Path,
) -> Result<Settings, (String, Option<TextRange>)> {
    let version = kubernetes_version(config, overrides)?;
    let mut settings =
        resolve(config, overrides, version).map_err(|(err, range)| (err.to_string(), range))?;
    let patterns = &config.files.exclude;
    if let (Some(dir), false) = (dir, patterns.is_empty()) {
        let exclude = Exclude::new(dir, cwd, patterns)
            .map_err(|err| (err.message, patterns.get(err.index).map(|p| p.range)))?;
        settings.exclude = Some(exclude);
    }
    Ok(settings)
}

/// Combines the configuration and the flags. On error, also returns where the bad
/// selector is in the configuration file, or `None` when it came from a flag.
fn resolve(
    config: &Config,
    overrides: &Overrides,
    kubernetes_version: KubernetesVersion,
) -> Result<Settings, (SelectionError, Option<TextRange>)> {
    let lint = &config.lint;
    let file_select = lint.select.as_deref();
    let selection = RuleSelection {
        select: overrides.select.clone().or_else(|| file_select.map(values)),
        ignore: overrides
            .ignore
            .clone()
            .unwrap_or_else(|| values(&lint.ignore)),
        severity: lint
            .severity
            .iter()
            .map(|(key, level)| (key.value.clone(), severity(*level)))
            .collect(),
    };
    let rules = selection.resolve().map_err(|err| {
        let range = match err.list {
            SelectorList::Select if overrides.select.is_none() => {
                file_select.and_then(|s| s.get(err.index)).map(|s| s.range)
            }
            SelectorList::Ignore if overrides.ignore.is_none() => {
                lint.ignore.get(err.index).map(|s| s.range)
            }
            SelectorList::Severity => lint.severity.get(err.index).map(|(key, _)| key.range),
            SelectorList::Select | SelectorList::Ignore => None,
        };
        (err, range)
    })?;
    let fail_on = overrides
        .fail_on
        .or_else(|| lint.fail_on.as_ref().map(|level| severity(level.value)))
        .unwrap_or(Severity::Warning);
    Ok(Settings {
        rules,
        fail_on,
        exclude: None,
        kubernetes_version,
    })
}

/// The flag's version, else the file's, else the latest; an error's range is in the file.
fn kubernetes_version(
    config: &Config,
    overrides: &Overrides,
) -> Result<KubernetesVersion, (String, Option<TextRange>)> {
    let (text, range) = match (
        &overrides.kubernetes_version,
        &config.lint.kubernetes_version,
    ) {
        (Some(flag), _) => (flag.as_str(), None),
        (None, Some(key)) => (key.value.as_str(), Some(key.range)),
        (None, None) => return Ok(KubernetesVersion::LATEST),
    };
    KubernetesVersion::parse(text).ok_or_else(|| {
        let (latest, older) = VERSIONS
            .split_last()
            .expect("at least one version is embedded");
        let supported = format!("kubelint supports {} and {latest}", older.join(", "));
        let message = if text.is_empty() {
            format!("the Kubernetes version is empty: {supported}")
        } else {
            format!(
                "unsupported Kubernetes version `{}`: {supported}",
                text.escape_debug()
            )
        };
        (message, range)
    })
}

fn values(list: &[Spanned<String>]) -> Vec<String> {
    list.iter().map(|s| s.value.clone()).collect()
}

fn severity(level: Level) -> Severity {
    match level {
        Level::Error => Severity::Error,
        Level::Warning => Severity::Warning,
        Level::Info => Severity::Info,
    }
}

#[cfg(test)]
mod tests;
