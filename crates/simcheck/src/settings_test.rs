#[test]
fn missing_key_skips() {
    let text = include_str!("../../../lint.toml").replace("skip_mod_items", "unread");
    let s: crate::Settings = toml::from_str(&text).unwrap();
    assert!(s.skip_mod_items);
}
