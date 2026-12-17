//! Runs each check as a program, and reads its JSON.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use stickler_findings::Report;

/// The text style reads: staged, a range, or a message.
pub enum Changes {
    Staged,
    Range(String, String),
    Message(String),
}

pub(crate) type Check = fn(&Dirs, &Changes) -> Result<Report, String>;

/// Shared models and embeddings, and this checkout's reports.
pub struct Dirs {
    pub root: PathBuf,
    pub spacy: PathBuf,
    pub eg2: PathBuf,
    pub cache: PathBuf,
    pub out: PathBuf,
    /// `--simcheck-seconds`, over lint.toml's `simcheck_seconds`.
    pub simcheck_seconds: Option<u64>,
}

impl Dirs {
    /// Models under `shared`, or this checkout's `target/check`.
    pub fn new(root: &Path, shared: Option<&Path>) -> Self {
        let own = root.join("target/check");
        let base = shared.map_or(own.clone(), Path::to_path_buf);
        Self {
            root: root.to_path_buf(),
            spacy: base.join("spacy"),
            eg2: base.join("eg2-k4"),
            cache: base.join("simcheck"),
            out: own.join("reports"),
            simcheck_seconds: None,
        }
    }

    /// `path` relative to the repository.
    fn short(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }
}

const FETCH: &str = "run `stickler fetch`";

/// This program, to run `tool` in the repository.
fn command(dirs: &Dirs, tool: &str) -> Result<Command, String> {
    let exe = std::env::current_exe().map_err(|e| format!("stickler: {e}"))?;
    let mut cmd = Command::new(exe);
    cmd.arg(tool).current_dir(&dirs.root);
    Ok(cmd)
}

/// Runs `stickler <tool>` to write `json`. Exit 1 means findings.
fn exec(dirs: &Dirs, name: &str, tool: &str, args: &[&str], json: &Path) -> Result<Report, String> {
    exec_within(dirs, name, tool, args, json, None)?.ok_or_else(|| format!("{name} stopped"))
}

