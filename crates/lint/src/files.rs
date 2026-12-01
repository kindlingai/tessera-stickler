//! Allowed file types, files the rules read, and crate totals.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use stickler_maps::listed;

use stickler_findings::Measure;

use crate::{LIMITS, Violation, measure};

pub struct Source {
    pub path: String,
    pub text: String,
    pub lines: usize,
}

impl Source {
    pub fn violation(&self, line: usize, rule: &'static str, message: String) -> Violation {
        Violation {
            path: self.path.clone(),
            line,
            rule,
            message,
        }
    }
}

pub(crate) fn repo_root() -> PathBuf {
    let out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output();
    match out {
        Ok(o) if o.status.success() => PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()),
        _ => PathBuf::from("."),
    }
}

/// Whether `path` has an extension the rules read.
pub(crate) fn is_source(path: &str) -> bool {
    let ext = Path::new(path).extension().and_then(|e| e.to_str());
    ext.is_some_and(|e| LIMITS.extensions.iter().any(|x| x == e))
}

pub fn sources(root: &Path) -> Result<Vec<Source>, String> {
    read(root, is_source)
}

/// Runs `git` with `-z` and splits the NUL output.
fn git_paths(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {} failed", args.join(" ")));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect())
}

/// Merge base of `base` and `head`, or `base`.
fn diff_from(root: &Path, base: &str, head: &str) -> String {
    let out = Command::new("git")
        .args(["merge-base", base, head])
        .current_dir(root)
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => base.to_string(),
    }
}

/// Paths changed in the index.
pub(crate) fn staged_paths(root: &Path) -> Result<BTreeSet<String>, String> {
    let args = ["diff", "-z", "--name-only", "--no-renames", "--cached"];
    Ok(git_paths(root, &args)?.into_iter().collect())
}

/// Paths changed from `base` to `head` or the worktree.
pub(crate) fn changed_paths(
    root: &Path,
    base: &str,
    head: Option<&str>,
) -> Result<BTreeSet<String>, String> {
    let from = diff_from(root, base, head.unwrap_or("HEAD"));
    let mut args = vec!["diff", "-z", "--name-only", "--no-renames", &from];
    if let Some(h) = head {
        args.push(h);
    }
    let mut paths: BTreeSet<String> = git_paths(root, &args)?.into_iter().collect();
    if head.is_none() {
        let untracked = ["ls-files", "-z", "--others", "--exclude-standard"];
        paths.extend(git_paths(root, &untracked)?);
    }
    Ok(paths)
}

/// Crates holding a touched non-macro source file.
pub(crate) fn touched_crates<'a>(
    dirs: &'a [String],
    touched: &BTreeSet<String>,
) -> BTreeSet<&'a str> {
    let mut crates = BTreeSet::new();
    for path in touched {
        if !is_source(path) {
            continue;
        }
        if let Some(dir) = owner(dirs, path)
            && macro_dir(dir, path).is_none()
        {
            crates.insert(dir);
        }
    }
    crates
}

/// `*.ext` matches by extension, `dir/*` by directory.
fn matches(pattern: &str, path: &str) -> bool {
    match (pattern.strip_prefix('*'), pattern.strip_suffix('*')) {
        (Some(ext), _) => path.ends_with(ext),
        (_, Some(dir)) => path.starts_with(dir),
        _ => path == pattern,
    }
}

/// Files with `#` comments, per `hash_comment_files`.
pub(crate) fn hash_sources(root: &Path) -> Result<Vec<Source>, String> {
    read(root, |path| {
        LIMITS.hash_comment_files.iter().any(|p| matches(p, path))
    })
}

fn read(root: &Path, keep: impl Fn(&str) -> bool) -> Result<Vec<Source>, String> {
    let mut out = Vec::new();
    for path in listed(root)? {
        if !keep(&path) || stickler_shape::linked(root, &path) {
            continue;
        }
        // Deleted but still in the index.
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        let lines = text.lines().count();
        out.push(Source { path, text, lines });
    }
    Ok(out)
}

/// One file whose type is not on the allow list.
#[derive(serde::Deserialize)]
pub(crate) struct Exception {
    pub path: String,
    pub reason: String,
}

/// The `lint.toml` line that names `path`.
fn config_line(path: &str) -> usize {
    let quoted = format!("\"{path}\"");
    crate::CONFIG
        .lines()
        .position(|l| l.contains(&quoted))
        .map_or(1, |i| i + 1)
}

fn config_violation(rule: &'static str, path: &str, message: String) -> Violation {
    Violation {
        path: "lint.toml".into(),
        line: config_line(path),
        rule,
        message,
    }
}

/// A larger limit for one file or crate directory.
#[derive(serde::Deserialize)]
pub(crate) struct Limit {
    pub path: String,
    pub max: usize,
    pub reason: String,
}

