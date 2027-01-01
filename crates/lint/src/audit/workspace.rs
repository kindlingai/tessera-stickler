//! Workspace crates and their dependencies.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// Which table of a manifest holds a dependency.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Dev,
    Build,
}

impl Kind {
    /// The manifest table, and the verb a message uses.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Kind::Normal => ("[dependencies]", "depends on"),
            Kind::Dev => ("[dev-dependencies]", "dev-depends on"),
            Kind::Build => ("[build-dependencies]", "build-depends on"),
        }
    }

    pub fn section(self) -> &'static str {
        self.names().0
    }

    pub fn verb(self) -> &'static str {
        self.names().1
    }
}

/// A dependency on another workspace crate.
pub struct Dep {
    pub name: String,
    pub kind: Kind,
    /// Features that turn on an optional dependency.
    pub enabled_by: Vec<String>,
}

pub struct Pkg {
    pub name: String,
    /// The crate's directory below the repository, with a trailing `/`.
    pub dir: String,
    pub manifest: String,
    pub deps: Vec<Dep>,
    pub is_lib: bool,
    pub is_macro: bool,
}

impl Pkg {
    pub fn manifest_path(&self) -> String {
        format!("{}Cargo.toml", self.dir)
    }

    /// The manifest line naming `dep` in a `kind` table.
    pub fn dep_line(&self, dep: &str, kind: Kind) -> usize {
        let mut inside = false;
        for (i, line) in self.manifest.lines().enumerate() {
            let t = line.trim();
            if t.starts_with('[') {
                inside = t == kind.section();
            }
            let named = t
                .strip_prefix(dep)
                .is_some_and(|rest| rest.starts_with(['.', ' ', '=']));
            if inside && named {
                return i + 1;
            }
        }
        1
    }
}

#[derive(serde::Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(serde::Deserialize)]
struct Package {
    name: String,
    manifest_path: String,
    dependencies: Vec<Dependency>,
    #[serde(default)]
    features: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    targets: Vec<Target>,
}

#[derive(serde::Deserialize)]
struct Target {
    kind: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
    path: Option<String>,
    rename: Option<String>,
    #[serde(default)]
    optional: bool,
}

impl Package {
    /// Features that turn on `dep`, through other features too.
    fn enabling(&self, dep: &Dependency) -> Vec<String> {
        if !dep.optional {
            return Vec::new();
        }
        let key = dep.rename.as_ref().unwrap_or(&dep.name);
        let names = |item: &str| {
            item.strip_prefix("dep:") == Some(key)
                || item.split_once('/').is_some_and(|(d, _)| d == key)
        };
        let mut on = BTreeSet::new();
        loop {
            let before = on.len();
            for (feature, items) in &self.features {
                if items.iter().any(|i| names(i) || on.contains(i)) {
                    on.insert(feature.clone());
                }
            }
            if on.len() == before {
                return on.into_iter().collect();
            }
        }
    }
}

fn kind(name: Option<&str>) -> Kind {
    match name {
        Some("dev") => Kind::Dev,
        Some("build") => Kind::Build,
        _ => Kind::Normal,
    }
}

/// Parses `cargo metadata --no-deps` output.
pub fn parse(root: &Path, json: &[u8]) -> Result<Vec<Pkg>, String> {
    let meta: Metadata = serde_json::from_slice(json).map_err(|e| format!("metadata: {e}"))?;
    let mut out = Vec::new();
    for p in meta.packages {
        let manifest = Path::new(&p.manifest_path);
        let dir = manifest.parent().and_then(|d| d.strip_prefix(root).ok());
        let Some(dir) = dir else {
            continue;
        };
        let mut dir = dir.to_string_lossy().into_owned();
        if !dir.is_empty() {
            dir.push('/');
        }
        let text = std::fs::read_to_string(manifest).unwrap_or_default();
        let deps = p
            .dependencies
            .iter()
            .filter(|d| d.path.is_some())
            .map(|d| Dep {
                name: d.name.clone(),
                kind: kind(d.kind.as_deref()),
                enabled_by: p.enabling(d),
            })
            .collect();
        let has = |want: &str| p.targets.iter().any(|t| t.kind.iter().any(|k| k == want));
        out.push(Pkg {
            name: p.name,
            dir,
            manifest: text,
            deps,
            is_lib: has("lib"),
            is_macro: has("proc-macro"),
        });
    }
    Ok(out)
}

pub fn load(root: &Path, workspace: &str) -> Result<Vec<Pkg>, String> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let dir = if workspace.is_empty() {
        root.clone()
    } else {
        root.join(workspace)
    };
    let out = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(&dir)
        .output()
        .map_err(|e| format!("cargo metadata in {}: {e}", dir.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("cargo metadata failed: {}", err.trim()));
    }
    parse(&root, &out.stdout)
}
