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
        add_control(
            &mut files,
            media::caption(&url, "en", None).expect("declared subtitle"),
        );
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
fn scoped_media_controls_fit_the_host_and_keep_actual_item_coordinates() {
    let player = "video:not([data-headers]):not([data-cookie])";
    let scoped = format!("{player}{PUBLIC_MEDIA} track[src][srclang]{PUBLIC_MEDIA}");
    assert!(scoped.len() <= 512);
    assert_eq!(MEDIA_FIELDS.len(), 12);
    let row = |url: &str, title: &str| {
        let mut row = vec![None; MEDIA_FIELDS.len()];
        row[0] = Some(url.to_owned());
        row[10] = Some(title.to_owned());
        row
    };
    let mut first = row("https://cdn.example.org/River.S2E3.mp4", "English 720p");
    first[11] = Some("ja".into());
    let mut conflicting = row("https://cdn.example.org/first.mp4", "720p");
    conflicting[8] = Some("https://cdn.example.org/other.mp4".into());
    let mut lazy = row("about:blank", "1080p");
    lazy[9] = Some("https://cdn.example.org/River.S2E3.m3u8".into());
    let mut captions = row("https://cc.example.org/River.S2E3.vtt", "English");
    captions[4] = Some("captions".into());
    captions[5] = Some("english".into());
    let mut unrelated = captions.clone();
    unrelated[0] = Some("https://cc.example.org/River.S2E4.vtt".into());
    let (_, media) = media_controls(
        "https://site.example.org/watch",
        "Series",
        Some((None, None)),
        &[first, conflicting, lazy, unrelated, captions],
        None,
        false,
    )
    .expect("same episode only");
    let tracks = media.tracks;
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[0].language.as_deref(), Some("ja"));
    assert_eq!(tracks[0].label, "720p");
    assert_eq!(tracks[1].label, "1080p");
    assert!(tracks[1].adaptive);
    assert_eq!(tracks[2].language.as_deref(), Some("en"));
    assert!(
        tracks
            .iter()
            .all(|t| t.url.as_deref().is_some_and(|v| v.contains("S2E3.")))
    );
}

#[test]
fn an_unrelated_choice_cannot_replace_a_scoped_option_or_leave_a_partial_set() {
    let page = "https://host.example.org/show";
    let row = |file: &str, label: &str| {
        vec![
            Some(format!("https://cdn.example.org/{file}.mp4")),
            Some(label.to_owned()),
            Some("720p".to_owned()),
        ]
    };
    let choices = [
        row("River.S2E4", "Episode 4"),
        row("River.S2E3", "Episode 3"),
        row("River.S2E3", "Trailer"),
        row("River.S2E3", "Episode 4"),
    ];
    assert!(matches!(
        option_tracks(page, &choices, "Series"),
        Err(Failure::Unavailable)
    ));
    let scoped = option_tracks_scoped(page, &choices, "Series", (Some(2), Some(3)))
        .expect("selected episode");
    assert_eq!(scoped.len(), 1);
    assert_eq!(
        scoped[0].url.as_deref(),
        Some("https://cdn.example.org/River.S2E3.mp4")
    );
}

#[test]
fn selected_option_files_preserve_distinct_mirrors_and_audio_metadata() {
    let control = |host: &str, label: &str| {
        vec![
            Some(format!("https://{host}.example.org/file.mp4")),
            Some(label.to_owned()),
            Some("720p".to_owned()),
        ]
    };
    let rows = [
        control("first", "Tamil"),
        control("second", "Tamil"),
        control("first", "Tamil"),
        control("third", "Dual Audio"),
    ];
    let values = option_tracks("https://film.example.org/watch", &rows, "Studio").expect("tracks");
    assert_eq!(values.len(), 3);
    assert_eq!(values[0].language.as_deref(), Some("ta"));
    assert_ne!(values[0].key, values[1].key);
    assert_eq!(values[2].edition.as_deref(), Some("Multi Audio"));
    assert!(values[2].language.is_none());
}

#[test]
fn selected_opaque_controls_reject_reused_urls_before_collapsing_quality_keys() {
    let row = |file: &str, label: &str| {
        let mut row = vec![None; MEDIA_FIELDS.len()];
        row[0] = Some(format!("https://cdn.example.org/{file}"));
        row[3] = Some(label.to_owned());
        if file.ends_with(".vtt") {
            row[4] = Some("subtitles".into());
            row[5] = Some("it".into());
        }
        row
    };
    let mut sources = [
        row("a.mp4", "Episode 1"),
        row("a.mp4", "Episode 2"),
        row("b.mp4", "Episode 1"),
        row("first.vtt", "Episode 2"),
        row("second.vtt", "Episode 1"),
    ];
    for _ in 0..2 {
        let (_, media) = media_controls(
            "https://site.example.org/watch",
            "Series",
            Some((None, Some(1))),
            &sources,
            Some(crate::episode::explicit),
            false,
        )
        .expect("matching siblings survive");
        assert_eq!(media.tracks.len(), 2);
        assert!(
            media
                .tracks
                .iter()
                .any(|track| track.url.as_deref() == Some("https://cdn.example.org/b.mp4"))
        );
        assert!(
            media
                .tracks
                .iter()
                .any(|track| track.url.as_deref() == Some("https://cdn.example.org/second.vtt"))
        );
        assert!(media.conflicts.contains("https://cdn.example.org/a.mp4"));
        assert!(
            media
                .conflicts
                .contains("https://cdn.example.org/first.vtt")
        );
        sources.reverse();
    }
}

#[test]
fn stale_player_excludes_every_child_but_unscoped_callers_keep_their_defaults() {
    let mut source = vec![None; MEDIA_FIELDS.len()];
    source[0] = Some("https://cdn.example.org/opaque.mp4".into());
    source[10] = Some("Episode 2".into());
    let rows = [source];
    let page = "https://site.example.org/watch";
    let (_, stale) = media_controls(
        page,
        "Series",
        None,
        &rows,
        Some(crate::episode::explicit),
        false,
    )
    .expect("stale evidence");
    assert!(stale.tracks.is_empty());
    assert!(
        stale
            .conflicts
            .contains("https://cdn.example.org/opaque.mp4")
    );
    let (observed, legacy) = media_controls(page, "Series", Some((None, None)), &rows, None, false)
        .expect("infer episode");
    assert_eq!(observed, (None, Some(2)));
    assert_eq!(legacy.tracks.len(), 1);
    assert!(legacy.conflicts.is_empty());
}
