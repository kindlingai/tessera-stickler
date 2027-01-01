use std::path::Path;

use super::super::workspace::{Dep, Kind, Pkg, parse};
use super::{Except, Reach, check};

fn dep(name: &str, kind: Kind, enabled_by: &[&str]) -> Dep {
    Dep {
        name: name.into(),
        kind,
        enabled_by: enabled_by.iter().map(|f| (*f).into()).collect(),
    }
}

fn pkg(name: &str, dir: &str, deps: Vec<Dep>) -> Pkg {
    Pkg {
        name: name.into(),
        dir: format!("{dir}/{name}/"),
        manifest: String::new(),
        deps,
        is_lib: true,
        is_macro: false,
    }
}

/// Crates in `k/` with paths to `gpu`.
fn graph() -> Vec<Pkg> {
    let to = |name| vec![dep(name, Kind::Normal, &[])];
    vec![
        pkg("gpu", "g", vec![]),
        pkg("run", "g", to("gpu")),
        pkg("direct", "k", to("gpu")),
        pkg("build", "k", vec![dep("gpu", Kind::Build, &[])]),
        pkg("far", "k", to("run")),
        pkg("tests", "k", vec![dep("gpu", Kind::Dev, &[])]),
        pkg("helper", "k", vec![dep("gpu", Kind::Normal, &["testutil"])]),
        pkg(
            "gated",
            "k",
            vec![dep("gpu", Kind::Normal, &["cuda", "testutil"])],
        ),
    ]
}

/// Paths and messages for `target`, with `allowed` crates excepted.
fn run(target: &str, allowed: &[(&str, &str)]) -> Vec<(String, String)> {
    let except = |(from, reason): &(&str, &str)| Except {
        from: (*from).into(),
        reason: (*reason).into(),
    };
    let rule = Reach {
        dir: "k/".into(),
        target: target.into(),
        test_features: vec!["testutil".into()],
        allow: allowed.iter().map(except).collect(),
    };
    let mut out = Vec::new();
    check(&graph(), &[rule], &mut out);
    out.into_iter().map(|v| (v.path, v.message)).collect()
}

#[test]
fn finds_every_path() {
    let found = run("gpu", &[("direct", "runs kernels")]);
    let paths: Vec<&str> = found.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        paths,
        [
            "k/build/Cargo.toml",
            "k/far/Cargo.toml",
            "k/gated/Cargo.toml"
        ]
    );
    assert!(found[1].1.contains("`run`, then `gpu`"), "{}", found[1].1);
}

#[test]
fn stale_config_fails() {
    let config = |target, allowed: &[(&str, &str)]| {
        let found = run(target, allowed);
        found.into_iter().filter(|(p, _)| p == "lint.toml").count()
    };
    assert_eq!(config("gone", &[]), 1);
    assert_eq!(config("gpu", &[("helper", "old")]), 1);
    assert_eq!(config("gpu", &[("direct", " ")]), 1);
    assert_eq!(config("gpu", &[("direct", "runs kernels")]), 0);
}

#[test]
fn reads_enabling_features() {
    let json = br#"{"packages": [{
        "name": "k", "manifest_path": "/r/k/Cargo.toml",
        "features": {"default": ["full"], "full": ["testutil"], "testutil": ["dep:gpu"], "weak": ["gpu?/x"], "other": []},
        "dependencies": [
            {"name": "gpu", "path": "/r/gpu", "optional": true},
            {"name": "mem", "path": "/r/mem", "optional": false}
        ]}]}"#;
    let pkgs = parse(Path::new("/r"), json).unwrap();
    assert_eq!(pkgs[0].deps[0].enabled_by, ["default", "full", "testutil"]);
    assert!(pkgs[0].deps[1].enabled_by.is_empty());
}
