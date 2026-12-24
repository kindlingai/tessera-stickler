use std::path::Path;

use crate::Atlas;
use crate::map::read;

const RULE: &str = "tessera_lower::rule!";

const PATH: &str = "maps/add-thing.toml";

/// A file tessera's own maps cite for `RULE`, wherever it lives now.
fn cited(atlas: &Atlas) -> String {
    let mut steps = atlas.maps.iter().flat_map(|m| &m.task.steps);
    let step = steps.find(|s| s.get_ref().with.as_deref() == Some(RULE));
    step.unwrap().get_ref().like.clone().unwrap()
}

fn faults(atlas: &mut Atlas, text: &str) -> Vec<String> {
    atlas.faults.clear();
    atlas.maps = read(PATH, text, &mut atlas.faults);
    atlas.texts.insert(PATH.into(), text.into());
    atlas.check().into_iter().map(|f| f.message).collect()
}

#[test]
fn refuses_false_maps() {
    // CI checks out the pinned tessera revision here.
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tessera"));
    if !root.join("maps").exists() {
        eprintln!("no tessera checkout in target/tessera: skipped");
        return;
    }
    let atlas = &mut Atlas::open(root).unwrap();
    let like = cited(atlas);
    // The macro's own file defines it and never calls it.
    let defines = atlas.repo.resolve(RULE)[0].file.clone();
    let good = format!(
        "[task.add-thing]\nsteps = [{{ do = \"register\", with = \"{RULE}\", like = \"{like}\" }}]\n"
    );
    assert_eq!(faults(atlas, &good), Vec::<String>::new());
    let about = format!("# Adds a thing.\n{good}");
    assert_eq!(faults(atlas, &about), Vec::<String>::new());
    let context = atlas.context("add-thing").unwrap();
    assert!(context.contains("macro_rules! rule"), "{context}");
    let each = "}]\neach = [{ of = \"tessera_bundle_core::arch::ARCHES\", has = \"tessera_parity::Spec\" }]";
    let cases = [
        ("rule!", "rule_x!", "names no item"),
        (&like, &defines, "calls neither"),
        ("[task", "# why\n#\n[task", "past the first line"),
        ("[task", "#\n[task", "empty `#` comment"),
        (
            "\"register\"",
            "\"declare\"",
            "verb `declare` is not one of",
        ),
        (" }]", ", note = \"x\" }]", "unknown field"),
        ("}]\n", "}]\n[task.add-more]\nsteps = []\n", "one task"),
        (
            "\"register\"",
            "\"define\", via = \"tessera_lower::rule!\"",
            "does not take `via`",
        ),
        ("}]", each, "no `tessera_parity::Spec` for flux2"),
    ];
    for (from, to, want) in cases {
        let got = faults(atlas, &good.replacen(from, to, 1));
        assert!(got.iter().any(|m| m.contains(want)), "{to}: {got:?}");
    }
}
