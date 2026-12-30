use super::*;

const EPISODES: &str = r#"{"success":true,"results":{"providers":{"Big":{"episodes":{
    "sub":[{"number":2,"id":"watch/big/831/sub/second"},
           {"number":1,"id":"watch/big/831/sub/first","title":"First"},
           {"number":1,"id":"watch/big/999/sub/foreign"},
           {"number":1,"id":"watch/big/831/dub/wrong"},
           {"number":3,"id":"watch/big/831/sub/../third"}],
    "dub":[{"number":1,"id":"watch/big/831/dub/alternate"}]}}}}}"#;

#[test]
fn numbered_server_tracks_recheck_work_voice_and_slug() {
    let rows = read_episodes(831, EPISODES).expect("aligned choices");
    assert_eq!(rows.len(), 2);
    let show = Show {
        title: "Example".into(),
        cover_url: None,
        description: None,
        status: None,
        genres: vec![],
        anilist: Some(831),
        count: Some(2),
    };
    let page = index(
        &Request {
            work_key: "info/831".into(),
            ..Request::default()
        },
        831,
        show,
        rows,
    )
    .expect("index");
    assert_eq!(page.work.parts[0].title, "First");
    assert_eq!(page.work.parts[1].number.as_deref(), Some("2"));
    let tracks = &page.work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 2);
    assert_ne!(tracks[0].key, tracks[1].key);
    let handle = tracks[1]
        .deferred_key
        .as_deref()
        .and_then(|s| s.strip_prefix("links.v1."))
        .expect("dub");
    let rows = read_episodes(831, EPISODES).expect("current");
    assert_eq!(
        selected(831, handle, &rows).expect("match"),
        "watch/big/831/dub/alternate"
    );
    for (before, after) in [
        ("831", "832"),
        ("dub", "sub"),
        ("alternate", "next"),
        (".1.", ".2."),
        ("big", "other"),
    ] {
        assert!(selected(831, &handle.replace(before, after), &rows).is_err());
    }
    assert!(read_episodes(831, &EPISODES.replace("sub/second", "sub/first")).is_err());
    assert!(read_episodes(831, &EPISODES.replace("/999/", "/831/")).is_err());
}

#[test]
fn only_unencumbered_direct_renditions_reach_the_player() {
    let body = r#"{"success":true,"results":{"streams":[
        {"url":"https://example.test/entry.mp4","type":"embed"},
        {"url":"https://example.test/m.m3u8","type":"hls","drm":true},
        {"url":"https://example.test/a.m3u8","type":"hls","referer":"https://example.test/"},
        {"url":"https://example.test/b.mp4","type":"video","headers":{"X-Required":"yes"}},
        {"url":"https://example.test/c.m3u8","type":"hls","quality":"720p"},
        {"url":"https://example.test/d.mp4","type":"video","quality":"1080p"}
    ]}}"#;
    let mut links = Links::default();
    collect(body, &mut links).expect("public choices");
    let rows = links
        .segment(Edition::anime(), "main")
        .expect("tracks")
        .tracks;
    assert_eq!(rows.len(), 2);
    assert!(rows[0].adaptive);
    assert_eq!(rows[1].label, "1080p");
    assert!(rows.iter().all(|v| !v.download && !v.cast));
    assert_eq!(
        collect(
            &body.replace("true,\"results\"", "false,\"results\""),
            &mut Links::default()
        ),
        Err(Failure::Unavailable)
    );
}
