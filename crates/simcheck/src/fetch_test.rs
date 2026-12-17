use super::fetch::BUILDS;

#[test]
fn builds_hold_digests() {
    for (_, _, name, sha) in BUILDS {
        assert!(name.starts_with("tesserax-"));
        assert_eq!(sha.len(), 64, "{name}");
        assert!(sha.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
    }
}
