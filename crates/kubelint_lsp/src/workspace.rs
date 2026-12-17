//! The settings of each workspace folder, loaded from its `kubelint.toml` like
//! `kubelint check` run in that folder.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kubelint_linter::Linter;
use kubelint_settings::{ConfigSource, Exclude, FILE_NAMES, Overrides, SettingsError};
use lsp_types::Uri;

pub(crate) struct Workspace {
    folders: Vec<PathBuf>,
    /// The settings of each directory a document was linted from, or the message of
    /// the error that stopped them from loading.
    loaded: HashMap<PathBuf, Result<Loaded, String>>,
    /// The configuration errors shown to the user since the last reload.
    reported: HashSet<String>,
}

struct Loaded {
    linter: Linter,
    exclude: Option<Exclude>,
}

pub(crate) enum Lookup<'a> {
    Lint(&'a Linter),
    /// The configuration's `[files] exclude` lists the document.
    Excluded,
    /// The configuration cannot be used. `new` is true the first time it is reported.
    Invalid {
        message: String,
        new: bool,
    },
}

impl Workspace {
    pub(crate) fn new(folders: Vec<PathBuf>) -> Self {
        Self {
            folders,
            loaded: HashMap::new(),
            reported: HashSet::new(),
        }
    }

    /// Forgets every loaded configuration, so the next lint reads them again.
    pub(crate) fn reload(&mut self) {
        self.loaded.clear();
        self.reported.clear();
    }

    /// The settings lookup for the document at `path` (`None` for a non-file URI).
    pub(crate) fn linter(&mut self, path: Option<&Path>) -> Lookup<'_> {
        let dir = match path {
            Some(path) => self
                .folders
                .iter()
                .filter(|folder| path.starts_with(folder))
                .max_by_key(|folder| folder.components().count())
                .cloned()
                .or_else(|| path.parent().map(Path::to_path_buf)),
            None => self.folders.first().cloned(),
        }
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
        let loaded = self.loaded.entry(dir).or_insert_with_key(|dir| load(dir));
        match loaded {
            Ok(loaded) => {
                let excluded = path.is_some_and(|path| {
                    (loaded.exclude.as_ref()).is_some_and(|exclude| exclude.matches(path))
                });
                if excluded {
                    Lookup::Excluded
                } else {
                    Lookup::Lint(&loaded.linter)
                }
            }
            Err(message) => Lookup::Invalid {
                new: self.reported.insert(message.clone()),
                message: message.clone(),
            },
        }
    }
}

/// Whether a file is a configuration file that `kubelint check` would read.
pub(crate) fn is_config(uri: &Uri) -> bool {
    uri.to_file_path().is_ok_and(|path| {
        path.file_name()
            .is_some_and(|name| FILE_NAMES.iter().any(|config| name == *config))
    })
}

fn load(dir: &Path) -> Result<Loaded, String> {
    match kubelint_settings::load(ConfigSource::Discover, &Overrides::default(), dir) {
        Ok(settings) => Ok(Loaded {
            linter: Linter::new(settings.rules)
                .with_kubernetes_version(settings.kubernetes_version),
            exclude: settings.exclude,
        }),
        Err(SettingsError::Invalid {
            message,
            file: Some(file),
            range: Some(range),
        }) => {
            let position = file.line_index().line_col(file.text(), range.start());
            Err(format!(
                "kubelint: {}:{}:{}: {message}",
                dir.join(file.path()).display(),
                position.line,
                position.utf8_col
            ))
        }
        Err(err) => Err(format!("kubelint: {err}")),
    }
}
