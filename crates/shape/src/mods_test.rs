use crate::mod_items;

/// `+` marks each line the exception covers.
const CASES: &str = r#"
+ mod a;
+ pub(in crate::x) mod r#b; // why
- /// Docs.
+ #[cfg(any(
+     test,
+ ))]
- // Note.
+ #[path = "c.rs"]
+ pub(super) mod c;
- #[cfg(test)]
- mod d {
+     pub(crate) mod e;
- }
- #[cfg(test)]
- pub use a::f;
- wrap! {
-     mod g;
- }
- const H: &str = "
- mod h;
- ";
- mod i; fn j() {}
"#;

#[test]
fn flags_only_declarations() {
    let cases: Vec<&str> = CASES.trim().lines().collect();
    let text: Vec<&str> = cases.iter().map(|l| &l[2..]).collect();
    let want: Vec<bool> = cases.iter().map(|l| l.starts_with('+')).collect();
    assert_eq!(mod_items("a.rs", &text.join("\n")), want);
    assert!(!mod_items("a.cu", &text.join("\n")).contains(&true));
}
