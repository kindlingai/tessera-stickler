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

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use stickler_findings::Measure;

fn default_extensions() -> Vec<String> {
    vec!["rs".into()]
}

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
    #[serde(default)]
    pub max_macro_files: Option<usize>,
    #[serde(default)]
    pub min_macro_calls: Option<usize>,
    pub max_test_percent: usize,
    pub max_module_test_percent: usize,
    #[serde(default)]
    pub max_crate_test_percent: Option<usize>,
    #[serde(default)]
    pub shape_steps: Vec<(usize, usize)>,
    #[serde(default = "default_extensions")]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub hash_comment_files: Vec<String>,
    #[serde(default)]
    pub file_types: Vec<String>,
    #[serde(default)]
    pub file_type_exceptions: Vec<files::Exception>,
    #[serde(default)]
    pub kernel_homes: Vec<files::Home>,
    #[serde(default)]
    pub line_limits: Vec<files::Limit>,
    #[serde(default)]
    pub file_limits: Vec<files::Limit>,
    #[serde(default)]
    pub crate_test_limits: Vec<files::Limit>,
    #[serde(default)]
    pub test_share_limits: Vec<files::Limit>,
    #[serde(default)]
    pub layers: Vec<Vec<String>>,
    #[serde(default)]
    pub layer_allow: Vec<audit::Allow>,
    #[serde(default)]
    pub facade: Option<audit::Facade>,
    #[serde(default)]
    pub placement_gap: usize,
    #[serde(default)]
    pub thin_edge: Option<audit::Thin>,
    #[serde(default)]
    pub warn_rules: Vec<String>,
    #[serde(default)]
    pub min_repeat_statements: usize,
    #[serde(default)]
    pub repeat_exprs: Option<audit::Exprs>,
    #[serde(default)]
    pub timing_exempt: Vec<String>,
    #[serde(default)]
    pub external_api: Vec<audit::External>,
    #[serde(default)]
    pub allowed_type_copies: Vec<Vec<String>>,
    #[serde(default)]
    pub kernel_text: text::Config,
    #[serde(default)]
    pub spec_paths: Vec<String>,
    #[serde(default)]
    pub maps_dir: String,
    #[serde(default)]
    pub publish_groups: bool,
    #[serde(default)]
    pub workspace: String,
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
            let (touched, from) = match scope {
                Scope::All => (None, None),
                Scope::Staged => (Some(files::staged_paths(&root)?), Some("HEAD".to_string())),
                Scope::Base(base, head) => {
                    let from = files::diff_from(&root, base, head.unwrap_or("HEAD"));
                    (Some(files::changed_paths(&root, &from, head)?), Some(from))
                }
            };
            let (mut found, measures, count) = every_rule(&root, touched.as_ref())?;
            if let Some(rev) = from {
                files::check_growth(&root, &rev, &measures, &mut found)?;
            }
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

/// Which rule groups a touched-file set can affect.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Needs {
    pub full: bool,
    pub sources: bool,
    pub manifests: bool,
    pub hash: bool,
    pub readme: bool,
    pub revisions: bool,
    pub maps: bool,
}

impl Needs {
    fn all() -> Self {
        Self {
            full: true,
            sources: true,
            manifests: true,
            hash: true,
            readme: true,
            revisions: true,
            maps: true,
        }
    }

    pub(crate) fn for_scope(touched: Option<&BTreeSet<String>>) -> Self {
        let Some(set) = touched else {
            return Self::all();
        };
        if set.contains("lint.toml") {
            return Self::all();
        }
        let source = set.iter().any(|p| files::is_source(p));
        let manifest = set.iter().any(|p| files::is_manifest(p));
        let readme = set
            .iter()
            .any(|p| p == "README.md" || p.ends_with("/README.md"));
        let workflow = set.contains(".github/workflows/ci.yml") || set.contains("action.yml");
        let dir = LIMITS.maps_dir.as_str();
        let map = !dir.is_empty() && set.iter().any(|p| p.starts_with(dir));
        let hash = set.iter().any(|p| files::is_hash_source(p));
        Self {
            full: false,
            sources: source || manifest,
            manifests: manifest,
            hash,
            readme: readme || manifest,
            revisions: workflow || source,
            maps: !dir.is_empty() && (map || source || manifest),
        }
    }
}

fn check_maps(root: &std::path::Path, out: &mut Vec<Violation>) -> Result<(), String> {
    if LIMITS.maps_dir.is_empty() {
        return Ok(());
    }
    for f in stickler_maps::check(root)? {
        out.push(Violation {
            path: f.path,
            line: f.line,
            rule: "map",
            message: f.message,
        });
    }
    Ok(())
}

