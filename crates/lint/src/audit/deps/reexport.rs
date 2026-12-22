//! Re-exports of other crates that no other crate uses.

use std::collections::BTreeSet;

use syn::{Item, UseTree, Visibility};

use super::File;
use crate::Violation;
use crate::audit::unused::{is_target, leaves};
use crate::audit::workspace::Pkg;
use crate::rust::{attrs_of, is_test};

/// The first segment of a `use` tree.
fn root(tree: &UseTree) -> Option<String> {
    match tree {
        UseTree::Path(p) => Some(p.ident.to_string()),
        _ => None,
    }
}

/// A `pub use` name of another crate, and its module.
pub(crate) struct Export {
    name: String,
    line: usize,
    module: Vec<String>,
}

/// The module path of a file in a crate.
fn module_of(rel: &str) -> Vec<String> {
    let path = rel.strip_prefix("src/").unwrap_or(rel);
    let path = path.strip_suffix(".rs").unwrap_or(path);
    let mut segs: Vec<String> = path.split('/').map(String::from).collect();
    if segs.last().is_some_and(|s| s == "mod" || s == "lib") {
        segs.pop();
    }
    segs
}

/// The `pub use` lines of other `crates`, inside module `at`.
fn reexports(
    items: &[Item],
    crates: &BTreeSet<String>,
    own: &str,
    at: &[String],
    out: &mut Vec<Export>,
) {
    for item in items {
        if attrs_of(item).iter().any(is_test) {
            continue;
        }
        match item {
            Item::Use(u) if matches!(u.vis, Visibility::Public(_)) => {
                if root(&u.tree).is_some_and(|r| r != own && crates.contains(&r)) {
                    let mut found = Vec::new();
                    leaves(&u.tree, &mut found);
                    for i in found {
                        out.push(Export {
                            name: i.to_string(),
                            line: i.span().start().line,
                            module: at.to_vec(),
                        });
                    }
                }
            }
            Item::Mod(m) if m.ident != "testing" => {
                if let Some((_, inner)) = &m.content {
                    let mut path = at.to_vec();
                    path.push(m.ident.to_string());
                    reexports(inner, crates, own, &path, out);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn collect(
    items: &[Item],
    crates: &BTreeSet<String>,
    own: &str,
    rel: &str,
) -> Vec<Export> {
    let mut found = Vec::new();
    reexports(items, crates, own, &module_of(rel), &mut found);
    found
}

/// Names reached through `me`, and the modules globs reach.
#[derive(Default)]
struct Reach<'a> {
    names: BTreeSet<&'a str>,
    globs: BTreeSet<&'a [String]>,
}

impl Reach<'_> {
    fn has(&self, e: &Export) -> bool {
        self.names.contains(e.name.as_str()) || self.globs.contains(e.module.as_slice())
    }
}

fn reached<'a>(files: &'a [File], me: &Pkg) -> Reach<'a> {
    let ident = me.name.replace('-', "_");
    let mut found = Reach::default();
    for f in files {
        let outside = f.pkg.name != me.name || is_target(f.rel);
        let via = if outside { ident.as_str() } else { "$crate" };
        for n in f
            .code
            .iter()
            .chain(&f.testing)
            .chain(&f.test)
            .filter(|n| n.segs[0] == via)
        {
            let mut segs = &n.segs[1..];
            if let Some((last, module)) = segs.split_last()
                && last == "*"
            {
                found.globs.insert(module);
                segs = module;
            }
            found.names.extend(segs.iter().map(String::as_str));
        }
    }
    found
}

pub fn check(
    pkgs: &[Pkg],
    files: &[File],
    external: &mut dyn FnMut(&str, &str) -> bool,
    out: &mut Vec<Violation>,
) {
    for p in pkgs {
        let used = reached(files, p);
        for f in files
            .iter()
            .filter(|f| f.pkg.name == p.name && !f.code.is_empty() && !is_target(f.rel))
        {
            for Export { name, line, .. } in f
                .exports
                .iter()
                .filter(|e| !external(&f.src.path, &e.name) && !used.has(e))
            {
                out.push(Violation {
                    path: f.src.path.clone(),
                    line: *line,
                    rule: "reexport",
                    message: format!(
                        "`{name}` is re-exported but no other crate names it through `{}`: make it private or remove it",
                        p.name
                    ),
                });
            }
        }
    }
}
