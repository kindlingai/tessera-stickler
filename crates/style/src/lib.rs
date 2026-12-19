//! Style rules for comments and prose, as part-of-speech patterns.

mod diff;
#[cfg(test)]
mod examples_test;
mod fetch;
mod pattern;
mod prose;
mod report;
mod rules;
mod tags;

use diff::Hunk;
use report::Found;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use tessera_tasks::Tagger;

const USAGE: &str = "usage: stickler style fetch <pipeline_dir>
       stickler style diff <pipeline_dir> <base> <head> [json_file]
       stickler style staged <pipeline_dir> [json_file]
       stickler style message <pipeline_dir> <commit_msg_file> [json_file]
       stickler style scan <pipeline_dir> <file>...

`diff` and `staged` check added lines. `message` checks a commit message.
Each command fails on any hit.";

/// lint.toml `style` keys: rule, tag and skipped files.
#[derive(Default, serde::Deserialize)]
struct Paths {
    rules: Option<String>,
    tags: Option<String>,
    /// Generated files, such as a release changelog.
    #[serde(default)]
    skip: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Config {
    #[serde(default)]
    style: Paths,
}

fn exe_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.canonicalize().unwrap_or(exe))
}

/// Shipped default beside the binary, or in source.
fn shipped(exe: Option<&Path>, name: &str) -> PathBuf {
    let beside = exe
        .and_then(Path::parent)
        .map(|d| d.join("style").join(name));
    if let Some(p) = beside.as_ref().filter(|p| p.exists()) {
        return p.clone();
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
    if source.exists() {
        return source;
    }
    beside.unwrap_or(source)
}

/// Configured path in `root`, or shipped default.
fn resolve(root: &Path, configured: Option<&str>, exe: Option<&Path>, name: &str) -> PathBuf {
    match configured.filter(|s| !s.is_empty()) {
        Some(rel) => root.join(rel),
        None => shipped(exe, name),
    }
}

/// The repository root, and its `style` keys.
fn paths() -> Result<(PathBuf, Paths), String> {
    let root = PathBuf::from(git(&["rev-parse", "--show-toplevel"])?.trim());
    let path = root.join("lint.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let config: Config = toml::from_str(&text).map_err(|e| format!("lint.toml: {e}"))?;
    Ok((root, config.style))
}

struct Checker {
    rules: Vec<rules::Rule>,
    tagger: Tagger,
    patterns: Vec<tags::Rule>,
    paths: Paths,
}

impl Checker {
    fn new(pipeline: &Path) -> Result<Self, String> {
        let (root, paths) = paths()?;
        let exe = exe_path();
        let rules_dir = resolve(&root, paths.rules.as_deref(), exe.as_deref(), "rules");
        let tags_file = resolve(&root, paths.tags.as_deref(), exe.as_deref(), "tags.txt");
        Ok(Self {
            rules: rules::load(&rules_dir)?,
            tagger: Tagger::open(pipeline, &tessera_frontend_settings::read())
                .map_err(|e| format!("{}: {e}", pipeline.display()))?,
            patterns: tags::load(&tags_file)?,
            paths,
        })
    }

    fn hunk(&mut self, mut h: Hunk) -> Result<Vec<Found>, String> {
        // The rules quote the defects they describe.
        let in_rules = self
            .paths
            .rules
            .as_deref()
            .is_some_and(|r| !r.is_empty() && h.path.starts_with(r));
        let is_tags = self.paths.tags.as_deref() == Some(h.path.as_str());
        if in_rules || is_tags || self.paths.skip.contains(&h.path) {
            return Ok(Vec::new());
        }
        prose::apply_ignore(&mut h.lines);
        if h.path.ends_with(".md") {
            prose::mask_markdown(&mut h.lines);
        }
        let hits = tags::check(&h, &mut self.tagger, &self.patterns).map_err(|e| e.to_string())?;
        let text_of = |n: usize| {
            h.numbered()
                .find(|(i, _)| *i == n)
                .map_or("", |(_, l)| &l[1..])
                .to_string()
        };
        let mut out: Vec<Found> = Vec::new();
        for hit in hits {
            if !out
                .iter()
                .any(|f| f.hit.line == hit.line && f.hit.rule == hit.rule)
            {
                out.push(Found {
                    path: h.path.clone(),
                    text: text_of(hit.line),
                    hit,
                });
            }
        }
        Ok(out)
    }
}

fn git(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {args:?} failed"));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

fn print(found: &[Found]) {
    for f in found {
        println!("{}:{}: {}: {}", f.path, f.hit.line, f.hit.rule, f.hit.found);
    }
}

/// Hits on the hunks' added lines, also written to `json`.
fn check(dir: &str, hunks: Vec<Hunk>, json: Option<&&str>) -> Result<bool, String> {
    let mut checker = Checker::new(Path::new(dir))?;
    let mut found = Vec::new();
    for h in hunks {
        found.extend(checker.hunk(h)?);
    }
    print(&found);
    if let Some(path) = json {
        report::report(&found, &checker.rules).write(Path::new(path))?;
    }
    Ok(found.is_empty())
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

/// A `Key: value` line, such as `Signed-off-by: A <a@b>`.
fn trailer(line: &str) -> bool {
    line.split_once(": ").is_some_and(|(key, _)| {
        !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// A commit message, minus `#` lines, diff and trailers.
fn message(path: &str) -> Result<Hunk, String> {
    let text = read(path)?;
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().take_while(|l| !l.contains(" >8 ")) {
        lines.push(if line.starts_with('#') { "" } else { line });
    }
    let end = lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .unwrap_or(0);
    let start = lines[..end].iter().rposition(|l| l.trim().is_empty());
    if let Some(start) = start
        && lines[start + 1..=end].iter().all(|l| trailer(l))
    {
        lines[start + 1..=end].fill("");
    }
    Ok(Hunk::file(path, &lines.join("\n")))
}

fn run(args: &[&str]) -> Result<bool, String> {
    match args {
        ["fetch", dir] => fetch::fetch(Path::new(dir)).map(|()| true),
        ["diff", dir, base, head, rest @ ..] if rest.len() <= 1 => {
            let diff = git(&["diff", "--no-color", &format!("{base}...{head}")])?;
            check(dir, diff::parse(&diff), rest.first())
        }
        ["staged", dir, rest @ ..] if rest.len() <= 1 => {
            let diff = git(&["diff", "--no-color", "--cached"])?;
            check(dir, diff::parse(&diff), rest.first())
        }
        ["message", dir, file, rest @ ..] if rest.len() <= 1 => {
            check(dir, vec![message(file)?], rest.first())
        }
        ["scan", dir, files @ ..] if !files.is_empty() => {
            let mut hunks = Vec::new();
            for path in files {
                hunks.push(Hunk::file(path, &read(path)?));
            }
            check(dir, hunks, None)
        }
        _ => Err(USAGE.into()),
    }
}

pub fn main(args: &[&str]) -> ExitCode {
    stickler_findings::main_of("stickler style", run, args)
}
