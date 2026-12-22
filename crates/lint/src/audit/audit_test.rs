use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use super::{Clashes, level, workspace};
use crate::files::{Parsed, Source};
use stickler_findings::Level;

#[test]
fn listed_rules_advise() {
    let warn = ["unused-pub".to_string()];
    assert!(level("unused-pub", &warn) == Level::Note);
    assert!(level("file-lines", &warn) == Level::Fail);
}

fn src(path: &str, text: &str) -> Source {
    Source::new(path, text)
}

#[test]
fn merged_crates_clash() {
    let mac = "#[macro_export]\nmacro_rules! registry { () => {} }\n";
    let other = "#[macro_export]\nmacro_rules! other { () => {} }\n";
    let sources = [
        src("a/src/lib.rs", mac),
        src("b/src/form.rs", &format!("mod inner {{\n{mac}}}\n")),
        src("c/src/lib.rs", mac),
        src("b/src/lib.rs", other),
    ];
    let dirs = ["a/", "b/", "c/"].map(String::from);
    let groups = [vec!["a/".into(), "b/".into()]];
    let mut out = Vec::new();
    let mut collector = Clashes::new(groups.to_vec());
    for src in &sources {
        collector.visit(&dirs, &Parsed::new(src));
    }
    collector.finish(&mut out);
    let found: Vec<_> = out.iter().map(|v| (v.path.as_str(), v.line)).collect();
    assert_eq!(found, [("a/src/lib.rs", 2), ("b/src/form.rs", 3)]);
    assert!(out[0].message.contains("b/src/form.rs:3"));
}

const MINIMAL: &str = "max_comment_words = 10\n\
max_description_words = 12\n\
max_name_segments = 3\n\
max_family_segments = 4\n\
max_file_lines = 1000\n\
max_crate_files_base = 25\n\
max_crate_files_addl_module = 3\n\
max_crate_lines = 15000\n\
max_test_percent = 1\n\
max_module_test_percent = 25\n";

fn temp_repo(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/scratch"))
        .join(format!("{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let at = dir.join(rel);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }
    let ok = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(ok.success());
    dir
}

fn run_lint(dir: &Path) -> (bool, String) {
    let exe = std::env::current_exe().unwrap();
    let out = Command::new(exe)
        .args([
            "--exact",
            "audit::audit_test::lint_cwd",
            "--ignored",
            "--nocapture",
        ])
        .current_dir(dir)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

#[test]
#[ignore]
fn lint_cwd() {
    if crate::main(&[]) != ExitCode::SUCCESS {
        std::process::exit(1);
    }
}

#[test]
fn minimal_config_lints() {
    let pkg = "[package]\nname = \"solo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n";
    let files = [
        ("lint.toml", MINIMAL),
        ("Cargo.toml", pkg),
        ("src/lib.rs", "/// Short note.\nfn work() {}\n"),
    ];
    let dir = temp_repo("minimal", &files);
    let (ok, text) = run_lint(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert!(ok, "{text}");
    let limits: crate::Limits = toml::from_str(MINIMAL).unwrap();
    assert!(limits.skip_mod_items);
}

#[test]
fn nested_workspace_paths() {
    let ws = "[workspace]\nmembers = [\"a\"]\n";
    let pkg = "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
    let cfg = format!("{MINIMAL}workspace = \"rust/\"\n");
    let bad = "// One two three four five six seven eight nine ten eleven.\nfn work() {}\n";
    let files = [
        ("lint.toml", cfg.as_str()),
        ("rust/Cargo.toml", ws),
        ("rust/a/Cargo.toml", pkg),
        ("rust/a/src/lib.rs", bad),
    ];
    let dir = temp_repo("nested", &files);
    let pkgs = workspace::load(&dir, "rust/").unwrap();
    assert_eq!(pkgs.len(), 1);
    assert_eq!(pkgs[0].manifest_path(), "rust/a/Cargo.toml");
    let (ok, text) = run_lint(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert!(
        !ok && text.contains("rust/a/src/lib.rs:1: comment-words:"),
        "{text}"
    );
}

fn external_repo() -> PathBuf {
    let cfg = format!(
        "{MINIMAL}external_api = [
        {{ item = 'a/src/lib.rs::run', reason = 'client' }},
        {{ item = 'a/src/lib.rs::N', reason = 'client' }},
        {{ item = 'a/src/lib.rs::Data', reason = 'client' }},
        {{ item = 'a/src/lib.rs::Alias', reason = 'client' }},
        {{ item = 'a/src/lib.rs::Empty', reason = ' ' }},
        {{ item = 'a/src/lib.rs::Gone', reason = 'client' }},
    ]"
    );
    let lib = "pub fn run() {}\npub const N: usize = 1;\npub struct Data;\n\
               pub use b::{One as Alias, Two};\npub struct Empty;\nmod other;\n";
    let files = [
        ("lint.toml", cfg.as_str()),
        ("Cargo.toml", "[workspace]\nmembers = ['a', 'b']\n"),
        ("a/Cargo.toml", "[package]\nname='a'\nversion='0.1.0'\n"),
        ("b/Cargo.toml", "[package]\nname='b'\nversion='0.1.0'\n"),
        ("a/src/lib.rs", lib),
        ("a/src/other.rs", "pub fn run() {}\n"),
        ("b/src/lib.rs", "pub struct One;\npub struct Two;\n"),
    ];
    temp_repo("external", &files)
}

#[test]
fn external_api() {
    let dir = external_repo();
    let (_, text) = run_lint(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert!(text.contains("other.rs:1: unused-pub: fn `run`"), "{text}");
    assert!(!text.contains("lib.rs:1: unused-pub: fn `run`"));
    assert!(text.contains("reexport: `Two`"), "{text}");
    assert_eq!(text.matches("reexport: ").count(), 1);
    assert_eq!(text.matches("unused-pub: ").count(), 1, "{text}");
    assert!(text.contains("Empty` needs a reason"));
    assert!(text.contains("Gone` names nothing"));
}
