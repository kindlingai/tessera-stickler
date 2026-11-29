use std::collections::BTreeMap;

use crate::cli::Command;

const TREE: &str = r#"{
  "flags": [{ "flag": "--model", "takes": true }],
  "env": ["TESSERA_PROFILE", "TESSERA_KERNELS"],
  "commands": {
    "serve": { "flags": [{ "flag": "--attic", "takes": false }] },
    "ask": { "words": true }
  }
}"#;

#[test]
fn walks_args_and_env() {
    let tree: Command = serde_json::from_str(TREE).unwrap();
    let check = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        tree.check(&args).err().unwrap_or_default()
    };
    assert_eq!(check(&["--model", "<dir>", "serve", "--attic"]), "");
    assert_eq!(check(&["ask", "serve", "<prompt>"]), "");
    for (args, want) in [
        (&["serve", "--port"][..], "no flag `--port`"),
        (&["--model"], "needs a value"),
        (&["serve", "--attic=1"], "takes no value"),
        (&["serve", "x"], "takes no word"),
    ] {
        assert!(check(args).contains(want), "{args:?}: {}", check(args));
    }
    let ok = BTreeMap::from([("TESSERA_PROFILE".into(), "1".into())]);
    assert_eq!(tree.check_env(&ok), Ok(()));
    let bad = BTreeMap::from([("TESSERA_NOPE".into(), "1".into())]);
    assert!(tree.check_env(&bad).unwrap_err().contains("TESSERA_NOPE"));
}
