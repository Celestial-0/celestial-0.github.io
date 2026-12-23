//! Offline checks for the portfolio's authored content and deployable artifacts.

mod site;
mod source;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use walkdir::WalkDir;

const ZOLA_VERSION: &str = "0.22.0";
// Keep inputs rooted at the portfolio, not this tools/site-check package or the caller's cwd.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Validate an existing build, or just the content contracts. Never builds or serves.
fn verify(root: &Path, output: &Path, content_only: bool) -> Vec<String> {
    Snapshot::read(root, output, content_only).verify(content_only)
}

#[derive(Clone, Default)]
struct Files {
    paths: BTreeSet<String>,
    text: BTreeMap<String, Arc<str>>,
    errors: Vec<String>,
}

impl Files {
    fn read(root: &Path, extensions: &[&str]) -> Self {
        let mut files = Self::default();
        for entry in WalkDir::new(root).sort_by_file_name() {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    files.errors.push(format!("{}: {error}", root.display()));
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let key = entry
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            files.paths.insert(key.clone());
            if entry
                .path()
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| extensions.contains(&s))
            {
                match fs::read_to_string(entry.path()) {
                    Ok(text) => {
                        files
                            .text
                            .insert(key, Arc::from(text.replace("\r\n", "\n")));
                    }
                    Err(error) => files
                        .errors
                        .push(format!("{key}: cannot read UTF-8 input: {error}")),
                }
            }
        }
        files
    }

    fn get(&self, path: &str) -> Option<&str> {
        self.text.get(path).map(AsRef::as_ref)
    }
}

#[derive(Clone)]
struct Snapshot {
    content: Files,
    config: Result<String, String>,
    assets: Files,
    output: Files,
}

impl Snapshot {
    fn read(root: &Path, output: &Path, content_only: bool) -> Self {
        Self {
            content: Files::read(&root.join("content"), &["md"]),
            config: fs::read_to_string(root.join("Config.toml"))
                .map_err(|e| format!("Config.toml: {e}")),
            assets: Files::read(&root.join("static"), &[]),
            output: if content_only {
                Files::default()
            } else {
                Files::read(output, &["html", "xml", "svg", "txt"])
            },
        }
    }

    fn verify(&self, content_only: bool) -> Vec<String> {
        let mut errors = self.content.errors.clone();
        errors.extend(self.assets.errors.clone());
        let Some(portfolio) = source::Portfolio::load(self, &mut errors) else {
            return errors;
        };
        portfolio.check(&self.assets.paths, &mut errors);
        // Artifact expectations need valid source contracts. Report source errors
        // first rather than deriving URLs or metadata from malformed records.
        if !content_only && errors.is_empty() {
            errors.extend(self.output.errors.clone());
            site::check(&portfolio, &self.output, &mut errors);
        }
        errors.sort();
        errors.dedup();
        errors
    }
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unique<'a>(values: impl IntoIterator<Item = &'a str>, label: &str, errors: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    for value in values {
        if !value.is_empty() && !seen.insert(value) {
            errors.push(format!("{label}: duplicate {value}"));
        }
    }
}

/// URLs and asset keys must stay portable and inside the output tree, including on Windows.
fn safe_key(key: &str) -> bool {
    !key.is_empty()
        && !key.starts_with('/')
        && !key.contains(['\\', ':', '\0'])
        && key.split('/').all(|part| !matches!(part, "." | ".."))
}

struct Args {
    root: PathBuf,
    site: Option<PathBuf>,
    content_only: bool,
}

fn arguments(args: impl IntoIterator<Item = String>) -> Result<Option<Args>, String> {
    let mut options = Args {
        root: ROOT.into(),
        site: None,
        content_only: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" | "--site" => {
                let value = args
                    .next()
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| format!("{arg} requires a path"))?;
                if arg == "--root" {
                    options.root = value.into();
                } else {
                    options.site = Some(value.into());
                }
            }
            "--content-only" => options.content_only = true,
            "--help" | "-h" => return Ok(None),
            _ => return Err(format!("Unknown argument: {arg}")),
        }
    }
    Ok(Some(options))
}

fn main() -> ExitCode {
    let options = match arguments(std::env::args().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!(
                "site-check [--root PATH] [--site PATH] [--content-only]\nOffline portfolio validation; build with Zola {ZOLA_VERSION} first."
            );
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let site = options.site.unwrap_or_else(|| options.root.join("public"));
    let errors = verify(&options.root, &site, options.content_only);
    for error in &errors {
        eprintln!("FAIL: {error}");
    }
    if errors.is_empty() {
        println!(
            "PASS: {}",
            if options.content_only {
                "content authoring contracts"
            } else {
                "routes, metadata, links, assets, search, and agent Markdown"
            }
        );
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests;
