//! Lines that declare a module held in another file.

use proc_macro2::{LineColumn, Span};
use syn::spanned::Spanned;
use syn::visit::Visit;

struct Mods<'a> {
    lines: Vec<&'a str>,
    found: Vec<bool>,
}

impl<'a> Mods<'a> {
    /// The text before and after `at` on its line.
    fn split(&self, at: LineColumn) -> (&'a str, &'a str) {
        let line = self.lines[at.line - 1];
        let byte = line.char_indices().nth(at.column).map(|(i, _)| i);
        line.split_at(byte.unwrap_or(line.len()))
    }
}

impl<'ast> Visit<'ast> for Mods<'_> {
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        if m.content.is_some() {
            return syn::visit::visit_item_mod(self, m);
        }
        let before = self.split(m.span().start()).0.trim();
        let after = self.split(m.span().end()).1.trim();
        // Other code on the line keeps it in the checks.
        if !before.is_empty() || !(after.is_empty() || after.starts_with("//")) {
            return;
        }
        let mut bare = m.clone();
        bare.attrs.clear();
        // syn also reads doc comments as attributes.
        let attrs = m.attrs.iter().map(Spanned::span);
        let written = attrs.filter(|s| self.split(s.start()).1.starts_with('#'));
        let spans: Vec<Span> = written.chain([bare.span()]).collect();
        for s in spans {
            self.found[s.start().line - 1..s.end().line].fill(true);
        }
    }
}

/// Flags the lines of each `mod x;` and its attributes.
pub fn mod_items(path: &str, text: &str) -> Vec<bool> {
    let lines: Vec<&str> = text.lines().collect();
    let found = vec![false; lines.len()];
    let maybe = |l: &&str| l.contains("mod ") && l.contains(';');
    if !path.ends_with(".rs") || !lines.iter().any(maybe) {
        return found;
    }
    // Every line counts when a file does not parse.
    let Ok(file) = syn::parse_file(text) else {
        return found;
    };
    let mut mods = Mods { lines, found };
    mods.visit_file(&file);
    mods.found
}
