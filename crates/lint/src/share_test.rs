use std::collections::BTreeSet;

use crate::files::Source;
use crate::share::{TestFile, check};

fn src(path: &str, lines: usize) -> Source {
    Source {
        path: path.into(),
        text: String::new(),
        lines,
    }
}

/// Rules broken when `test` has `lines` test lines.
fn share(test: &str, lines: usize, sources: &[Source], touched: Option<&[&str]>) -> Vec<String> {
    let mut out = Vec::new();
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
        &mut out,
    );
    out.iter().map(|v| v.path.clone()).collect()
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
