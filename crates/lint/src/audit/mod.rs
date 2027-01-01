//! Rules that read the workspace's crates and what they name.

#[cfg(test)]
mod audit_test;
mod deps;
mod layers;
#[cfg(test)]
mod layers_test;
mod reach;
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

use crate::files::{Parsed, owner};
use crate::rust::{is_test, is_test_file};
use crate::{LIMITS, Violation};
use unused::exported;

pub use deps::Thin;
pub(crate) use layers::{Allow, Facade};
pub(crate) use reach::Reach;
pub(crate) use repeats::Exprs;

#[derive(serde::Deserialize)]
pub(crate) struct External {
    item: String,
    reason: String,
}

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

pub(crate) fn load(root: &Path) -> Result<Vec<workspace::Pkg>, String> {
    workspace::load(root, &LIMITS.workspace)
}

type ClashMap<'a> = BTreeMap<String, Vec<(&'a str, &'a str, usize)>>;

pub(crate) struct Clashes<'a> {
    groups: Vec<Vec<String>>,
    found: Vec<ClashMap<'a>>,
}

impl<'a> Clashes<'a> {
    pub(crate) fn new(groups: Vec<Vec<String>>) -> Self {
        let found = vec![BTreeMap::new(); groups.len()];
        Self { groups, found }
    }

    pub(crate) fn visit(&mut self, dirs: &'a [String], parsed: &Parsed<'a>) {
        let src = parsed.src;
        if self.groups.is_empty()
            || !src.path.ends_with(".rs")
            || !src.text.contains("macro_export")
        {
            return;
        }
        let Some(dir) = owner(dirs, &src.path) else {
            return;
        };
        let rel = &src.path[dir.len()..];
        if !rel.starts_with("src/") || rel.starts_with("src/bin/") || is_test_file(rel) {
            return;
        }
        let mut names = None;
        for (group, found) in self.groups.iter().zip(&mut self.found) {
            if !group.iter().any(|g| g == dir) {
                continue;
            }
            let list = names.get_or_insert_with(|| {
                let mut out = Vec::new();
                if let Some(file) = parsed.ast() {
                    macros(&file.items, &mut out);
                }
                out
            });
            for (name, line) in list.iter() {
                found
                    .entry(name.clone())
                    .or_default()
                    .push((dir, &src.path, *line));
            }
        }
    }

    pub(crate) fn finish(self, out: &mut Vec<Violation>) {
        for found in &self.found {
            for (name, places) in found {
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
}

pub(crate) struct Pass<'a> {
    dirs: &'a [String],
    pkgs: &'a [workspace::Pkg],
    manifests: bool,
    deps: deps::Collector<'a>,
    unused: unused::Collector<'a>,
    clashes: Clashes<'a>,
    suite: suite::Collector<'a>,
    repeats: repeats::Collector,
}

impl<'a> Pass<'a> {
    pub(crate) fn new(
        dirs: &'a [String],
        pkgs: &'a [workspace::Pkg],
        touched: Option<&BTreeSet<String>>,
        manifests: bool,
    ) -> Result<Self, String> {
        let groups = if LIMITS.publish_groups {
            merged(pkgs)?
        } else {
            Vec::new()
        };
        Ok(Self {
            dirs,
            pkgs,
            manifests,
            deps: deps::Collector::new(pkgs),
            unused: unused::Collector::default(),
            clashes: Clashes::new(groups),
            suite: suite::Collector::new(pkgs, touched),
            repeats: repeats::Collector::default(),
        })
    }

    pub(crate) fn visit(&mut self, parsed: &Parsed<'a>) {
        self.deps.visit(parsed);
        self.unused.visit(self.dirs, parsed);
        self.clashes.visit(self.dirs, parsed);
        self.suite.visit(parsed);
        self.repeats.visit(parsed, LIMITS.repeat_exprs.as_ref());
    }

    pub(crate) fn finish(self, out: &mut Vec<Violation>) {
        if self.manifests {
            layers::check(self.pkgs, &LIMITS.layers, &LIMITS.layer_allow, out);
            if let Some(facade) = &LIMITS.facade {
                layers::facade(self.pkgs, facade, out);
            }
            layers::placement(self.pkgs, &LIMITS.layers, LIMITS.placement_gap, out);
            reach::check(self.pkgs, &LIMITS.reach, out);
        }
        let base = LIMITS.layers.first().map_or(&[][..], Vec::as_slice);
        let api = &LIMITS.external_api;
        let mut matched = BTreeSet::new();
        let mut external = |path: &str, name: &str| {
            let Some(entry) = api
                .iter()
                .find(|e| e.item.rsplit_once("::") == Some((path, name)))
            else {
                return false;
            };
            matched.insert(&entry.item);
            true
        };
        self.deps
            .finish(base, LIMITS.thin_edge.as_ref(), &mut external, out);
        self.unused.finish(&mut external, out);
        for entry in api {
            let item = &entry.item;
            let message = if !matched.contains(item) {
                format!("`{item}` names nothing the rules read")
            } else if entry.reason.trim().is_empty() {
                format!("`{item}` needs a reason")
            } else {
                continue;
            };
            out.push(Violation {
                path: "lint.toml".into(),
                line: 1,
                rule: "external-api",
                message,
            });
        }
        self.clashes.finish(out);
        self.suite.finish(out);
        self.repeats.finish(LIMITS.repeat_exprs.as_ref(), out);
    }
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
