use std::collections::{BTreeMap, BTreeSet};

use crate::files::{Exception, Home, Limit, Source, check_crates, check_homes, check_paths};
use crate::files::{FILES, LINES, check_limits, macro_dir, raised};
use crate::macros::{calls, check};
use crate::{LIMITS, Needs, Scope, Violation, check_file, keep_notes, parse_args};

fn source(path: &str, text: &str) -> Source {
    Source::new(path, text)
}

fn rules(sources: &[Source]) -> Vec<&'static str> {
    let dirs = ["crates/a/".to_string()];
    let mut out = Vec::new();
    check(&dirs, sources, None, &mut out);
    check_crates(&dirs, sources, None, &mut out, &mut Vec::new());
    out.iter().map(|v| v.rule).collect()
}

#[test]
fn calls_count_bangs() {
    let mut c = BTreeMap::new();
    calls("a!(); x::b![1]; { a!{} } c + d".parse().unwrap(), &mut c);
    assert_eq!(
        (c.get("a"), c.get("b"), c.get("c")),
        (Some(&2), Some(&1), None)
    );
}

#[test]
fn macro_dirs_found() {
    let m = macro_dir("crates/a/", "crates/a/src/macros/x.rs");
    assert_eq!(m, Some(("Rust", "crates/a/src/macros".into())));
    assert_eq!(macro_dir("crates/macros/", "crates/macros/src/x.rs"), None);
}

const DEF: &str = "macro_rules! twice { ($e:expr) => { $e; twice!(@ $e) }; }\n";

/// Files named `crates/a/src/{prefix}{i}.rs` for `i` in `0..n`.
fn many(n: usize, prefix: impl Fn(usize) -> String, text: &str) -> Vec<Source> {
    (0..n)
        .map(|i| source(&format!("crates/a/src/{}{i}.rs", prefix(i)), text))
        .collect()
}

/// Source sets and the rules each breaks.
fn cases() -> Vec<(Vec<Source>, Vec<&'static str>)> {
    let defs = || source("crates/a/src/macros/mod.rs", DEF);
    let lib = |text| source("crates/a/src/lib.rs", text);
    let mut capped = many(25, |_| "f".into(), "fn f() {}\n");
    capped.push(source("crates/a/src/macros/mod.rs", "mod x;\n"));
    vec![
        (
            vec![defs(), lib("fn f() { twice!(1); twice!(2); }\n")],
            vec![],
        ),
        // Calls inside the definition do not count.
        (
            vec![defs(), lib("fn f() { twice!(1); }\n")],
            vec!["macro-calls"],
        ),
        (
            vec![source(
                "crates/a/src/macros/mod.rs",
                "mod more;\nfn helper() {}\n",
            )],
            vec!["macro-content"],
        ),
        (
            many(6, |_| "macros/m".into(), "mod x;\n"),
            vec!["macro-files"],
        ),
        (capped, vec![]),
        (many(26, |_| "f".into(), "fn f() {}\n"), vec!["crate-files"]),
        (many(26, |i| format!("d{}/f", i % 2), "fn f() {}\n"), vec![]),
    ]
}

#[test]
fn macro_rules_checked() {
    for (i, (sources, want)) in cases().into_iter().enumerate() {
        assert_eq!(rules(&sources), want, "case {i}");
    }
}

fn found(paths: &[&str], exceptions: &[(&str, &str)], gone: &str) -> Vec<String> {
    let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    let allowed = ["*.rs".to_string(), ".githooks/*".to_string()];
    let exceptions: Vec<Exception> = exceptions
        .iter()
        .map(|(path, reason)| Exception {
            path: path.to_string(),
            reason: reason.to_string(),
        })
        .collect();
    let mut out = Vec::new();
    check_paths(&paths, &allowed, &exceptions, |p| p != gone, &mut out);
    out.iter().map(|v| v.message.clone()).collect()
}

/// Paths that break a home for `.cu` files.
fn homeless(paths: &[&str]) -> Vec<String> {
    let text = |items: &[&str]| items.iter().map(|s| s.to_string()).collect();
    let homes = [Home {
        files: text(&["*.cu"]),
        dirs: text(&["r/cuda-*", "kit/*"]),
    }];
    let paths: Vec<String> = text(paths);
    let mut out = Vec::new();
    check_homes(&paths, &homes, &mut out);
    out.into_iter().map(|v| v.path).collect()
}

