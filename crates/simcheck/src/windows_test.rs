use crate::windows::{cut, overlap};
use stickler_shape::shape;

const SPACING: usize = 7;

#[test]
fn windows_follow_content() {
    let renamed = shape("let k = m.function(name)?;");
    assert_eq!(shape("let kernel = module.function(entry)?;"), renamed);
    let src = include_str!("fetch.rs");
    let before = cut("a.rs", src, 20, SPACING, true);
    let moved = format!("// moved\nfn x() {{}}\n\n{src}");
    let after: Vec<String> = cut("a.rs", &moved, 20, SPACING, true)
        .into_iter()
        .map(|w| w.text)
        .collect();
    // Inserted lines move anchors only within their own run.
    for w in before.iter().filter(|w| w.line > 2 * SPACING) {
        assert!(after.contains(&w.text), "window at line {} moved", w.line);
    }
    assert_eq!(before[0].line, 1);
    assert!(overlap(&before[0], &before[1], 20));
    assert!(cut("a.rs", &"}\n".repeat(40), 20, SPACING, true).is_empty());
}

#[test]
fn mod_lists_skipped() {
    let count = |t: &str, skip| cut("a.rs", &t.repeat(14), 20, SPACING, skip).len();
    let list = "#[cfg(test)]\nmod a;\npub mod b;\n";
    assert!(count(list, true) == 0 && count(list, false) > 0);
    assert!(count("mod a {\nfn b() {}\n}\n", true) > 0);
    assert!(count("pub use a::b;\npub use a::{b, c};\n", true) > 0);
}