/// One list of overrides in `lint.toml`.
#[derive(Clone, Copy)]
pub(crate) struct Raises {
    /// The rule that reports a bad entry.
    pub name: &'static str,
    /// The rule for a crate directory.
    pub krate: &'static str,
    /// The rule for a file, or none.
    pub file: &'static str,
}

pub(crate) const LINES: Raises = Raises {
    name: "line-limit",
    krate: "crate-lines",
    file: "file-lines",
};

pub(crate) const FILES: Raises = Raises {
    name: "file-limit",
    krate: "crate-files",
    file: "",
};

impl Limit {
    /// The rule and measure path this override applies to.
    fn target(&self, kind: Raises) -> (&'static str, String) {
        match self.path.ends_with('/') {
            true => (kind.krate, format!("{}Cargo.toml", self.path)),
            false => (kind.file, self.path.clone()),
        }
    }
}

/// The override for `rule` at `path`, or `base`.
pub(crate) fn raised(limits: &[Limit], kind: Raises, rule: &str, path: &str, base: usize) -> usize {
    let hit = |l: &&Limit| l.target(kind) == (rule, path.to_string());
    limits.iter().find(hit).map_or(base, |l| l.max)
}

/// Overrides need a reason and a path the rules read.
pub(crate) fn check_limits(
    limits: &[Limit],
    kind: Raises,
    measures: &[Measure],
    out: &mut Vec<Violation>,
) {
    for l in limits {
        let mut fail = |message| out.push(config_violation(kind.name, &l.path, message));
        if l.reason.trim().is_empty() {
            fail(format!("override for {} needs a reason", l.path));
        }
        let (rule, path) = l.target(kind);
        if !measures.iter().any(|m| m.rule == rule && m.path == path) {
            fail(format!(
                "override for {} names nothing the rules read",
                l.path
            ));
        }
    }
}

/// `exists` says if an excepted path is in the tree.
pub(crate) fn check_paths(
    paths: &[String],
    allowed: &[String],
    exceptions: &[Exception],
    exists: impl Fn(&str) -> bool,
    out: &mut Vec<Violation>,
) {
    for path in paths {
        if allowed.iter().any(|p| matches(p, path)) {
            continue;
        }
        if exceptions.iter().any(|e| &e.path == path) {
            continue;
        }
        out.push(Violation {
            path: path.clone(),
            line: 1,
            rule: "file-type",
            message: "this file type is not allowed. An exception needs \
                      a maintainer's approval in lint.toml `file_type_exceptions`."
                .into(),
        });
    }
    for e in exceptions {
        if e.reason.trim().is_empty() {
            let message = format!("exception for {} needs a reason", e.path);
            out.push(config_violation("file-type", &e.path, message));
        }
        if !exists(&e.path) {
            let message = format!("exception for {} names a file that is gone", e.path);
            out.push(config_violation("file-type", &e.path, message));
        }
    }
}

/// Files that may sit only under some directories.
#[derive(serde::Deserialize)]
pub(crate) struct Home {
    /// Patterns for the files, as `file_types` has.
    pub files: Vec<String>,
    /// Patterns for the paths that may hold them.
    pub dirs: Vec<String>,
}

pub(crate) fn check_homes(paths: &[String], homes: &[Home], out: &mut Vec<Violation>) {
    for path in paths {
        for home in homes {
            let held = home.files.iter().any(|p| matches(p, path));
            if !held || home.dirs.iter().any(|d| matches(d, path)) {
                continue;
            }
            let dirs = home.dirs.join(", ");
            out.push(Violation {
                path: path.clone(),
                line: 1,
                rule: "kernel-home",
                message: format!(
                    "this file may sit only under {dirs}. A new home needs \
                     a maintainer's approval in lint.toml `kernel_homes`."
                ),
            });
        }
    }
}

pub(crate) fn check_types(root: &Path, out: &mut Vec<Violation>) -> Result<(), String> {
    let exists = |p: &str| root.join(p).exists();
    let paths: Vec<String> = listed(root)?.into_iter().filter(|p| exists(p)).collect();
    let (allowed, exceptions) = (&LIMITS.file_types, &LIMITS.file_type_exceptions);
    check_paths(&paths, allowed, exceptions, exists, out);
    check_homes(&paths, &LIMITS.kernel_homes, out);
    Ok(())
}

/// Directories holding a package manifest.
pub(crate) fn crate_dirs(root: &Path) -> Result<Vec<String>, String> {
    let mut dirs = Vec::new();
    for path in listed(root)? {
        let Some(dir) = path.strip_suffix("Cargo.toml") else {
            continue;
        };
        let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
        if text.lines().any(|l| l.trim() == "[package]") {
            dirs.push(dir.to_string());
        }
    }
    Ok(dirs)
}

