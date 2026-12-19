use std::collections::BTreeSet;

use crate::files::{Limit, Source};
use crate::share::{TestFile, check, check_crates};

fn src(path: &str, lines: usize) -> Source {
    Source::with_lines(path, lines)
}

/// Rules broken when `test` has `lines` test lines.
fn share(test: &str, lines: usize, sources: &[Source], touched: Option<&[&str]>) -> Vec<String> {
    raised_share(test, lines, sources, touched, &[])
}

fn raised_share(
    test: &str,
    lines: usize,
    sources: &[Source],
    touched: Option<&[&str]>,
    limits: &[Limit],
) -> Vec<String> {
    let (mut out, mut measures) = (Vec::new(), Vec::new());
    let dirs = ["c/".to_string()];
    let set: Option<BTreeSet<String>> =
        touched.map(|t| t.iter().map(|p| (*p).to_string()).collect());
    check(
        &dirs,
        sources,
        &[TestFile {
            path: test.into(),
            lines,
        }],
        set.as_ref(),
        limits,
        &mut out,
        &mut measures,
    );
    out.iter().map(|v| v.path.clone()).collect()
}

#[test]
fn share_raises() {
    let code = [src("c/src/foo.rs", 75)];
    let (foo, lone) = ("c/src/foo_test.rs", "c/src/lone_test.rs");
    let raise = |path: &str| Limit {
        path: path.into(),
        max: 40,
        reason: "why".into(),
    };
    assert!(raised_share(foo, 50, &code, None, &[raise(foo)]).is_empty());
    assert_eq!(raised_share(foo, 51, &code, None, &[raise(foo)]), [foo]);
    assert!(raised_share(lone, 50, &code, None, &[raise("c/")]).is_empty());
    assert_eq!(
        raised_share(lone, 50, &code, None, &[raise(foo)]),
        ["c/Cargo.toml"]
    );
}

#[test]
fn tests_pair() {
    let code = [src("c/src/foo.rs", 75), src("c/src/bar/mod.rs", 75)];
    let (foo, bar, lone) = (
        "c/src/foo_test.rs",
        "c/src/bar/bar_test.rs",
        "c/src/lone_test.rs",
    );
    assert!(share(foo, 25, &code, None).is_empty());
    assert_eq!(share(foo, 26, &code, None), [foo]);
    assert_eq!(share(bar, 26, &code, None), [bar]);
    let nested = "c/src/foo/foo_test.rs";
    assert_eq!(share(nested, 26, &code, None), [nested]);
    assert_eq!(share(lone, 51, &code, None), ["c/Cargo.toml"]);
    assert!(share("c/tests/end_test.rs", 50, &code, None).is_empty());
    assert!(share(foo, 26, &code, Some(&["c/src/bar/mod.rs"])).is_empty());
    assert_eq!(share(foo, 26, &code, Some(&["c/src/foo.rs"])), [foo]);
    assert!(share(lone, 51, &code, Some(&[foo])).is_empty());
    assert_eq!(share(lone, 51, &code, Some(&[lone])), ["c/Cargo.toml"]);
    assert_eq!(
        share(lone, 51, &code, Some(&["c/src/foo.rs"])),
        ["c/Cargo.toml"]
    );
}

/// Failures for crate `c/` at `max`, or 20 under `raise`.
fn crate_share(max: Option<usize>, raise: &str) -> Vec<String> {
    let inline = format!(
        "{}#[cfg(test)]\nmod t {{\n    fn h() {{}}\n}}\n",
        "fn f() {}\n".repeat(16)
    );
    let sources = [
        Source::new("c/src/lib.rs", "fn f() {}\n".repeat(64)),
        Source::new("c/src/a_test.rs", "fn helper() {}\n".repeat(10)),
        Source::new("c/tests/end.rs", "fn helper() {}\n".repeat(6)),
        Source::new("c/src/b.rs", inline),
    ];
    let limits = [Limit {
        path: raise.into(),
        max: 20,
        reason: "why".into(),
    }];
    let (mut out, mut measures) = (Vec::new(), Vec::new());
    let dirs = ["c/".to_string()];
    check_crates(
        &dirs,
        &sources,
        (max, &limits),
        None,
        &mut out,
        &mut measures,
    );
    out.into_iter()
        .map(|v| format!("{}: {}", v.path, v.message))
        .collect()
}

#[test]
fn crate_share_counts_files() {
    assert_eq!(
        crate_share(Some(19), "d/"),
        ["c/Cargo.toml: 20 of 100 lines are tests, 20% (max 19%). \
          Largest: c/src/a_test.rs 10, c/tests/end.rs 6, c/src/b.rs 4"]
    );
    assert!(crate_share(Some(19), "c/").is_empty());
    assert!(crate_share(None, "d/").is_empty());
}
