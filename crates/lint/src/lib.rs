//! The repository's code-shape rules, listed in AGENTS.md.

mod audit;
mod comments;
mod files;
mod kernel;
mod macros;
mod names;
mod readme;
mod repo;
mod runs;
mod rust;
mod share;
mod text;

#[cfg(test)]
mod comments_test;
#[cfg(test)]
mod files_test;
#[cfg(test)]
mod names_test;
#[cfg(test)]
mod readme_test;
#[cfg(test)]
mod runs_test;
#[cfg(test)]
mod rust_test;
#[cfg(test)]
mod share_test;
#[cfg(test)]
mod text_test;

use std::collections::BTreeSet;
use std::process::ExitCode;

use stickler_findings::Measure;

/// The limits in lint.toml at the repository root.
#[derive(serde::Deserialize)]
pub(crate) struct Limits {
    pub max_comment_words: usize,
    pub max_description_words: usize,
    pub max_name_segments: usize,
    pub max_family_segments: usize,
    pub max_file_lines: usize,
    pub max_crate_files_base: usize,
    pub max_crate_files_addl_module: usize,
    pub max_crate_lines: usize,
    pub max_macro_files: usize,
    pub min_macro_calls: usize,
    pub max_test_percent: usize,
    pub max_module_test_percent: usize,
    pub shape_steps: Vec<(usize, usize)>,
    pub extensions: Vec<String>,
    pub hash_comment_files: Vec<String>,
    pub file_types: Vec<String>,
    #[serde(default)]
    pub file_type_exceptions: Vec<files::Exception>,
    #[serde(default)]
    pub kernel_homes: Vec<files::Home>,
    #[serde(default)]
    pub line_limits: Vec<files::Limit>,
    #[serde(default)]
    pub file_limits: Vec<files::Limit>,
    pub layers: Vec<Vec<String>>,
    #[serde(default)]
    pub layer_allow: Vec<audit::Allow>,
    pub facade: audit::Facade,
    pub placement_gap: usize,
    pub thin_edge: audit::Thin,
    pub warn_rules: Vec<String>,
    pub min_repeat_statements: usize,
    pub repeat_exprs: audit::Exprs,
    pub timing_exempt: Vec<String>,
    #[serde(default)]
    pub allowed_type_copies: Vec<Vec<String>>,
    pub kernel_text: text::Config,
    #[serde(default)]
    pub spec_paths: Vec<String>,
    pub publish_groups: bool,
}

pub(crate) static CONFIG: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let path = files::repo_root().join("lint.toml");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
});

pub(crate) static LIMITS: std::sync::LazyLock<Limits> = std::sync::LazyLock::new(|| {
    toml::from_str(&CONFIG).unwrap_or_else(|e| panic!("lint.toml: {e}"))
});

pub struct Violation {
    pub path: String,
    pub line: usize,
    pub rule: &'static str,
    pub message: String,
}

/// Records `value` against `max`, and says if it is over.
pub(crate) fn measure(
    out: &mut Vec<Measure>,
    rule: &str,
    path: &str,
    value: usize,
    max: usize,
) -> bool {
    out.push(Measure {
        rule: rule.into(),
        path: path.into(),
        value,
        max,
    });
    value > max
}

/// A conflicted file skips the per-file rules and shape runs.
const CONFLICT: &str = "unresolved merge conflict. Resolve it, then run lint again.";

pub fn main(args: &[&str]) -> ExitCode {
    stickler_findings::main_of("stickler lint", run, args)
}

const USAGE: &str = "usage: stickler lint [--json <file>] [--staged | --base <rev> [--head <rev>]]
       stickler lint comments [--json <file>] [<path>...]
       stickler lint tables";

/// Size-rule scope for a full lint run.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Scope<'a> {
    All,
    Staged,
    Base(&'a str, Option<&'a str>),
}

/// Parses `--json`, `--staged`, `--base` and `--head`.
pub(crate) fn parse_args<'a>(args: &[&'a str]) -> Result<(Option<&'a str>, Scope<'a>), String> {
    let (mut json, mut staged, mut base, mut head) = (None, false, None, None);
    let mut it = args.iter();
    while let Some(&arg) = it.next() {
        match arg {
            "--json" => json = Some(*it.next().ok_or(USAGE)?),
            "--staged" => staged = true,
            "--base" => base = Some(*it.next().ok_or(USAGE)?),
            "--head" => head = Some(*it.next().ok_or(USAGE)?),
            _ => return Err(USAGE.into()),
        }
    }
    let scope = match (staged, base, head) {
        (false, None, None) => Scope::All,
        (true, None, None) => Scope::Staged,
        (false, Some(b), h) => Scope::Base(b, h),
        _ => return Err(USAGE.into()),
    };
    Ok((json, scope))
}

