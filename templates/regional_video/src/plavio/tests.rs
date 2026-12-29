use super::*;

#[test]
fn search_keeps_imdb_types_distinct_and_skips_opaque_items() {
    let input = r#"{"results":[{"type":"series","imdbId":"tt600","name":"Example"},
        {"type":"series","id":"tt600","name":"Repeat"},
        {"type":"movie","id":"tt600","name":"Film"},
        {"type":"series","id":"tt12?q=1","name":"Wrong"}]}"#;
    let page = results(input, None).expect("search");
    assert_eq!(page.books.len(), 2);
    assert_eq!(page.books[0].key, format!("{META}/meta/series/tt600.json"));
    assert_eq!(page.books[1].key, format!("{META}/meta/movie/tt600.json"));
    assert!(!page.has_next_page);
    assert!(WorkId::parse("meta/series/tt600.json?track=1").is_err());
}

#[test]
fn anizone_requires_exact_episode_and_the_reviewed_server() {
    let work = WorkId::parse("meta/series/tt600.json").expect("work");
    let raw = r#"{"meta":{"id":"tt600","name":"Test","videos":[
        {"id":"tt600:2:1","season":2,"episode":1,"title":"Third"},
        {"id":"tt600:1:2","season":1,"episode":2,"title":"Second"},
        {"season":1,"episode":1,"title":"First"}]}}"#;
    let page = episodes(work, raw, "AniZone", None).expect("episodes");
    let parts = &page.work.parts;
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].key, "s1-e1");
    assert_eq!(parts[1].title, "Second");
    assert_eq!(parts[2].key, "s2-e1");
    let track = &parts[0].segments[0].tracks[0];
    assert!(track.url.is_none() && !track.cast && !track.download);
    let key = track.deferred_key.as_deref().expect("deferred");
    let handle = key.strip_prefix("links.v1.").expect("ABI 1 handle");
    assert_eq!(handle, "builtin.plavio.series.tt600.1.1");
    let target = Selection::parse(handle).expect("exact series coordinates");
    let url = target.url("AniZone").expect("scoped URL");
    assert!(url.starts_with("https://hd.plavio.site/c/"));
    assert!(url.ends_with("/stream/series/tt600:1:1.json"));
    assert!(Selection::parse("builtin.plavio.series.tt600.1").is_err());
    assert!(Selection::parse("builtin.plavio.movie.tt600.1.2").is_err());
    assert!(Selection::parse("builtin.other.movie.tt600").is_err());
    assert!(
        episodes(
            work,
            &raw.replace("tt600:2:1", "tt123:2:1"),
            "AniZone",
            None
        )
        .is_err()
    );
    assert!(episodes(work, raw, "AniZone", Some("s8-e1")).is_err());
}

#[test]
fn only_direct_selected_files_and_matching_captions_survive() {
    let raw = r#"{"streams":[
        {"name":"Fixture 2024 AniZone 720p","width":1280,"height":720,"url":"https://media.example.test/main.m3u8","subtitles":[{"lang":"en","url":"https://media.example.test/cc.vtt"}]},
        {"name":"Fixture 2024 AniZone 1080p","width":1920,"height":1080,"url":"https://media.example.test/large.mp4"},
        {"name":"Fixture 2024 Other 1080p","url":"https://media.example.test/other.mp4"},
        {"url":"https://media.example.test/locked.mp4","drm":true},
        {"url":"https://media.example.test/proxy.mp4","behaviorHints":{"proxyHeaders":{"request":{"Referer":"denied"}}}},
        {"url":"https://media.example.test/player.html"}]}"#;
    let mut links = Links::default();
    collect("AniZone", raw, &mut links).expect("direct rows");
    let entries = links
        .segment(Edition::series(), "selection")
        .expect("video")
        .tracks;
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].height, Some(720));
    assert_eq!(entries[0].width, Some(1280));
    assert_eq!(entries[0].label, "720p");
    assert_eq!(entries[1].width, Some(1920));
    assert_eq!(entries[1].label, "1080p");
    assert!(entries[0].adaptive);
    assert_eq!(entries[1].height, Some(1080));
    assert_ne!(entries[0].key, entries[1].key);
    assert_eq!(entries[2].format.as_deref(), Some("vtt"));
    assert!(entries.iter().all(|track| !track.cast && !track.download));
    assert_eq!(
        collect("AniZone", r#"{"streams":[]}"#, &mut Links::default()),
        Err(Failure::Unavailable)
    );
    let mut named = Links::default();
    collect("AniZone", r#"{"streams":[{"name":"Fixture 2024 AniZone 720p","url":"https://video.example.test/test.webm"}]}"#,
        &mut named).expect("quality label");
    let entries = named
        .segment(Edition::series(), "renditions")
        .expect("bound")
        .tracks;
    assert_eq!(entries[0].label, "720p");
    assert_eq!((entries[0].width, entries[0].height), (None, None));
    assert_eq!(
        provider_filter("AniZone").expect("public options"),
        "eyJwcm92aWRlcnMiOlsiQW5pWm9uZSJdfQ"
    );
}

