use super::*;

#[test]
fn choices_roundtrip_only_public_routes() {
    for path in ["series/first-2/", "episode-3.html", "movie/abc-001"] {
        let key = encode(path).expect("public ID");
        assert!(!key.contains('/'));
        assert_eq!(decode(&key).expect("public route"), path);
    }
    for invalid in [
        "//evil.test/movie",
        "episode/../auth",
        "admin/login",
        "title?user=1",
        "title#fragment",
        "https://evil.test/title",
        "title%2Fepisode",
        "title\\movie",
        "foo/.html",
    ] {
        assert!(encode(invalid).is_err());
    }
    for bad in [
        "p.slug..id",
        "h.admin",
        "h..",
        "d.slug.",
        "h.title?user=2",
        "d.title/name",
    ] {
        assert!(decode(bad).is_err());
    }
}
