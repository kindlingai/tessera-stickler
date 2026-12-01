//! The report each check writes as JSON, and stickler reads.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

/// One tool's findings, or why it did not run.
#[derive(Serialize, Deserialize, Default)]
pub struct Report {
    /// The tool's short name, such as `lint`.
    pub tool: String,
    pub title: String,
    /// Each rule's name and fix, by rule id.
    #[serde(default)]
    pub rules: BTreeMap<String, Rule>,
    #[serde(default)]
    pub findings: Vec<Finding>,
    /// Sizes against their limits, over or not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<Measure>,
    /// Set when the tool did not run, with the reason.
    #[serde(default)]
    pub skipped: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub fix: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Fails the check.
    Fail,
    /// Advice. The check still passes.
    Note,
}

#[derive(Serialize, Deserialize)]
pub struct Finding {
    pub rule: String,
    pub level: Level,
    pub path: String,
    pub line: usize,
    pub message: String,
    /// Code to show beside the message.
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    /// A change that clears the finding, like a new line.
    #[serde(default)]
    pub fix: Option<String>,
}

/// A size and the limit its rule checks.
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Measure {
    pub rule: String,
    pub path: String,
    pub value: usize,
    pub max: usize,
}

#[derive(Serialize, Deserialize)]
pub struct Snippet {
    pub path: String,
    pub line: usize,
    pub text: String,
}

impl Report {
    pub fn new(tool: &str, title: &str) -> Self {
        Self {
            tool: tool.into(),
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn fails(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.level == Level::Fail)
            .count()
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The proxy URL for `host`, or `None` to connect directly.
#[allow(clippy::disallowed_methods, reason = "the one sanctioned reader")]
pub fn proxy(host: &str) -> Option<String> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let no = var("NO_PROXY")
        .or_else(|| var("no_proxy"))
        .unwrap_or_default();
    for name in no.split(',') {
        let name = name.trim().trim_start_matches('.');
        if name == "*" || host == name || host.ends_with(&format!(".{name}")) {
            return None;
        }
    }
    var("HTTPS_PROXY")
        .or_else(|| var("https_proxy"))
        .or_else(|| var("HTTP_PROXY"))
        .or_else(|| var("http_proxy"))
}

/// Runs `run` on the arguments. Code 2 means error.
pub fn main_of(tool: &str, run: fn(&[&str]) -> Result<bool, String>, args: &[&str]) -> ExitCode {
    match run(args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{tool}: {e}");
            ExitCode::from(2)
        }
    }
}