fn selected(input: &str) -> Vec<Track> {
    let mut links = Links::default();
    collect("AniZone", input, &mut links).expect("selected server");
    links
        .segment(Edition::series(), "selection")
        .expect("video")
        .tracks
}

#[test]
fn anonymous_mirrors_keep_their_identity_when_the_order_or_query_changes() {
    let rows = selected(
        r#"{"streams":[
        {"name":"Fixture 2024 AniZone 720 p","url":"https://alpha.example.test/a.m3u8?v=1"},
        {"name":"Fixture 2024 AniZone 720p","url":"https://beta.example.test/b.m3u8"},
        {"name":"Fixture 2024 AniZone 720p","url":"https://alpha.example.test/a.m3u8?v=2"},
        {"name":"Fixture 2024 AniZone 720p","url":"https://blocked.example.test/b.m3u8","requiresAuth":true}
    ],"subtitles":[
        {"lang":"en","url":"https://alpha.example.test/one.vtt"},
        {"lang":"en","url":"https://beta.example.test/two.vtt"},
        {"lang":"en","url":"https://alpha.example.test/one.vtt?v=2"}
    ]}"#,
    );
    let later = selected(
        r#"{"streams":[
        {"name":"Fixture 2024 AniZone 720p","url":"https://beta.example.test/b.m3u8"},
        {"name":"Fixture 2024 AniZone 720p","url":"https://alpha.example.test/a.m3u8?v=3"}
    ]}"#,
    );
    assert_eq!(rows.len(), 4);
    assert_eq!(later.len(), 2);
    assert_eq!(rows[0].label, "720p");
    assert_eq!(rows[1].label, "720p");
    assert_ne!(rows[0].key, rows[1].key);
    assert_eq!(rows[0].key, later[1].key);
    assert_eq!(rows[1].key, later[0].key);
    assert_eq!(rows[2].format.as_deref(), Some("vtt"));
    assert_ne!(rows[2].key, rows[3].key);
    assert!(rows.iter().all(|t| !t.key.contains(['/', '?', '='])));
}

#[test]
fn provider_and_explicit_ids_take_precedence_over_mirror_and_quality_hints() {
    let rows = selected(
        r#"{"streams":[
        {"name":"Fixture 2024 AniZone UHD","url":"https://a.example.test/film.mp4","id":"main"},
        {"name":"Fixture 2024 AniZone UHD","url":"https://b.example.test/film.mp4","id":"main"},
        {"name":"Fixture 2024 AniZone UHD","url":"https://a.example.test/alt.mp4","id":"alt"},
        {"name":"Fixture 2024 Other Provider UHD","url":"https://a.example.test/wrong.mp4"},
        {"name":"2024 Other 144 p","url":"https://a.example.test/other.mp4"},
        {"name":"Fixture 2024 AniZone 144p","url":"https://a.example.test/low.mp4"},
        {"name":"Fixture 2024 AniZone 1080 P","url":"https://a.example.test/hd.mp4"}
    ]}"#,
    );
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].key, "video:AniZone:mp4:2160p::main");
    assert_eq!(rows[1].key, "video:AniZone:mp4:2160p::alt");
    assert_eq!(rows[2].key, "video:AniZone:mp4:144p::");
    assert_eq!(rows[3].key, "video:AniZone:mp4:1080p::");
}
