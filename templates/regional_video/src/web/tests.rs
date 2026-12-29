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

#[test]
fn same_quality_mirrors_and_caption_hosts_survive_without_url_identity() {
    let mut files = Vec::new();
    for (site, path) in [
        ("one", "a.mp4?v=1"),
        ("two", "b.mp4?v=2"),
        ("two", "b.mp4?v=3"),
        ("one", "a.mp4?v=4"),
    ] {
        let url = format!("https://{site}.example.org/{path}");
        let file = media::video(&url, None, "Source", Some(720), None, Some("en"), "")
            .expect("direct file");
        add_control(&mut files, file);
        let url = format!("https://{site}.example.org/main.vtt");
        add_control(&mut files, media::caption(&url, "en", None).expect("declared subtitle"));
    }
    assert_eq!(files.len(), 4);
    assert_eq!(files[0].key, "video:Source:mp4:720p:en:");
    assert_eq!(files[1].key, "subtitle:en:vtt");
    assert_ne!(files[0].key, files[2].key);
    assert_ne!(files[1].key, files[3].key);
    for file in files {
        assert!(!file.key.contains("example.org") && !file.key.contains('?'));
        assert!(!file.cast && !file.download);
    }
}

#[test]
fn selected_option_files_preserve_distinct_mirrors_and_audio_metadata() {
    let control = |host: &str, label: &str| vec![
        Some(format!("https://{host}.example.org/file.mp4")),
        Some(label.to_owned()),
        Some("720p".to_owned()),
    ];
    let rows = [
        control("first", "Tamil"), control("second", "Tamil"),
        control("first", "Tamil"), control("third", "Dual Audio"),
    ];
    let values = option_tracks("https://film.example.org/watch", &rows, "Studio").expect("tracks");
    assert_eq!(values.len(), 3);
    assert_eq!(values[0].language.as_deref(), Some("ta"));
    assert_ne!(values[0].key, values[1].key);
    assert_eq!(values[2].edition.as_deref(), Some("Multi Audio"));
    assert!(values[2].language.is_none());
}
