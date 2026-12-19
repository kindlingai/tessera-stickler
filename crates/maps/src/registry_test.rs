use std::fs;
use std::path::Path;
use std::process::Command;

use crate::code::Repo;
use crate::registry::reaches;

const FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[workspace]\nmembers = [\"core\", \"mid\", \"front\", \"user\"]\n",
    ),
    ("core/Cargo.toml", "[package]\nname = \"core-reg\"\n"),
    (
        "core/src/lib.rs",
        "#[macro_export]\nmacro_rules! adopt { () => {} }\n",
    ),
    ("mid/Cargo.toml", "[package]\nname = \"mid-reg\"\n"),
    ("mid/src/lib.rs", "pub use core_reg as reg;\n"),
    ("front/Cargo.toml", "[package]\nname = \"front-reg\"\n"),
    ("front/src/lib.rs", "pub use mid_reg::reg::*;\nadopt!();\n"),
    ("user/Cargo.toml", "[package]\nname = \"user\"\n"),
    ("user/src/lib.rs", "front_reg::adopt!();\n"),
    ("user/src/other.rs", "adopt!();\n"),
];

fn write(root: &Path) {
    let _ = fs::remove_dir_all(root);
    for (path, text) in FILES {
        let at = root.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status();
    assert!(git.unwrap().success());
}

#[test]
fn follows_macro_reexports() {
    let root = &Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/reexports"
    ));
    write(root);
    let repo = Repo::open(root).unwrap();
    // A crate alias, then a glob.
    assert!(reaches(&repo, "user/src/lib.rs", "core_reg", "adopt", true));
    assert!(!reaches(
        &repo,
        "user/src/other.rs",
        "core_reg",
        "adopt",
        true
    ));
    assert!(!reaches(
        &repo,
        "user/src/lib.rs",
        "core_reg",
        "scatter",
        true
    ));
    assert!(!reaches(
        &repo,
        "user/src/lib.rs",
        "core_reg",
        "adopt",
        false
    ));
}

#[test]
fn empty_config_defaults() {
    let limits: crate::Limits = toml::from_str("").unwrap();
    assert!(limits.maps_dir.is_empty());
    assert!(limits.map_leads.is_empty());
    assert!(limits.map_verbs.is_empty());
}
