use std::collections::BTreeSet;

use crate::files::{Parsed, Source};
use crate::rust::{check, is_test_file, test_lines};
use crate::{Violation, kernel, names};

fn source(path: &str, text: &str) -> Source {
    Source::new(path, text)
}

fn rules_scoped(path: &str, text: &str, touched: Option<&[&str]>) -> Vec<&'static str> {
    let (mut out, mut found): (Vec<Violation>, _) = (Vec::new(), Vec::new());
    let set: Option<BTreeSet<String>> =
        touched.map(|t| t.iter().map(|p| (*p).to_string()).collect());
    let src = source(path, text);
    if path.ends_with(".rs") {
        check(
            &Parsed::new(&src),
            set.as_ref(),
            &mut out,
            &mut found,
            &mut Vec::new(),
        );
    } else {
        kernel::check(&src, &mut found);
    }
    names::check(&[], &found, &mut out);
    out.iter().map(|v| v.rule).collect()
}

fn rules(path: &str, text: &str) -> Vec<&'static str> {
    rules_scoped(path, text, None)
}

#[test]
fn long_names_fail() {
    assert_eq!(
        rules("a.rs", "fn one_two_three_four() {}\n"),
        ["name-segments"]
    );
    assert!(rules("a.rs", "fn one_two_three() {}\n").is_empty());
    let method = "struct S;\nimpl S { fn a_b_c_d(&self) {} }\n";
    assert_eq!(rules("a.rs", method), ["name-segments"]);
    let foreign = "impl Iterator for S { fn size_hint_of_it(&self) {} }\n";
    assert!(rules("a.rs", foreign).is_empty());
    let ours = "trait T { fn a_b_c_d(&self); }\n";
    assert_eq!(rules("a.rs", ours), ["name-segments"]);
}

#[test]
fn kernel_names_fail() {
    let metal = "kernel void add_rows_to_out(device float* x) {}\n";
    assert_eq!(rules("k.metal", metal), ["name-segments"]);
    let cuda = "extern \"C\" __global__ void add_rows(float* x) {}\n";
    assert!(rules("k.cu", cuda).is_empty());
}

#[test]
fn inline_tests_count() {
    let file = syn::parse_file("#[cfg(test)]\nmod t {\n    fn a() {}\n}\n").unwrap();
    assert_eq!(test_lines(&file.items), (4, Some(1)));
    let decl = syn::parse_file("#[cfg(test)]\nmod t_test;\n").unwrap();
    assert_eq!(test_lines(&decl.items), (0, None));
}

#[test]
fn test_only_cfgs() {
    let lines = |cfg: &str| {
        let text = format!("#[cfg({cfg})]\nfn a() {{}}\n");
        test_lines(&syn::parse_file(&text).unwrap().items).0
    };
    assert_eq!(lines("test"), 2);
    assert_eq!(lines("all(unix, test)"), 2);
    assert_eq!(lines("any(test, all(test, unix))"), 2);
    assert_eq!(lines("any(target_os = \"linux\", test)"), 0);
    assert_eq!(lines("not(test)"), 0);
}

#[test]
fn inline_tests_fail() {
    let mut text = "fn a() {}\n".repeat(50);
    text.push_str("#[test]\nfn t() {}\n");
    assert_eq!(rules("a.rs", &text), ["inline-tests"]);
    assert!(rules("a_test.rs", &text).is_empty());
    assert!(rules_scoped("a.rs", &text, Some(&["b.rs"])).is_empty());
    assert_eq!(
        rules_scoped("a.rs", &text, Some(&["a.rs"])),
        ["inline-tests"]
    );
}

#[test]
fn whole_file_tests() {
    assert_eq!(
        rules("helpers.rs", "#![cfg(test)]\nfn a() {}\n"),
        ["inline-tests"]
    );
}

#[test]
fn test_file_names() {
    assert!(is_test_file("crates/x/src/ops_test.rs"));
    assert!(!is_test_file("crates/x/src/tests.rs"));
}

#[test]
fn path_mods_fail() {
    let text = "#[path = \"../x.rs\"]\nmod x;\nmod y {}\n";
    assert_eq!(rules("a.rs", text), ["path-attr"]);
}