#[test]
fn file_type_rule() {
    let kernels = ["r/cuda-a/m.cu", "r/b/m.cu", "kit/g.cu", "r/b/a.rs"];
    assert_eq!(homeless(&kernels), ["r/b/m.cu"]);
    let tree = ["a/b.rs", ".githooks/pre-commit", "t/ref.py"];
    assert!(found(&tree, &[("t/ref.py", "why")], "").is_empty());
    let bare = found(&tree, &[], "");
    assert!(bare.len() == 1 && bare[0].contains("not allowed"));
    let stale = found(&tree[..2], &[("t/ref.py", "")], "t/ref.py");
    assert_eq!(stale.len(), 2);
}

/// Violations and measures from a crate one file over.
fn oversized() -> (Vec<String>, Vec<String>) {
    let dirs = ["crates/a/".to_string()];
    let (mut out, mut measures) = (Vec::new(), Vec::new());
    let sources = many(26, |_| "f".into(), "fn f() {}\n");
    check_crates(&dirs, &sources, None, &mut out, &mut measures);
    let found = out.iter().map(|v| format!("{} {}", v.path, v.message));
    let sizes = measures
        .iter()
        .map(|m| format!("{} {} {}/{}", m.path, m.rule, m.value, m.max));
    (found.collect(), sizes.collect())
}

/// What `oversized` should give, from the lint.toml limits.
fn oversized_wanted() -> (Vec<String>, Vec<String>) {
    let (files, lines) = (LIMITS.max_crate_files_base, LIMITS.max_crate_lines);
    let path = "crates/a/Cargo.toml";
    let found = format!("{path} 26 source files (max {files} for 1 source directories)");
    let sizes = [
        format!("{path} crate-files 26/{files}"),
        format!("{path} crate-lines 26/{lines}"),
    ];
    (vec![found], sizes.into())
}

#[test]
fn crate_measures_match_violations() {
    assert_eq!(oversized(), oversized_wanted());
}

/// Maxes and faults for `a.rs` at 1200 lines.
fn limit_faults(limits: &[(&str, &str)]) -> Vec<String> {
    let limit = |&(path, reason): &(&str, &str)| Limit {
        path: path.into(),
        max: 2000,
        reason: reason.into(),
    };
    let limits: Vec<Limit> = limits.iter().map(limit).collect();
    let mut measures = Vec::new();
    let max = raised(&limits, LINES, "file-lines", "a.rs", 1000);
    crate::measure(&mut measures, "file-lines", "a.rs", 1200, max);
    let mut out = Vec::new();
    check_limits(&limits, LINES, &measures, &mut out);
    let maxes = measures.iter().map(|m| m.max.to_string());
    maxes.chain(out.into_iter().map(|v| v.message)).collect()
}

#[test]
fn line_limit_rule() {
    assert_eq!(limit_faults(&[("a.rs", "why")]), ["2000"]);
    let faults = limit_faults(&[("a.rs", ""), ("c/", "why")]);
    assert!(faults[1].contains("needs a reason") && faults[2].contains("names nothing"));
    let crates = [Limit {
        path: "c/".into(),
        max: 40,
        reason: "why".into(),
    }];
    assert_eq!(
        raised(&crates, FILES, "crate-files", "c/Cargo.toml", 25),
        40
    );
    assert_eq!(
        raised(&crates, FILES, "crate-files", "d/Cargo.toml", 25),
        25
    );
    let root = [Limit {
        path: "./".into(),
        max: 70,
        reason: "why".into(),
    }];
    assert_eq!(raised(&root, FILES, "crate-files", "Cargo.toml", 25), 70);
}

#[cfg(unix)]
#[test]
fn links_skipped() {
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/scratch"));
    let dir = dir.join(format!("links-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.cu"), "x").unwrap();
    std::os::unix::fs::symlink("a.cu", dir.join("b.cu")).unwrap();
    let got = ["a.cu", "b.cu"].map(|p| stickler_shape::linked(&dir, p));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got, [false, true]);
}

