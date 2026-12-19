//! Limits test lines against module code and crate code.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use stickler_findings::Measure;

use crate::files::{
    Limit, Parsed, Raises, Source, crate_sources, is_source, owner, raised, touched_crates,
};
use crate::rust::{inline_tests, is_test_file};
use crate::{LIMITS, Violation, measure};

/// Overrides in `test_share_limits`, by test file or crate directory.
pub(crate) const SHARE: Raises = Raises {
    name: "test-share-limit",
    krate: "test-share",
    file: "test-share",
};

/// Lines of `#[test]` functions in one test file.
pub struct TestFile {
    pub path: String,
    pub lines: usize,
}

/// `foo.rs` for `foo_test.rs`, or `foo/mod.rs` or `foo.rs` for `foo/foo_test.rs`.
fn module_of<'a>(path: &str, sources: &'a [Source]) -> Option<&'a Source> {
    let p = Path::new(path);
    let base = p.file_stem()?.to_str()?.strip_suffix("_test")?;
    let dir = p.parent()?;
    let mut paths = vec![dir.join(format!("{base}.rs"))];
    if dir.file_name().is_some_and(|d| d == base) {
        paths.push(dir.join("mod.rs"));
        paths.extend(dir.parent().map(|up| up.join(format!("{base}.rs"))));
    }
    sources
        .iter()
        .find(|s| paths.iter().any(|c| Path::new(&s.path) == c))
}

/// Records the share at `path`. Returns its limit when over.
fn over(
    (tests, code): (usize, usize),
    path: &str,
    limits: &[Limit],
    measures: &mut Vec<Measure>,
) -> Option<usize> {
    let max = raised(
        limits,
        SHARE,
        SHARE.krate,
        path,
        LIMITS.max_module_test_percent,
    );
    let percent = (tests * 100).div_ceil((tests + code).max(1));
    measure(measures, SHARE.krate, path, percent, max).then_some(max)
}

fn message(tests: usize, code: usize, what: &str, max: usize) -> String {
    format!("{tests} test lines beside {code} lines of {what} (max {max}% of both)")
}

/// Unpaired test files count against their crate's other code.
pub fn check(
    dirs: &[String],
    sources: &[Source],
    tests: &[TestFile],
    touched: Option<&BTreeSet<String>>,
    limits: &[Limit],
    out: &mut Vec<Violation>,
    measures: &mut Vec<Measure>,
) {
    let mut pooled: BTreeMap<&str, (usize, bool)> = BTreeMap::new();
    for t in tests {
        match module_of(&t.path, sources) {
            Some(m) => {
                let hit = touched.is_none_or(|s| s.contains(&t.path) || s.contains(&m.path));
                let max = over((t.lines, m.lines), &t.path, limits, measures);
                if let Some(max) = max.filter(|_| hit) {
                    out.push(Violation {
                        path: t.path.clone(),
                        line: 1,
                        rule: SHARE.krate,
                        message: message(t.lines, m.lines, &m.path, max),
                    });
                }
            }
            None => {
                if let Some(dir) = owner(dirs, &t.path) {
                    let entry = pooled.entry(dir).or_default();
                    entry.0 += t.lines;
                    if touched.is_some_and(|s| s.contains(&t.path)) {
                        entry.1 = true;
                    }
                }
            }
        }
    }
    let touched_code: Option<BTreeSet<&str>> = touched.map(|set| {
        set.iter()
            .filter(|p| is_source(p) && !is_test_file(p))
            .filter_map(|p| owner(dirs, p))
            .collect()
    });
    for (dir, (lines, test_hit)) in pooled {
        let hit = touched_code
            .as_ref()
            .is_none_or(|c| test_hit || c.contains(dir));
        let code = sources
            .iter()
            .filter(|s| owner(dirs, &s.path) == Some(dir) && !is_test_file(&s.path))
            .map(|s| s.lines)
            .sum();
        let path = format!("{dir}Cargo.toml");
        let max = over((lines, code), &path, limits, measures);
        if let Some(max) = max.filter(|_| hit) {
            out.push(Violation {
                path,
                line: 1,
                rule: SHARE.krate,
                message: message(lines, code, "crate code", max),
            });
        }
    }
}

/// Overrides in `crate_test_limits`, by crate directory.
pub(crate) const TESTS: Raises = Raises {
    name: "crate-test-limit",
    krate: "crate-test-share",
    file: "",
};

/// Inline test lines in a non-test Rust file.
pub(crate) fn inline_count(parsed: &Parsed) -> Option<usize> {
    let src = parsed.src;
    if !src.path.ends_with(".rs") || is_test_file(&src.path) || !src.text.contains("test") {
        return None;
    }
    parsed.ast().map(|file| inline_tests(src, file).0)
}

/// Test lines in one file of crate `dir`.
fn test_code(dir: &str, src: &Source, cached: Option<&BTreeMap<&str, usize>>) -> usize {
    let rel = src.path.strip_prefix(dir).unwrap_or(&src.path);
    if is_test_file(&src.path) || rel.starts_with("tests/") {
        return src.lines;
    }
    if !src.path.ends_with(".rs") || !src.text.contains("test") {
        return 0;
    }
    if let Some(map) = cached {
        return map.get(src.path.as_str()).copied().unwrap_or(0);
    }
    match src.ast() {
        Some(file) => inline_tests(src, &file).0,
        None => 0,
    }
}

/// Test lines, total lines and test files of one crate.
#[derive(Default)]
struct Share<'a> {
    tests: usize,
    total: usize,
    files: Vec<(usize, &'a str)>,
}

/// Whole test files and test modules against crate lines.
pub(crate) fn check_crates(
    dirs: &[String],
    sources: &[Source],
    limits: (Option<usize>, &[Limit]),
    touched: Option<&BTreeSet<String>>,
    out: &mut Vec<Violation>,
    measures: &mut Vec<Measure>,
) {
    check_crates_in(dirs, sources, limits, touched, None, out, measures);
}

pub(crate) fn check_crates_in(
    dirs: &[String],
    sources: &[Source],
    (base, limits): (Option<usize>, &[Limit]),
    touched: Option<&BTreeSet<String>>,
    cached: Option<&BTreeMap<&str, usize>>,
    out: &mut Vec<Violation>,
    measures: &mut Vec<Measure>,
) {
    let Some(base) = base else {
        return;
    };
    let scope = touched.map(|t| touched_crates(dirs, t));
    let mut crates: BTreeMap<&str, Share> = BTreeMap::new();
    for (dir, src) in crate_sources(dirs, sources) {
        let share = crates.entry(dir).or_default();
        let n = test_code(dir, src, cached);
        share.tests += n;
        share.total += src.lines;
        if n > 0 {
            share.files.push((n, &src.path));
        }
    }
    for (dir, mut share) in crates {
        let path = format!("{dir}Cargo.toml");
        let max = raised(limits, TESTS, TESTS.krate, &path, base);
        let percent = (share.tests * 100).div_ceil(share.total.max(1));
        let check = scope.as_ref().is_none_or(|s| s.contains(dir));
        if !measure(measures, TESTS.krate, &path, percent, max) || !check {
            continue;
        }
        share.files.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
        let top: Vec<String> = share
            .files
            .iter()
            .take(3)
            .map(|(n, p)| format!("{p} {n}"))
            .collect();
        out.push(Violation {
            path,
            line: 1,
            rule: TESTS.krate,
            message: format!(
                "{} of {} lines are tests, {percent}% (max {max}%). Largest: {}",
                share.tests,
                share.total,
                top.join(", ")
            ),
        });
    }
}
