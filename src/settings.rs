use crate::{Result, problem};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use rsgbfmt::Config;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use toml::Table;

#[derive(Deserialize)]
struct ProjectFile {
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default)]
    overrides: Vec<Override>,
    #[serde(flatten)]
    style: Table,
}

#[derive(Deserialize)]
struct Override {
    paths: Vec<String>,
    #[serde(flatten)]
    style: Table,
}

fn patterns(paths: &[String]) -> Result<GlobSet> {
    let mut set = GlobSetBuilder::new();
    for path in paths {
        if path.is_empty() || path.starts_with('/') || path.contains('\\') {
            return Err(format!(
                "expected a relative path pattern with / separators, got {path:?}"
            ));
        }
        let glob = GlobBuilder::new(path)
            .literal_separator(true)
            .build()
            .map_err(|e| e.to_string())?;
        set.add(glob);
    }
    set.build().map_err(|e| e.to_string())
}

fn style(table: Table) -> Result<Config> {
    let config: Config = table
        .try_into()
        .map_err(|e: toml::de::Error| e.to_string())?;
    if config.indent_width == 0 {
        return Err("indent_width must be greater than zero".into());
    }
    Ok(config)
}

#[derive(Default)]
struct Project {
    root: PathBuf,
    config: Config,
    base: Table,
    exclude: GlobSet,
    overrides: Vec<(GlobSet, Table)>,
}

impl Project {
    fn load(path: &Path) -> Result<Self> {
        let path = path.canonicalize().map_err(|e| problem(path, e))?;
        let source = fs::read_to_string(&path).map_err(|e| problem(&path, e))?;
        let file: ProjectFile = toml::from_str(&source).map_err(|e| problem(&path, e))?;
        let mut overrides = Vec::new();
        for (i, rule) in file.overrides.into_iter().enumerate() {
            let context = |e: String| problem(&path, format!("overrides[{}]: {e}", i));
            if rule.paths.is_empty() {
                return Err(context("paths must contain a pattern".into()));
            }
            // Validate even rules that happen to match no inputs in this run.
            style(rule.style.clone()).map_err(context)?;
            overrides.push((patterns(&rule.paths).map_err(context)?, rule.style));
        }
        Ok(Self {
            root: path.parent().expect("config file has a parent").to_owned(),
            config: style(file.style.clone()).map_err(|e| problem(&path, e))?,
            base: file.style,
            exclude: patterns(&file.exclude).map_err(|e| problem(&path, e))?,
            overrides,
        })
    }

    fn for_file(&self, path: &Path, force: bool) -> Result<Option<Config>> {
        let Ok(relative) = path.strip_prefix(&self.root) else {
            return Ok(Some(self.config.clone()));
        };
        if !force && self.exclude.is_match(relative) {
            return Ok(None);
        }
        let mut merged = None;
        for (paths, patch) in &self.overrides {
            if paths.is_match(relative) {
                merged
                    .get_or_insert_with(|| self.base.clone())
                    .extend(patch.clone());
            }
        }
        merged
            .map(style)
            .transpose()
            .map(|cfg| Some(cfg.unwrap_or_else(|| self.config.clone())))
    }
}

#[derive(Default)]
pub(crate) struct Settings {
    explicit: Option<Rc<Project>>,
    directories: HashMap<PathBuf, Rc<Project>>,
}

impl Settings {
    pub(crate) fn new(explicit: Option<&Path>) -> Result<Self> {
        Ok(Self {
            explicit: explicit.map(Project::load).transpose()?.map(Rc::new),
            ..Self::default()
        })
    }

    fn at(&mut self, dir: &Path) -> Result<Rc<Project>> {
        if let Some(project) = self.explicit.as_ref().or_else(|| self.directories.get(dir)) {
            return Ok(Rc::clone(project));
        }
        let path = dir.join("rsgbfmt.toml");
        let project = if path.try_exists().map_err(|e| problem(&path, e))? {
            Rc::new(Project::load(&path)?)
        } else if let Some(parent) = dir.parent()
            && !dir.join(".git").try_exists().map_err(|e| problem(dir, e))?
        {
            self.at(parent)?
        } else {
            Rc::default()
        };
        self.directories.insert(dir.to_owned(), Rc::clone(&project));
        Ok(project)
    }

    pub(crate) fn for_file(&mut self, path: &Path, force: bool) -> Result<Option<Config>> {
        self.at(path.parent().expect("canonical file has a parent"))?
            .for_file(path, force)
    }

    pub(crate) fn for_stdin(&mut self, cwd: &Path) -> Result<Config> {
        Ok(self.at(cwd)?.config.clone())
    }
}