/// The deepest crate directory holding `path`.
pub(crate) fn owner<'a>(dirs: &'a [String], path: &str) -> Option<&'a str> {
    dirs.iter()
        .filter(|d| path.starts_with(d.as_str()))
        .max_by_key(|d| d.len())
        .map(String::as_str)
}

fn language(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()? {
        "rs" => Some("Rust"),
        "metal" => Some("Metal"),
        "cu" | "cuh" => Some("CUDA"),
        "h" | "hpp" | "c" | "cc" | "cpp" => Some("C"),
        "wgsl" => Some("WGSL"),
        "hip" => Some("HIP"),
        _ => None,
    }
}

/// A `macros/` file's language and its macros directory.
pub(crate) fn macro_dir(crate_dir: &str, path: &str) -> Option<(&'static str, String)> {
    let rel = Path::new(path.strip_prefix(crate_dir)?);
    let mut dir = PathBuf::from(crate_dir);
    for part in rel.parent()?.components() {
        dir.push(part);
        if part.as_os_str() == "macros" {
            return Some((language(rel)?, dir.to_string_lossy().into_owned()));
        }
    }
    None
}

/// Files, lines and source directories counted toward one crate.
#[derive(Default)]
struct Tally<'a> {
    files: usize,
    lines: usize,
    modules: BTreeSet<&'a str>,
}

/// A crate's file budget: base plus extra per directory.
fn max_files(modules: usize) -> usize {
    let extra = modules.saturating_sub(1);
    LIMITS.max_crate_files_base + extra * LIMITS.max_crate_files_addl_module
}

pub(crate) fn check_crates(
    dirs: &[String],
    sources: &[Source],
    touched: Option<&BTreeSet<String>>,
    out: &mut Vec<Violation>,
    measures: &mut Vec<Measure>,
) {
    let scope = touched.map(|t| touched_crates(dirs, t));
    let mut totals: BTreeMap<&str, Tally> = BTreeMap::new();
    let mut macros: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    for src in sources {
        let Some(dir) = owner(dirs, &src.path) else {
            continue;
        };
        if let Some((lang, mdir)) = macro_dir(dir, &src.path) {
            macros.entry((dir, lang)).or_default().push(mdir);
            continue;
        }
        let t = totals.entry(dir).or_default();
        t.files += 1;
        t.lines += src.lines;
        t.modules
            .insert(src.path.rsplit_once('/').map_or("", |(d, _)| d));
    }
    for ((dir, lang), mut mdirs) in macros {
        let path = format!("{dir}Cargo.toml");
        let max_macros = LIMITS.max_macro_files;
        if mdirs.len() > max_macros {
            out.push(Violation {
                path: path.clone(),
                line: 1,
                rule: "macro-files",
                message: format!("{} {lang} macro files (max {max_macros})", mdirs.len()),
            });
        }
        mdirs.sort();
        mdirs.dedup();
        if mdirs.len() > 1 {
            out.push(Violation {
                path,
                line: 1,
                rule: "macro-files",
                message: format!(
                    "{lang} macros in more than one directory: {}",
                    mdirs.join(", ")
                ),
            });
        }
    }
    for (dir, t) in totals {
        let path = format!("{dir}Cargo.toml");
        let (files, lines, modules) = (t.files, t.lines, t.modules.len());
        let base = LIMITS.max_crate_lines;
        let max_lines = raised(&LIMITS.line_limits, LINES, "crate-lines", &path, base);
        let budget = max_files(modules);
        let budget = raised(&LIMITS.file_limits, FILES, "crate-files", &path, budget);
        let check = scope.as_ref().is_none_or(|s| s.contains(dir));
        if measure(measures, "crate-files", &path, files, budget) && check {
            out.push(Violation {
                path: path.clone(),
                line: 1,
                rule: "crate-files",
                message: format!(
                    "{files} source files (max {budget} for {modules} source directories)"
                ),
            });
        }
        if measure(measures, "crate-lines", &path, lines, max_lines) && check {
            out.push(Violation {
                path,
                line: 1,
                rule: "crate-lines",
                message: format!("{lines} source lines (max {max_lines})"),
            });
        }
    }
}

/// Files `globs` match together count as their busiest one.
pub(crate) fn spec_places<'a>(globs: &[String], paths: impl IntoIterator<Item = &'a str>) -> usize {
    let (mut other, mut specs) = (0, BTreeMap::<&str, usize>::new());
    for p in paths {
        match stickler_shape::matches(globs, p) {
            true => *specs.entry(p).or_default() += 1,
            false => other += 1,
        }
    }
    other + specs.values().max().unwrap_or(&0)
}
