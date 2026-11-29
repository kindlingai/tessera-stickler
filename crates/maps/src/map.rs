//! The map format. Every string is a reference, never text.

use std::collections::BTreeMap;

use serde::de::Error;
use serde::{Deserialize, Deserializer};
use toml::Spanned;

use crate::{Fault, LIMITS};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sheet {
    task: BTreeMap<String, Task>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub steps: Vec<Spanned<Step>>,
    #[serde(default)]
    pub each: Vec<Spanned<Each>>,
}

/// The closed relation list. Tests live in `verbs.rs`.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    Mentions,
    Registers,
    Implements,
    Declares,
    Places,
    Tests,
    Runs,
}

/// A lint.toml `map_verbs` word and its relation.
pub struct Verb {
    pub word: String,
    pub relation: Relation,
}

impl<'de> Deserialize<'de> for Verb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Verb, D::Error> {
        let word = String::deserialize(d)?;
        let Some(&relation) = LIMITS.map_verbs.get(&word) else {
            let known: Vec<&String> = LIMITS.map_verbs.keys().collect();
            let why = format!("verb `{word}` is not one of {known:?}");
            return Err(D::Error::custom(why));
        };
        Ok(Verb { word, relation })
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Test,
    Build,
    Bin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    #[serde(rename = "do")]
    pub verb: Verb,
    pub with: Option<String>,
    pub like: Option<String>,
    pub at: Option<String>,
    pub via: Option<String>,
    pub pkg: Option<String>,
    pub mode: Option<Mode>,
    /// Words for a binary `run`, checked against its `cli.json`.
    pub args: Option<Vec<String>>,
    /// Environment variables for a binary `run`, checked against `cli.json`.
    pub env: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Each {
    pub of: String,
    pub has: String,
}

/// Field string kinds: symbol, file, glob or package.
#[derive(Clone, Copy, PartialEq)]
pub enum Class {
    Symbol,
    Path,
    Glob,
    Package,
}

impl Relation {
    /// Required fields, then optional ones.
    fn fields(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Relation::Mentions | Relation::Registers | Relation::Implements => {
                (&["with", "like"], &[])
            }
            Relation::Declares | Relation::Places => (&["at", "like"], &[]),
            Relation::Tests => (&["with", "like"], &["via"]),
            Relation::Runs => (&["pkg", "mode"], &["args", "env"]),
        }
    }
}

impl Verb {
    pub fn name(&self) -> &str {
        &self.word
    }
}

impl Step {
    /// The string fields that are set, with their classes.
    pub fn refs(&self) -> Vec<(&'static str, &str, Class)> {
        let like = |s: &str| match s.contains("::") {
            true => Class::Symbol,
            false => Class::Path,
        };
        let at = match self.verb.relation {
            Relation::Places => Class::Glob,
            _ => Class::Path,
        };
        let fields = [
            ("with", &self.with, Class::Symbol),
            ("at", &self.at, at),
            ("like", &self.like, Class::Path),
            ("via", &self.via, Class::Symbol),
            ("pkg", &self.pkg, Class::Package),
        ];
        let mut out = Vec::new();
        for (name, value, class) in fields {
            if let Some(v) = value {
                let class = if name == "like" { like(v) } else { class };
                out.push((name, v.as_str(), class));
            }
        }
        out
    }

    fn shape(&self) -> Result<(), String> {
        let (need, may) = self.verb.relation.fields();
        let mut set: Vec<&str> = self.refs().iter().map(|r| r.0).collect();
        if self.mode.is_some() {
            set.push("mode");
        }
        if self.args.is_some() {
            set.push("args");
        }
        if self.env.is_some() {
            set.push("env");
        }
        for f in need {
            if !set.contains(f) {
                return Err(format!("needs `{f}`"));
            }
        }
        match set.iter().find(|f| !need.contains(f) && !may.contains(f)) {
            Some(f) => Err(format!("does not take `{f}`")),
            None => Ok(()),
        }
    }
}

/// One task, from one map file.
pub struct Map {
    pub path: String,
    pub id: String,
    pub line: usize,
    /// The optional `#` line atop the file.
    pub about: Option<String>,
    pub task: Task,
}

pub fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count() + 1
}

fn segment_ok(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// Kebab-case, within the lint.toml limits.
fn id_fault(id: &str) -> Option<String> {
    let parts: Vec<&str> = id.split('-').collect();
    let (segments, chars) = (LIMITS.max_name_segments, LIMITS.max_map_id_chars);
    let word = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase());
    if !parts.iter().all(word) {
        return Some(format!("id `{id}` is not kebab-case words"));
    }
    let leads = &LIMITS.map_leads;
    if !leads.iter().any(|l| l == parts[0]) {
        return Some(format!("id `{id}` does not begin with one of {leads:?}"));
    }
    if parts.len() > segments || id.len() > chars {
        return Some(format!(
            "id `{id}` is over the limit ({segments} segments, {chars} characters)"
        ));
    }
    None
}

