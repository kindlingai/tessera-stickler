//! Rules that read the workspace's crates and what they name.

#[cfg(test)]
mod audit_test;
mod deps;
mod layers;
#[cfg(test)]
mod layers_test;
mod repeats;
#[cfg(test)]
mod repeats_test;
mod suite;
mod unused;
#[cfg(test)]
mod unused_test;
mod workspace;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use stickler_findings::Level;
use syn::Item;

use crate::files::{Source, owner};
use crate::rust::{is_test, is_test_file};
use crate::{LIMITS, Violation};
use unused::exported;

pub use deps::Thin;
pub(crate) use layers::{Allow, Facade};
pub(crate) use repeats::Exprs;

/// Rules in `warn_rules` only advise.
pub fn level(rule: &str, warn: &[String]) -> Level {
    if warn.iter().any(|w| w == rule) {
        Level::Note
    } else {
        Level::Fail
    }
}

/// Crate directories that `tessera-publish` merges, by published crate.
fn merged(pkgs: &[workspace::Pkg]) -> Result<Vec<Vec<String>>, String> {
    let find = |name: &str| pkgs.iter().position(|p| p.name == name);
    let engine = find("tessera-engine").ok_or("publish plan: no tessera-engine package")?;
    let mut seen = BTreeSet::from([engine]);
    let mut todo = vec![engine];
    while let Some(p) = todo.pop() {
        for d in pkgs[p]
            .deps
            .iter()
            .filter(|d| d.kind == workspace::Kind::Normal)
        {
            if let Some(q) = find(&d.name).filter(|q| seen.insert(*q)) {
                todo.push(q);
            }
        }
    }
    let core: Vec<String> = seen
        .into_iter()
        .filter(|&p| !pkgs[p].is_macro)
        .map(|p| pkgs[p].dir.clone())
        .collect();
    let front: Vec<String> = pkgs
        .iter()
        .filter(|p| {
            p.dir.starts_with("frontend/") && p.name != "tessera-command" && p.is_lib && !p.is_macro
        })
        .map(|p| p.dir.clone())
        .collect();
    Ok([core, front].into_iter().filter(|g| g.len() > 1).collect())
}

pub fn check(
    root: &Path,
    dirs: &[String],
    sources: &[Source],
    touched: Option<&BTreeSet<String>>,
    manifests: bool,
    out: &mut Vec<Violation>,
) -> Result<(), String> {
    let pkgs = workspace::load(root)?;
    if manifests {
        layers::check(&pkgs, &LIMITS.layers, &LIMITS.layer_allow, out);
        layers::facade(&pkgs, &LIMITS.facade, out);
        layers::placement(&pkgs, &LIMITS.layers, LIMITS.placement_gap, out);
    }
    deps::check(&pkgs, sources, &LIMITS.layers[0], &LIMITS.thin_edge, out);
    unused::check(dirs, sources, out);
    if LIMITS.publish_groups {
        clashes(dirs, &merged(&pkgs)?, sources, out);
    }
    suite::check(&pkgs, sources, touched, out);
    repeats::check(sources, out);
    repeats::exprs(sources, &LIMITS.repeat_exprs, out);
    Ok(())
}

/// Exported `macro_rules!` names in `items`, with their lines.
fn macros(items: &[Item], out: &mut Vec<(String, usize)>) {
    for item in items {
        match item {
            Item::Macro(m) if exported(&m.attrs) && m.mac.path.is_ident("macro_rules") => {
                if let Some(ident) = &m.ident {
                    out.push((ident.to_string(), ident.span().start().line));
                }
            }
            Item::Mod(m) if !m.attrs.iter().any(is_test) => {
                if let Some((_, inner)) = &m.content {
                    macros(inner, out);
                }
            }
            _ => {}
        }
    }
}

/// `groups` holds the crate directories each published crate merges.
pub(crate) fn clashes(
    dirs: &[String],
    groups: &[Vec<String>],
    sources: &[Source],
    out: &mut Vec<Violation>,
) {
    for group in groups {
        let mut found: BTreeMap<String, Vec<(&str, &str, usize)>> = BTreeMap::new();
        for src in sources.iter().filter(|s| s.path.ends_with(".rs")) {
            let Some(dir) = owner(dirs, &src.path).filter(|d| group.iter().any(|g| g == d)) else {
                continue;
            };
            let rel = &src.path[dir.len()..];
            if !rel.starts_with("src/")
                || rel.starts_with("src/bin/")
                || is_test_file(rel)
                || !src.text.contains("macro_export")
            {
                continue;
            }
            let Some(file) = src.ast() else {
                continue;
            };
            let mut names = Vec::new();
            macros(&file.items, &mut names);
            for (name, line) in names {
                found.entry(name).or_default().push((dir, &src.path, line));
            }
        }
        for (name, places) in &found {
            for &(dir, path, line) in places {
                let Some(&(_, other, at)) = places.iter().find(|p| p.0 != dir) else {
                    continue;
                };
                out.push(Violation {
                    path: path.to_string(),
                    line,
                    rule: "macro-clash",
                    message: format!(
                        "`{name}!` is also exported at {other}:{at}, and `tessera-publish` \
                         merges both crates into one: rename one of them"
                    ),
                });
            }
        }
    }
}
