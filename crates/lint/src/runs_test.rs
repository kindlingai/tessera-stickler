use std::collections::BTreeSet;

use crate::files::Source;
use crate::runs::check;

fn source(path: &str, text: String) -> Source {
    Source::new(path, text)
}

/// `len` lines of `line(i, n)` per path.
fn sources(len: usize, paths: &[&str], line: impl Fn(usize, usize) -> String) -> Vec<Source> {
    let text = |n: usize| (0..len).map(|i| line(i, n) + "\n").collect();
    let paths = paths.iter().enumerate();
    paths.map(|(n, p)| source(p, text(n))).collect()
}

fn count(srcs: &[Source], touched: Option<&str>, skip_mods: bool) -> usize {
    let touched = touched.map(|p| BTreeSet::from([p.to_string()]));
    let mut out = Vec::new();
    check(srcs, touched.as_ref(), skip_mods, &mut out);
    out.len()
}

fn hits_of(len: usize, paths: &[&str], line: impl Fn(usize, usize) -> String) -> usize {
    count(&sources(len, paths, line), None, true)
}

fn hits(paths: &[&str], line: impl Fn(usize, usize) -> String) -> usize {
    hits_of(11, paths, line)
}

/// A call with `i` arguments, named by `n`.
fn call(i: usize, n: usize) -> String {
    format!("let v{n} = f{n}({});", format!("x{n}, ").repeat(i))
}

#[test]
fn copies_per_type() {
    assert_eq!(hits(&["a.rs", "b.rs", "c.rs"], call), 0);
    assert_eq!(hits(&["a.rs", "b.rs", "c.rs", "d.rs"], call), 1);
    assert_eq!(hits(&["a.rs", "b.rs", "c.rs", "d.cu"], call), 0);
    let srcs = sources(11, &["a.rs", "b.rs", "c.rs", "d.rs"], call);
    assert_eq!(count(&srcs, Some("other.rs"), true), 0);
    assert_eq!(count(&srcs, Some("d.rs"), true), 1);
}

#[test]
fn struct_fields_keep_names() {
    let all = ["a.rs", "b.rs", "c.rs", "d.rs"];
    let def = |own: bool| {
        move |i: usize, n: usize| match (i, i % 2) {
            (0, _) => format!("pub struct S{n} {{"),
            (_, 0) => format!("pub f{i}{}: Vec<u8>,", if own { n } else { 0 }),
            _ => format!("pub g{i}{}: u8,", if own { n } else { 0 }),
        }
    };
    let init = |i: usize, n: usize| match (i, i % 2) {
        (0, _) => format!("let s{n} = S {{"),
        (_, 0) => format!("a{n}: x{n},"),
        _ => format!("b{n}: f(x{n}),"),
    };
    assert_eq!(hits(&all, def(true)), 0);
    assert_eq!(hits(&all, def(false)), 1);
    assert_eq!(hits(&all, init), 1);
}

#[test]
fn copies_per_step() {
    let (two, three) = (["a.rs", "b.rs"], ["a.rs", "b.rs", "c.rs"]);
    assert_eq!(hits_of(19, &three, call), 0);
    assert_eq!(hits_of(20, &three, call), 1);
    assert_eq!(hits_of(39, &two, call), 0);
    assert_eq!(hits_of(40, &two, call), 1);
    assert_eq!(hits_of(40, &["a.rs", "b.rs", "c.rs", "d.rs"], call), 1);
}

#[test]
fn mod_lists_pass() {
    let all = ["a.rs", "b.rs", "c.rs", "d.rs"];
    let list = |i: usize, n: usize| match i % 3 {
        0 => "#[cfg(test)]".to_string(),
        1 => format!("mod a{n};"),
        _ => format!("pub mod b{n};"),
    };
    let inline = |i: usize, n: usize| format!("{}mod a{n} {{}}", ["", "pub "][i % 2]);
    let uses = |i: usize, n: usize| format!("pub use a{n}::{};", ["b", "{b, c}"][i % 2]);
    let beside = |i: usize, n: usize| if i < 11 { list(i, n) } else { uses(i, n) };
    let lists = sources(11, &all, list);
    assert_eq!(count(&lists, None, true), 0);
    assert_eq!(count(&lists, None, false), 1);
    assert_eq!(hits(&all, inline), 1);
    assert_eq!(hits(&all, uses), 1);
    // The copied lines after a list still fail.
    assert_eq!(hits_of(22, &all, beside), 1);
}