fn ident_ok(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether `value` has the form of `class`. Resolution comes later.
fn class_ok(value: &str, class: Class) -> bool {
    let file_part = |p: &str, glob: bool| {
        !p.is_empty()
            && p != ".."
            && p != "."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c) || (glob && c == '*'))
    };
    match class {
        Class::Symbol => {
            let body = value.strip_suffix('!').unwrap_or(value);
            let segs: Vec<&str> = body.split("::").collect();
            segs.len() > 1 && segs.iter().all(|s| ident_ok(s))
        }
        Class::Path | Class::Glob => value.split('/').all(|p| file_part(p, class == Class::Glob)),
        Class::Package => value.split('-').all(segment_ok),
    }
}

/// An environment variable name: uppercase letters, digits and underscores.
fn env_ok(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A command-line word: no spaces and no prose punctuation.
fn arg_ok(arg: &str) -> bool {
    !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:/@=<>,+-".contains(c))
}

fn fault(path: &str, line: usize, message: String) -> Fault {
    Fault {
        path: path.into(),
        line,
        message,
    }
}

/// One file's tasks. Format faults go to `out`.
pub fn read(path: &str, text: &str, out: &mut Vec<Fault>) -> Vec<Map> {
    let about = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix('#'))
        .map(|l| l.trim().to_string());
    let rest = match about {
        Some(_) => text.find('\n').map_or(text.len(), |at| at + 1),
        None => 0,
    };
    if about.as_deref() == Some("") {
        out.push(fault(path, 1, "an empty `#` comment".into()));
        return Vec::new();
    }
    if let Some(at) = text[rest..].find('#') {
        let why = "a `#` comment past the first line. Maps hold references, not text".into();
        out.push(fault(path, line_of(text, rest + at), why));
        return Vec::new();
    }
    let stem = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".toml");
    let sheet: Sheet = match toml::from_str(text) {
        Ok(s) => s,
        Err(e) => {
            let line = e.span().map_or(1, |s| line_of(text, s.start));
            out.push(fault(path, line, e.message().to_string()));
            return Vec::new();
        }
    };
    if sheet.task.len() != 1 || !sheet.task.contains_key(stem) {
        let why = format!("a map file holds one task, `[task.{stem}]`");
        out.push(fault(path, 1, why));
        return Vec::new();
    }
    let mut maps = Vec::new();
    for (id, task) in sheet.task {
        let line = text
            .find(&format!("[task.{id}]"))
            .map_or(1, |at| line_of(text, at));
        let map = Map {
            path: path.into(),
            id,
            line,
            about: about.clone(),
            task,
        };
        if map.form(text, out) {
            maps.push(map);
        }
    }
    maps
}

impl Map {
    pub fn fault(&self, line: usize, message: String) -> Fault {
        fault(&self.path, line, format!("task {}: {message}", self.id))
    }

    /// Checks the id, limits, field shapes and string classes.
    fn form(&self, text: &str, out: &mut Vec<Fault>) -> bool {
        let before = out.len();
        if let Some(why) = id_fault(&self.id) {
            out.push(self.fault(self.line, why));
        }
        let max = LIMITS.max_map_steps;
        let (steps, each) = (&self.task.steps, &self.task.each);
        if steps.is_empty() || steps.len() > max || each.len() > max {
            out.push(self.fault(
                self.line,
                format!("1 to {max} steps, at most {max} invariants"),
            ));
        }
        if steps
            .iter()
            .all(|s| s.get_ref().verb.relation == Relation::Runs)
        {
            out.push(self.fault(
                self.line,
                "needs a step with a relation other than `runs`".into(),
            ));
        }
        for (n, step) in steps.iter().enumerate() {
            let line = line_of(text, step.span().start);
            let s = step.get_ref();
            let head = format!("step {} ({})", n + 1, s.verb.name());
            if let Err(why) = s.shape() {
                out.push(self.fault(line, format!("{head} {why}")));
            }
            for (field, value, class) in s.refs() {
                if !class_ok(value, class) {
                    out.push(self.fault(line, format!("{head} `{field}` is not a reference")));
                }
            }
            for arg in s.args.iter().flatten().filter(|a| !arg_ok(a)) {
                out.push(self.fault(line, format!("{head} arg `{arg}` is not one word")));
            }
            if let Some(env) = &s.env {
                if env.is_empty() {
                    out.push(self.fault(line, format!("{head} `env` is empty")));
                }
                for (k, v) in env {
                    if !env_ok(k) {
                        out.push(self.fault(line, format!("{head} env `{k}` is not an env name")));
                    }
                    if !arg_ok(v) {
                        out.push(
                            self.fault(line, format!("{head} env `{k}` value is not one word")),
                        );
                    }
                }
            }
        }
        for e in each {
            let line = line_of(text, e.span().start);
            for value in [&e.get_ref().of, &e.get_ref().has] {
                if !class_ok(value, Class::Symbol) {
                    out.push(self.fault(line, format!("each `{value}` is not a symbol")));
                }
            }
        }
        out.len() == before
    }
}
