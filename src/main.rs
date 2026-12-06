use clap::Parser;
use ignore::WalkBuilder;
use rsgbfmt::{Config, format_source};
use similar::TextDiff;
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use tempfile::NamedTempFile;

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Report differences as a unified diff and exit 1 if formatting is needed.
    #[arg(long)]
    check: bool,
    /// Use this TOML configuration for every input.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Files or directories (default: current directory). Use - for stdin.
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
}

type Result<T> = std::result::Result<T, String>;

fn problem(path: &Path, err: impl std::fmt::Display) -> String {
    format!("{}: {err}", path.display())
}

fn parse_config(path: &Path) -> Result<Config> {
    let source = fs::read_to_string(path).map_err(|e| problem(path, e))?;
    let config: Config = toml::from_str(&source).map_err(|e| problem(path, e))?;
    if config.indent_width == 0 {
        return Err(problem(path, "indent_width must be greater than zero"));
    }
    Ok(config)
}

#[derive(Default)]
struct Settings {
    explicit: Option<Config>,
    directories: HashMap<PathBuf, Config>,
}

impl Settings {
    fn at(&mut self, dir: &Path) -> Result<Config> {
        if let Some(config) = self.explicit.as_ref().or_else(|| self.directories.get(dir)) {
            return Ok(config.clone());
        }
        let path = dir.join("rsgbfmt.toml");
        let config = if path.try_exists().map_err(|e| problem(&path, e))? {
            parse_config(&path)?
        } else if let Some(parent) = dir.parent()
            && !dir.join(".git").try_exists().map_err(|e| problem(dir, e))?
        {
            self.at(parent)?
        } else {
            Config::default()
        };
        self.directories.insert(dir.to_owned(), config.clone());
        Ok(config)
    }
}

fn assembly_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("asm") || ext.eq_ignore_ascii_case("inc"))
}

fn discover(paths: &[PathBuf]) -> Result<BTreeSet<PathBuf>> {
    let mut files = BTreeSet::new();
    for path in paths {
        let meta = fs::symlink_metadata(path).map_err(|e| problem(path, e))?;
        if meta.is_file() {
            files.insert(path.canonicalize().map_err(|e| problem(path, e))?);
        } else if meta.is_dir() {
            let walker = WalkBuilder::new(path)
                .require_git(false)
                .git_global(false)
                .filter_entry(|e| {
                    !(e.file_type().is_some_and(|t| t.is_dir())
                        && (e.file_name() == "target" || e.file_name() == ".git"))
                })
                .build();
            for entry in walker {
                let entry = entry.map_err(|e| problem(path, e))?;
                if let Some(error) = entry.error() {
                    return Err(problem(entry.path(), error));
                }
                if entry.file_type().is_some_and(|t| t.is_file()) && assembly_file(entry.path()) {
                    files.insert(
                        entry
                            .path()
                            .canonicalize()
                            .map_err(|e| problem(entry.path(), e))?,
                    );
                }
            }
        } else {
            return Err(problem(path, "expected a regular file or directory"));
        }
    }
    Ok(files)
}

fn check_diff(path: &Path, before: &str, after: &str) -> Result<()> {
    let name = path.display().to_string();
    TextDiff::from_lines(before, after)
        .unified_diff()
        .header(&name, &format!("{name} (formatted)"))
        .to_writer(io::stdout().lock())
        .map_err(|e| e.to_string())
}

struct Change {
    path: PathBuf,
    before: String,
    after: String,
}

impl Change {
    fn write(&self) -> io::Result<()> {
        let path = &self.path;
        let permissions = fs::metadata(path)?.permissions();
        if permissions.readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "read-only file",
            ));
        }
        let mut temp = NamedTempFile::new_in(path.parent().expect("canonical file has a parent"))?;
        temp.write_all(self.after.as_bytes())?;
        temp.as_file().set_permissions(permissions)?;
        temp.as_file().sync_all()?;
        if fs::read(path)? != self.before.as_bytes() {
            return Err(io::Error::other("source changed during formatting"));
        }
        temp.persist(path)?;
        Ok(())
    }
}

fn run(args: Args) -> Result<bool> {
    let cwd = std::env::current_dir()
        .and_then(|p| p.canonicalize())
        .map_err(|e| e.to_string())?;
    let mut settings = Settings {
        explicit: args.config.as_deref().map(parse_config).transpose()?,
        ..Settings::default()
    };
    let mut paths = args.paths;
    if paths.iter().any(|p| p == OsStr::new("-")) {
        if paths.len() != 1 {
            return Err("stdin (-) must be the only input".into());
        }
        let mut before = String::new();
        io::stdin()
            .read_to_string(&mut before)
            .map_err(|e| format!("stdin: {e}"))?;
        let after = format_source(&before, &settings.at(&cwd)?);
        if args.check {
            if before != after {
                check_diff(Path::new("stdin"), &before, &after)?;
                return Ok(true);
            }
        } else {
            io::stdout()
                .lock()
                .write_all(after.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        return Ok(false);
    }
    if paths.is_empty() {
        paths.push(cwd.clone());
    }
    let mut changes = Vec::new();
    for path in discover(&paths)? {
        let before = fs::read_to_string(&path).map_err(|e| problem(&path, e))?;
        let config = settings.at(path.parent().expect("canonical file has a parent"))?;
        let after = format_source(&before, &config);
        if before != after {
            changes.push(Change {
                path,
                before,
                after,
            });
        }
    }
    for change in &changes {
        if args.check {
            check_diff(
                change.path.strip_prefix(&cwd).unwrap_or(&change.path),
                &change.before,
                &change.after,
            )?;
        } else {
            change.write().map_err(|e| problem(&change.path, e))?;
        }
    }
    Ok(args.check && !changes.is_empty())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(dirty) => ExitCode::from(u8::from(dirty)),
        Err(error) => {
            eprintln!("rsgbfmt: {error}");
            ExitCode::from(2)
        }
    }
}
