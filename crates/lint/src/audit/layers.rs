//! Crates depend on their own layer or lower.

use super::workspace::{Kind, Pkg};
use crate::Violation;

/// An upward dependency that stays, and why.
#[derive(serde::Deserialize)]
pub struct Allow {
    pub from: String,
    pub to: String,
    pub reason: String,
}

/// Index of the layer with the longest prefix holding `dir`.
fn layer_of(layers: &[Vec<String>], dir: &str) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for (i, prefixes) in layers.iter().enumerate() {
        for p in prefixes {
            if dir.starts_with(p.as_str()) && best.is_none_or(|(_, len)| p.len() > len) {
                best = Some((i, p.len()));
            }
        }
    }
    best.map(|(i, _)| i)
}

pub fn check(pkgs: &[Pkg], layers: &[Vec<String>], allow: &[Allow], out: &mut Vec<Violation>) {
    if layers.is_empty() {
        return;
    }
    let mut used = vec![false; allow.len()];
    for p in pkgs {
        let Some(mine) = layer_of(layers, &p.dir) else {
            let message = format!("{} is in no layer: add its directory to `layers`", p.dir);
            out.push(Violation {
                path: p.manifest_path(),
                line: 1,
                rule: "layers",
                message,
            });
            continue;
        };
        for d in &p.deps {
            let Some(dep) = pkgs.iter().find(|q| q.name == d.name) else {
                continue;
            };
            if layer_of(layers, &dep.dir).is_none_or(|theirs| theirs <= mine) {
                continue;
            }
            if let Some(i) = allow
                .iter()
                .position(|a| a.from == p.name && a.to == d.name)
            {
                used[i] = true;
                continue;
            }
            let message = format!(
                "`{}` ({}) {} `{}` ({}), which is in a higher layer",
                p.name,
                p.dir,
                d.kind.verb(),
                dep.name,
                dep.dir
            );
            out.push(Violation {
                path: p.manifest_path(),
                line: p.dep_line(&d.name, d.kind),
                rule: "layers",
                message,
            });
        }
    }
    for (a, used) in allow.iter().zip(used) {
        let message = if !used {
            format!("`{}` to `{}` is no longer upward: remove it", a.from, a.to)
        } else if a.reason.trim().is_empty() {
            format!("`{}` to `{}` needs a reason", a.from, a.to)
        } else {
            continue;
        };
        out.push(Violation {
            path: "lint.toml".into(),
            line: 1,
            rule: "layers",
            message,
        });
    }
}

/// Crates in `dir` may depend on `crates` and each other.
#[derive(serde::Deserialize)]
pub(crate) struct Facade {
    pub dir: String,
    pub crates: Vec<String>,
}

/// Normal dependencies of facade crates, dev-dependencies excepted.
pub(crate) fn facade(pkgs: &[Pkg], rule: &Facade, out: &mut Vec<Violation>) {
    for p in pkgs.iter().filter(|p| p.dir.starts_with(&rule.dir)) {
        for d in p.deps.iter().filter(|d| d.kind != Kind::Dev) {
            let inside = pkgs
                .iter()
                .any(|q| q.name == d.name && q.dir.starts_with(&rule.dir));
            if inside || rule.crates.contains(&d.name) {
                continue;
            }
            let message = format!(
                "`{}` {} `{}`: crates in {} may name only {} and each other",
                p.name,
                d.kind.verb(),
                d.name,
                rule.dir,
                rule.crates.join(", ")
            );
            out.push(Violation {
                path: p.manifest_path(),
                line: p.dep_line(&d.name, d.kind),
                rule: "facade",
                message,
            });
        }
    }
}

/// Crates whose dependencies sit `gap` or more layers below.
pub(crate) fn placement(
    pkgs: &[Pkg],
    layers: &[Vec<String>],
    gap: usize,
    out: &mut Vec<Violation>,
) {
    if layers.is_empty() || gap == 0 {
        return;
    }
    for p in pkgs {
        let Some(mine) = layer_of(layers, &p.dir) else {
            continue;
        };
        let used = pkgs.iter().flat_map(|q| &q.deps).any(|d| d.name == p.name);
        if !used {
            continue;
        }
        let has_normal = p
            .deps
            .iter()
            .filter(|d| d.kind == Kind::Normal)
            .filter_map(|d| pkgs.iter().find(|q| q.name == d.name))
            .any(|q| !q.is_macro);
        if !has_normal {
            continue;
        }
        let dirs = p
            .deps
            .iter()
            .filter(|d| d.kind != Kind::Build)
            .filter_map(|d| pkgs.iter().find(|q| q.name == d.name))
            .filter(|q| !q.is_macro);
        let Some(top) = dirs.filter_map(|q| layer_of(layers, &q.dir)).max() else {
            continue;
        };
        if top + gap > mine {
            continue;
        }
        let message = format!(
            "`{}` sits {} layers above its highest dependency: move it lower",
            p.name,
            mine - top
        );
        out.push(Violation {
            path: p.manifest_path(),
            line: 1,
            rule: "placement",
            message,
        });
    }
}