#[test]
fn touched_scope_limits_sizes() {
    assert_eq!(parse_args(&[]), Ok((None, Scope::All)));
    assert_eq!(
        parse_args(&["--json", "r.json", "--staged"]),
        Ok((Some("r.json"), Scope::Staged))
    );
    assert_eq!(
        parse_args(&["--base", "main", "--head", "HEAD"]),
        Ok((None, Scope::Base("main", Some("HEAD"))))
    );
    assert!(parse_args(&["--staged", "--base", "main"]).is_err());
    assert!(parse_args(&["--head", "HEAD"]).is_err());
    let dirs = ["crates/a/".to_string()];
    let sources = many(26, |_| "f".into(), "fn f() {}\n");
    let set =
        |items: &[&str]| -> BTreeSet<String> { items.iter().map(|s| s.to_string()).collect() };
    let crate_hits = |touched: &[&str]| {
        let (mut out, mut measures) = (Vec::new(), Vec::new());
        check_crates(
            &dirs,
            &sources,
            Some(&set(touched)),
            &mut out,
            &mut measures,
        );
        (out.len(), measures.len())
    };
    assert_eq!(crate_hits(&["crates/b/src/lib.rs"]), (0, 2));
    assert_eq!(
        crate_hits(&["crates/a/Cargo.toml", "crates/a/src/macros/m.rs"]),
        (0, 2)
    );
    assert_eq!(crate_hits(&["crates/a/src/f0.rs"]), (1, 2));
    let big = Source::with_lines("crates/a/src/big.rs", LIMITS.max_file_lines + 1);
    let file_hits = |touched: &[&str]| {
        let (mut out, mut measures, mut names, mut tests) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        check_file(
            &crate::files::Parsed::new(&big),
            Some(&set(touched)),
            false,
            &mut out,
            &mut measures,
            &mut names,
            &mut tests,
        );
        (out.len(), measures.len())
    };
    assert_eq!(file_hits(&["crates/a/src/other.rs"]), (0, 1));
    assert_eq!(file_hits(&["crates/a/src/big.rs"]), (1, 1));
    let n = |p: &[&str]| Needs::for_scope(Some(&set(p)));
    assert!(!n(&["AGENTS.md"]).sources && !n(&["AGENTS.md"]).hash && !n(&["AGENTS.md"]).maps);
    assert!(n(&["a.sh"]).hash && !n(&["a.sh"]).sources);
    assert!(n(&["README.md"]).readme && !n(&["README.md"]).sources);
    assert!(n(&["maps/add_x.toml"]).maps && !n(&["maps/add_x.toml"]).sources);
    assert!(n(&["a/src/lib.rs"]).sources && !n(&["a/src/lib.rs"]).manifests);
    assert!(n(&["a/Cargo.toml"]).manifests && n(&["a/Cargo.toml"]).readme);
    assert!(n(&["lint.toml"]).full);
    let v = |path: &str, rule: &'static str| Violation {
        path: path.into(),
        line: 1,
        rule,
        message: String::new(),
    };
    let mut notes = vec![
        v("crates/a/src/f0.rs", "type-copy"),
        v("crates/a/src/f1.rs", "type-copy"),
        v("crates/a/Cargo.toml", "thin-edge"),
        v("crates/b/Cargo.toml", "placement"),
        v("crates/b/src/x.rs", "unused-pub"),
    ];
    let all_dirs = ["crates/a/".into(), "crates/b/".into()];
    keep_notes(&all_dirs, &set(&["crates/a/src/f0.rs"]), &mut notes);
    let kept: Vec<&str> = notes.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(
        kept,
        [
            "crates/a/src/f0.rs",
            "crates/a/Cargo.toml",
            "crates/b/src/x.rs"
        ]
    );
}

fn measures(list: &[(&str, &str, usize)]) -> Vec<stickler_findings::Measure> {
    let one = |&(rule, path, value): &(&str, &str, usize)| stickler_findings::Measure {
        rule: rule.into(),
        path: path.into(),
        value,
        max: 0,
    };
    list.iter().map(one).collect()
}

#[test]
fn held_breaches_drop() {
    let before = measures(&[
        ("file-lines", "a.rs", 1001),
        ("crate-lines", "k/Cargo.toml", 9),
    ]);
    let now = measures(&[
        ("file-lines", "a.rs", 1001),
        ("file-lines", "new.rs", 1200),
        ("crate-lines", "k/Cargo.toml", 10),
    ]);
    let mut found = Vec::new();
    for (rule, path) in [
        ("file-lines", "a.rs"),
        ("file-lines", "new.rs"),
        ("crate-lines", "k/Cargo.toml"),
        ("comment-words", "a.rs"),
    ] {
        found.push(crate::Violation {
            path: path.into(),
            line: 1,
            rule,
            message: String::new(),
        });
    }
    crate::files::keep_grown(&before, &now, &mut found);
    let kept: Vec<_> = found.iter().map(|v| (v.rule, v.path.as_str())).collect();
    let want = [
        ("file-lines", "new.rs"),
        ("crate-lines", "k/Cargo.toml"),
        ("comment-words", "a.rs"),
    ];
    assert_eq!(kept, want);
}
