use crate::diff::Hunk;
use crate::rules::Rule;
use crate::{Checker, Config, exe_path, paths, resolve};
use fancy_regex::Regex;

/// Each of a rule's examples, and whether it should hit.
fn cases(rule: &Rule) -> Vec<(String, bool)> {
    let split = Regex::new(r"(?m)^---[ \t]*$").expect("valid");
    let read = |name: &str| std::fs::read_to_string(rule.dir.join(name)).unwrap_or_default();
    let blocks = |text: String| -> Vec<String> {
        let parts = split.split(&text).filter_map(Result::ok);
        parts
            .map(|b| b.trim_matches('\n').to_string())
            .filter(|b| !b.trim().is_empty())
            .collect()
    };
    let mut out: Vec<(String, bool)> = blocks(read("bad.txt"))
        .into_iter()
        .map(|b| (b, true))
        .collect();
    out.extend(blocks(read("good.txt")).into_iter().map(|b| (b, false)));
    out
}

/// Bad examples hit their rule. Good examples do not.
#[test]
fn examples_match() {
    let Some(dir) = tessera_testkit::reference("spacy") else {
        eprintln!("no spacy reference here: skipped");
        return;
    };
    let mut checker = Checker::new(&dir).unwrap();
    let mut wrong = Vec::new();
    for rule in &std::mem::take(&mut checker.rules) {
        for (text, bad) in cases(rule) {
            let found = checker.hunk(Hunk::file("example.txt", &text)).unwrap();
            if found.iter().any(|f| f.hit.rule == rule.id) != bad {
                wrong.push(format!(
                    "{} {}: {}",
                    rule.id,
                    if bad { "missed" } else { "flagged" },
                    text
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn rules_load() {
    let (root, paths) = paths().unwrap();
    let exe = exe_path();
    let dir = resolve(&root, paths.rules.as_deref(), exe.as_deref(), "rules");
    let rules = crate::rules::load(&dir).unwrap();
    let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "agent-passive",
            "banned-word",
            "chained-clause",
            "colon-headline",
            "echo-clause",
            "em-dash",
            "empathy-opener",
            "end-verb",
            "hidden-negation",
            "micro-question",
            "negation-foil",
            "participial-tail",
            "postpositive",
            "range-opener",
            "rule-of-three",
            "what-clause"
        ]
    );
    assert!(
        rules
            .iter()
            .all(|r| !r.name.is_empty() && !r.guidance().is_empty())
    );
}

#[test]
fn default_rules_resolve() {
    let cfg: Config = toml::from_str("max_comment_words = 10\n").unwrap();
    assert!(cfg.style.rules.is_none() && cfg.style.tags.is_none());
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/scratch"))
        .join(format!("style-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("style/rules")).unwrap();
    std::fs::write(dir.join("style/tags.txt"), "").unwrap();
    let exe = dir.join("stickler");
    let root = dir.join("repo");
    assert_eq!(
        resolve(&root, None, Some(&exe), "rules"),
        dir.join("style/rules")
    );
    assert_eq!(
        resolve(&root, None, Some(&exe), "tags.txt"),
        dir.join("style/tags.txt")
    );
    assert_eq!(
        resolve(&root, Some("custom/rules"), Some(&exe), "rules"),
        root.join("custom/rules")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
