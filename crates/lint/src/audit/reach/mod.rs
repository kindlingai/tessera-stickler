//! Crates that may not reach another through their dependencies.

#[cfg(test)]
mod reach_test;

use std::collections::{BTreeMap, VecDeque};

use super::workspace::{Dep, Kind, Pkg};
use crate::Violation;

/// Crates in `dir` outside `allow` may not reach `target`.
#[derive(serde::Deserialize)]
pub(crate) struct Reach {
    pub dir: String,
    pub target: String,
    /// Features that add dependencies for tests alone.
    #[serde(default)]
    pub test_features: Vec<String>,
    #[serde(default)]
    pub allow: Vec<Except>,
}

/// A crate that may reach the target, and why.
#[derive(serde::Deserialize)]
pub(crate) struct Except {
    pub from: String,
    pub reason: String,
}

impl Reach {
    /// Whether builds outside tests can use `dep`.
    fn follows(&self, dep: &Dep) -> bool {
        let optional = !dep.enabled_by.is_empty();
        let tests = dep
            .enabled_by
            .iter()
            .all(|f| self.test_features.contains(f));
        dep.kind != Kind::Dev && !(optional && tests)
    }

    /// The shortest dependency path from `from` to the target.
    fn path<'a>(&self, pkgs: &BTreeMap<&str, &'a Pkg>, from: &'a Pkg) -> Option<Vec<&'a Dep>> {
        let mut came: BTreeMap<&str, (&str, &Dep)> = BTreeMap::new();
        let mut todo = VecDeque::from([from]);
        while let Some(p) = todo.pop_front() {
            for d in p.deps.iter().filter(|d| self.follows(d)) {
                if d.name == from.name || came.contains_key(d.name.as_str()) {
                    continue;
                }
                came.insert(&d.name, (&p.name, d));
                if d.name == self.target {
                    return Some(walk(&came, &from.name, &d.name));
                }
                if let Some(next) = pkgs.get(d.name.as_str()) {
                    todo.push_back(next);
                }
            }
        }
        None
    }
}

/// The dependencies `came` records between `from` and `to`, in order.
fn walk<'a>(came: &BTreeMap<&str, (&'a str, &'a Dep)>, from: &str, to: &str) -> Vec<&'a Dep> {
    let mut out = Vec::new();
    let mut at = to;
    while at != from {
        let (parent, dep) = came[at];
        out.push(dep);
        at = parent;
    }
    out.reverse();
    out
}

pub(crate) fn check(pkgs: &[Pkg], rules: &[Reach], out: &mut Vec<Violation>) {
    let by_name: BTreeMap<&str, &Pkg> = pkgs.iter().map(|p| (p.name.as_str(), p)).collect();
    for rule in rules {
        let mut config = |message| {
            out.push(Violation {
                path: "lint.toml".into(),
                line: 1,
                rule: "reach",
                message,
            });
        };
        if !by_name.contains_key(rule.target.as_str()) {
            config(format!("`{}` is not a workspace crate", rule.target));
            continue;
        }
        let inside = |p: &&Pkg| p.dir.starts_with(&rule.dir) && p.name != rule.target;
        let found: BTreeMap<&str, Vec<&Dep>> = pkgs
            .iter()
            .filter(inside)
            .filter_map(|p| Some((p.name.as_str(), rule.path(&by_name, p)?)))
            .collect();
        for a in &rule.allow {
            if !found.contains_key(a.from.as_str()) {
                config(format!(
                    "`{}` does not reach `{}`: remove it",
                    a.from, rule.target
                ));
            } else if a.reason.trim().is_empty() {
                config(format!("`{}` to `{}` needs a reason", a.from, rule.target));
            }
        }
        for (name, path) in found {
            if rule.allow.iter().any(|a| a.from == name) {
                continue;
            }
            let p = by_name[name];
            let names: Vec<String> = path.iter().map(|d| format!("`{}`", d.name)).collect();
            out.push(Violation {
                path: p.manifest_path(),
                line: p.dep_line(&path[0].name, path[0].kind),
                rule: "reach",
                message: format!(
                    "`{name}` reaches {}: crates in {} may not depend on `{}`",
                    names.join(", then "),
                    rule.dir,
                    rule.target
                ),
            });
        }
    }
}