/// Stops the tool at `limit`, and then gives `None`.
fn exec_within(
    dirs: &Dirs,
    name: &str,
    tool: &str,
    args: &[&str],
    json: &Path,
    limit: Option<Duration>,
) -> Result<Option<Report>, String> {
    eprintln!("stickler: running {name}");
    let fail = |e: std::io::Error| format!("{name}: {e}");
    let mut child = command(dirs, tool)?
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    let mut pipe = child
        .stderr
        .take()
        .ok_or_else(|| format!("{name}: no stderr"))?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = pipe.read_to_string(&mut text);
        text
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(fail)? {
            break status;
        }
        if limit.is_some_and(|l| start.elapsed() >= l) {
            child.kill().map_err(fail)?;
            child.wait().map_err(fail)?;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let err = reader.join().unwrap_or_default();
    if !matches!(status.code(), Some(0 | 1)) || !json.exists() {
        return Err(format!("{name} failed: {}", err.trim()));
    }
    Report::read(json).map(Some)
}

/// lint.toml's `simcheck_seconds`. 0 means no limit.
#[derive(serde::Deserialize)]
struct Seconds {
    staged: u64,
    range: u64,
}

#[derive(serde::Deserialize)]
struct Config {
    simcheck_seconds: Option<Seconds>,
}

fn simcheck_limit(dirs: &Dirs, staged: bool) -> Result<Option<Duration>, String> {
    let secs = match dirs.simcheck_seconds {
        Some(secs) => secs,
        None => {
            let path = dirs.root.join("lint.toml");
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let config: Config = toml::from_str(&text).map_err(|e| format!("lint.toml: {e}"))?;
            match (config.simcheck_seconds, staged) {
                (Some(s), true) => s.staged,
                (Some(s), false) => s.range,
                (None, _) => 0,
            }
        }
    };
    Ok((secs > 0).then(|| Duration::from_secs(secs)))
}

fn skipped(tool: &str, title: &str, why: String) -> Report {
    Report {
        skipped: Some(why),
        ..Report::new(tool, title)
    }
}

pub(crate) fn lint(dirs: &Dirs, changes: &Changes) -> Result<Report, String> {
    let json = dirs.out.join("lint.json");
    let path = json.to_string_lossy();
    let mut args = vec!["--json", &path];
    match changes {
        Changes::Staged => args.push("--staged"),
        Changes::Range(base, head) => args.extend(["--base", base, "--head", head]),
        Changes::Message(_) => {}
    }
    exec(dirs, "lint", "lint", &args, &json)
}

/// Paths the changes add or modify.
fn changed(dirs: &Dirs, changes: &Changes) -> Result<Vec<String>, String> {
    let mut args = vec!["diff", "--name-only", "--diff-filter=d"];
    let range;
    match changes {
        Changes::Staged => args.push("--cached"),
        Changes::Range(base, head) => {
            range = format!("{base}...{head}");
            args.push(&range);
        }
        Changes::Message(_) => return Ok(Vec::new()),
    }
    let out = Command::new("git")
        .args(&args)
        .current_dir(&dirs.root)
        .output();
    let out = out.map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {} failed", args.join(" ")));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().map(String::from).collect())
}

/// Lint's comment rules, on the changed files only.
pub fn comments(dirs: &Dirs, changes: &Changes) -> Result<Report, String> {
    let json = dirs.out.join("comments.json");
    let path = json.to_string_lossy();
    let files = changed(dirs, changes)?;
    let mut args = vec!["comments", "--json", &path];
    args.extend(files.iter().map(String::as_str));
    let mut report = exec(dirs, "comments", "lint", &args, &json)?;
    report.tool = "comments".into();
    report.title = "Comment rules on changed files".into();
    Ok(report)
}

pub fn style(dirs: &Dirs, changes: &Changes) -> Result<Report, String> {
    if !dirs.spacy.join("tokenizer").exists() {
        let why = format!("no spaCy pipeline in {}: {FETCH}", dirs.short(&dirs.spacy));
        return Ok(skipped("style", "Comment style", why));
    }
    let json = dirs.out.join("style.json");
    let (spacy, path) = (dirs.spacy.to_string_lossy(), json.to_string_lossy());
    let mut args = Vec::new();
    match changes {
        Changes::Staged => args.extend(["staged", &spacy]),
        Changes::Range(base, head) => args.extend(["diff", &spacy, base, head]),
        Changes::Message(file) => args.extend(["message", &spacy, file]),
    }
    args.push(&path);
    exec(dirs, "style", "style", &args, &json)
}

pub(crate) fn simcheck(dirs: &Dirs, changes: &Changes) -> Result<Report, String> {
    if !dirs.eg2.join("config.json").exists() || !dirs.eg2.join("exlr8-vocab.safetensors").exists()
    {
        let why = format!(
            "no EmbeddingGemma model in {}: {FETCH}",
            dirs.short(&dirs.eg2)
        );
        return Ok(skipped("simcheck", "Near-copies of code", why));
    }
    let json = dirs.out.join("simcheck.json");
    let (eg2, cache, path) = (
        dirs.eg2.to_string_lossy(),
        dirs.cache.to_string_lossy(),
        json.to_string_lossy(),
    );
    let mut args = vec!["check", &eg2, &cache, &path];
    // New files count from the range's base.
    match changes {
        Changes::Range(base, _) => args.push(base),
        Changes::Staged => args.push("--staged"),
        Changes::Message(_) => {}
    }
    let limit = simcheck_limit(dirs, matches!(changes, Changes::Staged))?;
    match exec_within(dirs, "simcheck", "simcheck", &args, &json, limit)? {
        Some(report) => Ok(report),
        None => {
            let secs = limit.map_or(0, |l| l.as_secs());
            let why = format!(
                "stopped after {secs} s. simcheck_seconds in lint.toml or \
                 --simcheck-seconds sets the limit, 0 for none"
            );
            Ok(skipped("simcheck", "Near-copies of code", why))
        }
    }
}

/// Downloads both models into the shared check folder.
pub fn fetch(dirs: &Dirs) -> Result<(), String> {
    for dir in [&dirs.spacy, &dirs.eg2] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let (spacy, eg2) = (dirs.spacy.to_string_lossy(), dirs.eg2.to_string_lossy());
    for (tool, dir) in [("style", &spacy), ("simcheck", &eg2)] {
        let status = command(dirs, tool)?.args(["fetch", dir]).status();
        if !status.map_err(|e| e.to_string())?.success() {
            return Err(format!("stickler {tool} fetch failed"));
        }
    }
    Ok(())
}