fn every_rule(
    root: &std::path::Path,
    touched: Option<&BTreeSet<String>>,
) -> Result<(Vec<Violation>, Vec<Measure>, usize), String> {
    let needs = Needs::for_scope(touched);
    let scope = (!needs.full).then_some(touched).flatten();
    let mut found = Vec::new();
    let mut measures = Vec::new();
    files::check_types(root, &mut found)?;
    if needs.hash {
        for src in &files::hash_sources_in(root, scope)? {
            comments::check_hash(src, &mut found);
        }
    }
    if !needs.sources {
        if needs.readme {
            readme::check(root, &files::crate_dirs(root)?, &mut found)?;
        }
        if needs.revisions {
            repo::revisions::check(root, &files::sources(root)?, &mut found);
        }
        if needs.maps {
            check_maps(root, &mut found)?;
        }
        if let Some(set) = touched {
            keep_notes(&[], set, &mut found);
        }
        return Ok((found, measures, touched.map_or(0, BTreeSet::len)));
    }
    let sources = files::sources(root)?;
    let dirs = files::crate_dirs(root)?;
    let pkgs = audit::load(root)?;
    let crates = scope.map(|t| files::affected_crates(&dirs, t));
    let (mut names, mut tests) = (Vec::new(), Vec::new());
    let mut inline = BTreeMap::new();
    let mut copies = repo::copies::Collector::default();
    let mut pass = audit::Pass::new(&dirs, &pkgs, scope, needs.manifests)?;
    for src in &sources {
        let parsed = files::Parsed::new(src);
        let in_file = scope.is_none_or(|t| t.contains(&src.path));
        let in_crate = crates
            .as_ref()
            .is_none_or(|c| files::owner(&dirs, &src.path).is_some_and(|d| c.contains(d)));
        if in_file && let Some(line) = stickler_shape::conflict(&src.text) {
            found.push(src.violation(line, "conflict", CONFLICT.into()));
        } else {
            check_file(
                &parsed,
                scope,
                in_crate,
                &mut found,
                &mut measures,
                &mut names,
                &mut tests,
            );
        }
        if let Some(n) = share::inline_count(&parsed) {
            inline.insert(src.path.as_str(), n);
        }
        copies.visit(&parsed);
        pass.visit(&parsed);
    }
    let share_limits = LIMITS.test_share_limits.as_slice();
    share::check(
        &dirs,
        &sources,
        &tests,
        scope,
        share_limits,
        &mut found,
        &mut measures,
    );
    files::check_limits(share_limits, share::SHARE, &measures, &mut found);
    names::check(&dirs, &names, &mut found);
    macros::check(&dirs, &sources, crates.as_ref(), &mut found);
    files::check_crates(&dirs, &sources, scope, &mut found, &mut measures);
    files::check_limits(&LIMITS.line_limits, files::LINES, &measures, &mut found);
    files::check_limits(&LIMITS.file_limits, files::FILES, &measures, &mut found);
    let test_cfg = (
        LIMITS.max_crate_test_percent,
        LIMITS.crate_test_limits.as_slice(),
    );
    share::check_crates_in(
        &dirs,
        &sources,
        test_cfg,
        scope,
        Some(&inline),
        &mut found,
        &mut measures,
    );
    files::check_limits(
        &LIMITS.crate_test_limits,
        share::TESTS,
        &measures,
        &mut found,
    );
    let (mut copies_out, mut audit_out) = (Vec::new(), Vec::new());
    copies.finish(&dirs, &mut copies_out);
    pass.finish(&mut audit_out);
    drop((names, tests, inline, pkgs));
    runs::check(&sources, scope, &mut found);
    found.extend(copies_out);
    if needs.revisions {
        repo::revisions::check(root, &sources, &mut found);
    }
    if needs.readme {
        readme::check(root, &dirs, &mut found)?;
    }
    if needs.maps {
        check_maps(root, &mut found)?;
    }
    found.extend(audit_out);
    if let Some(set) = touched {
        keep_notes(&dirs, set, &mut found);
    }
    Ok((found, measures, sources.len()))
}

/// A note advises and does not fail the run.
fn is_note(v: &Violation) -> bool {
    audit::level(v.rule, &LIMITS.warn_rules) == stickler_findings::Level::Note
}

/// Drops advice notes outside touched files and touched crates.
pub(crate) fn keep_notes(dirs: &[String], touched: &BTreeSet<String>, found: &mut Vec<Violation>) {
    let crates = files::affected_crates(dirs, touched);
    found.retain(|v| {
        if !is_note(v) || v.path.is_empty() {
            return true;
        }
        if touched.contains(&v.path) {
            return true;
        }
        files::is_manifest(&v.path)
            && files::owner(dirs, &v.path).is_some_and(|d| crates.contains(d))
    });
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
    parsed: &files::Parsed,
    touched: Option<&BTreeSet<String>>,
    in_crate: bool,
    out: &mut Vec<Violation>,
    measures: &mut Vec<Measure>,
    names: &mut Vec<names::Name>,
    tests: &mut Vec<share::TestFile>,
) {
    let src = parsed.src;
    let base = LIMITS.max_file_lines;
    let max = files::raised(
        &LIMITS.line_limits,
        files::LINES,
        "file-lines",
        &src.path,
        base,
    );
    let in_file = touched.is_none_or(|t| t.contains(&src.path));
    if measure(measures, "file-lines", &src.path, src.lines, max) && in_file {
        out.push(src.violation(1, "file-lines", format!("{} lines (max {max})", src.lines)));
    }
    if !in_file && !in_crate {
        return;
    }
    let is_rust = src.path.ends_with(".rs");
    if in_file {
        comments::check(src, is_rust, out);
    }
    if is_rust {
        rust::check(parsed, touched, out, names, tests);
        if in_file {
            text::check(parsed, &LIMITS.kernel_text, out);
        }
    } else {
        kernel::check(src, names);
    }
}