fn run(args: &[&str]) -> Result<bool, String> {
    let root = files::repo_root();
    if args == ["tables"] {
        return readme::write(&root, &files::crate_dirs(&root)?).map(|()| true);
    }
    let (json, mut found, mut measures, count) = match args {
        ["comments", rest @ ..] => {
            let (json, paths) = match rest {
                ["--json", file, paths @ ..] => (Some(*file), paths),
                _ => (None, rest),
            };
            let (found, count) = comment_rules(&root, paths)?;
            (json, found, Vec::new(), count)
        }
        _ => {
            let (json, scope) = parse_args(args)?;
            let touched = match scope {
                Scope::All => None,
                Scope::Staged => Some(files::staged_paths(&root)?),
                Scope::Base(base, head) => Some(files::changed_paths(&root, base, head)?),
            };
            let (found, measures, count) = every_rule(&root, touched.as_ref())?;
            (json, found, measures, count)
        }
    };
    found.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    for v in &found {
        println!("{}:{}: {}: {}", v.path, v.line, v.rule, v.message);
    }
    if let Some(file) = json {
        measures.sort_by(|a, b| (&a.path, &a.rule).cmp(&(&b.path, &b.rule)));
        report(&found, measures).write(std::path::Path::new(file))?;
    }
    let fails = found.iter().filter(|v| !is_note(v)).count();
    let notes = found.len() - fails;
    if fails == 0 {
        eprintln!("stickler lint: {count} files clean, {notes} notes");
        return Ok(true);
    }
    eprintln!("stickler lint: {fails} violations, {notes} notes");
    Ok(false)
}

/// The comment rules alone, on `paths`.
fn comment_rules(
    root: &std::path::Path,
    paths: &[&str],
) -> Result<(Vec<Violation>, usize), String> {
    let mut found = Vec::new();
    let named = |s: &files::Source| paths.contains(&s.path.as_str());
    let sources: Vec<files::Source> = files::sources(root)?.into_iter().filter(named).collect();
    for src in &sources {
        comments::check(src, src.path.ends_with(".rs"), &mut found);
    }
    for src in files::hash_sources(root)?.iter().filter(|s| named(s)) {
        comments::check_hash(src, &mut found);
    }
    Ok((found, sources.len()))
}

fn every_rule(
    root: &std::path::Path,
    touched: Option<&BTreeSet<String>>,
) -> Result<(Vec<Violation>, Vec<Measure>, usize), String> {
    let sources = files::sources(root)?;
    let dirs = files::crate_dirs(root)?;
    let (mut found, mut names, mut tests) = (Vec::new(), Vec::new(), Vec::new());
    let mut measures = Vec::new();
    for src in &sources {
        match stickler_shape::conflict(&src.text) {
            Some(line) => found.push(src.violation(line, "conflict", CONFLICT.into())),
            None => check_file(
                src,
                touched,
                &mut found,
                &mut measures,
                &mut names,
                &mut tests,
            ),
        }
    }
    share::check(&dirs, &sources, &tests, touched, &mut found);
    names::check(&dirs, &names, &mut found);
    macros::check(&dirs, &sources, &mut found);
    files::check_crates(&dirs, &sources, touched, &mut found, &mut measures);
    files::check_limits(&LIMITS.line_limits, files::LINES, &measures, &mut found);
    files::check_limits(&LIMITS.file_limits, files::FILES, &measures, &mut found);
    runs::check(&sources, &mut found);
    repo::copies::check(&dirs, &sources, &mut found);
    repo::revisions::check(root, &sources, &mut found);
    files::check_types(root, &mut found)?;
    for src in &files::hash_sources(root)? {
        comments::check_hash(src, &mut found);
    }
    readme::check(root, &dirs, &mut found)?;
    for f in stickler_maps::check(root)? {
        found.push(Violation {
            path: f.path,
            line: f.line,
            rule: "map",
            message: f.message,
        });
    }
    audit::check(root, &dirs, &sources, &mut found)?;
    Ok((found, measures, sources.len()))
}

/// A note advises and does not fail the run.
fn is_note(v: &Violation) -> bool {
    audit::level(v.rule, &LIMITS.warn_rules) == stickler_findings::Level::Note
}

/// Violations as findings, for stickler.
fn report(found: &[Violation], measures: Vec<Measure>) -> stickler_findings::Report {
    let mut r = stickler_findings::Report::new("lint", "Code shape");
    r.measures = measures;
    for v in found {
        r.findings.push(stickler_findings::Finding {
            rule: v.rule.into(),
            level: audit::level(v.rule, &LIMITS.warn_rules),
            path: v.path.clone(),
            line: v.line,
            message: v.message.clone(),
            snippets: Vec::new(),
            fix: None,
        });
    }
    r
}

pub(crate) fn check_file(
    src: &files::Source,
    touched: Option<&BTreeSet<String>>,
    out: &mut Vec<Violation>,
    measures: &mut Vec<Measure>,
    names: &mut Vec<names::Name>,
    tests: &mut Vec<share::TestFile>,
) {
    let base = LIMITS.max_file_lines;
    let max = files::raised(
        &LIMITS.line_limits,
        files::LINES,
        "file-lines",
        &src.path,
        base,
    );
    if measure(measures, "file-lines", &src.path, src.lines, max)
        && touched.is_none_or(|t| t.contains(&src.path))
    {
        out.push(src.violation(1, "file-lines", format!("{} lines (max {max})", src.lines)));
    }
    let is_rust = src.path.ends_with(".rs");
    comments::check(src, is_rust, out);
    if is_rust {
        rust::check(src, touched, out, names, tests);
        text::check(src, &LIMITS.kernel_text, out);
    } else {
        kernel::check(src, names);
    }
}
