use super::*;
use serde_json::json;
fn public_media(url: &str) -> bool {
    renditions::candidate(url).is_some()
}

#[test]
fn public_track_candidates_are_not_guest_grants() {
    assert!(public_media("https://media.example/v.m3u8?a=1"));
    for url in [
        "https://127.0.0.1/path",
        "https://media.example:449/clip",
        "https://login@media.example/test",
        "https://host.local/private",
        "https://localhost/x",
        "https://[::1]/media",
        "http://media.example/test",
        "https://media.example/#private",
        "https://media.example/\\evil",
        "https://media.example/%0aheader",
    ] {
        assert!(!public_media(url), "{url}");
    }
}

#[test]
fn identity_rejects_paths_queries_and_cross_origin_keys() {
    assert_eq!(checked_id("video/x1", "video/", |id| id == "x1"), Ok("x1"));
    for key in [
        "video/",
        "/video/x1",
        "video/..",
        "video/x/1",
        "video/x%2F1",
        "video/a.b",
        "video/x?1",
        "video/x#1",
        "https://other.invalid/video/x1",
    ] {
        assert_eq!(
            checked_id(key, "video/", |_| true),
            Err(Failure::Permission)
        );
    }
}

#[test]
fn caption_display_preserves_variants_without_leaking_untrusted_text() {
    let mut links = Links::default();
    renditions::proposals(
        &[json!({"url":"https://media.example/item.mp4"})],
        &[
            json!({"url":"https://media.example/cc.vtt","lang":"en","label":"English [CC]","id":"cc"}),
            json!({"url":"https://media.example/full.vtt","lang":"en","label":"English - Full (US)","id":"full"}),
            json!({"url":"https://media.example/sub.srt","lang":"es-419","label":"https://private.invalid/signed?key=test","id":"lat"}),
            json!({"url":"https://media.example/fr.vtt","lang":"fr","label":"Caption\u{202e}spoof","id":"f"}),
        ],
        &mut links,
    )
    .expect("public files");
    let tracks = links.segment(Edition::movie(), "media").unwrap().tracks;
    let choices: Vec<_> = tracks
        .iter()
        .filter(|t| t.kind == "subtitle")
        .map(|t| (t.language.as_deref(), t.label.as_str()))
        .collect();
    assert_eq!(
        choices,
        [
            (Some("en"), "English [CC]"),
            (Some("en"), "English - Full (US)"),
            (Some("es-419"), "es-419"),
            (Some("fr"), "fr"),
        ]
    );
}

#[test]
fn captions_without_operator_ids_keep_distinct_named_variants() {
    let mut links = Links::default();
    renditions::proposals(
        &[json!({"url":"https://media.example/master.m3u8"})],
        &[
            json!({"url":"https://subs.example/a.vtt?x=test","lang":"en","label":"English [CC]"}),
            json!({"url":"https://subs.example/b.vtt","lang":"en","label":"English Full"}),
            json!({"url":"https://subs.example/renew.vtt","lang":"en","label":"English [CC]"}),
            json!({"url":"https://subs.example/c.vtt","lang":"en","label":"https://private.example"}),
            json!({"url":"https://subs.example/d.vtt","lang":"en","label":"\\path"}),
        ],
        &mut links,
    ).unwrap();
    let tracks = links.segment(Edition::series(), "main").unwrap().tracks;
    assert_eq!(tracks.len(), 4);
    assert_eq!(tracks[1].label, "English [CC]");
    assert_eq!(tracks[2].label, "English Full");
    assert_eq!(tracks[3].label, "en");
    assert_ne!(tracks[1].key, tracks[2].key);
    assert!(
        tracks[1..]
            .iter()
            .all(|t| t.language.as_deref() == Some("en")
                && !t.key.contains("example")
                && !t.key.contains("path"))
    );
}

#[test]
fn display_only_captions_never_make_a_playable_option() {
    assert_eq!(
        renditions::proposals(
            &[],
            &[json!({"url":"https://media.example/chapter.vtt","lang":"en"})],
            &mut Links::default()
        ),
        Err(Failure::Unavailable)
    );
}

#[test]
fn nested_caption_origins_are_proposals_only_for_accepted_streams() {
    let media = "https://media.example/keep.mp4";
    let caption = "https://subs.example/keep.vtt";
    let streams = [
        json!({"url":media,"subtitles":[
            {"url":caption,"lang":"en"},
            {"url":"https://internal.local/secret.vtt","lang":"fr"},
            {"url":"https://subs.example/malformed.vtt?x=%0d","lang":"de"}
        ]}),
        json!({"url":"https://media.example/paywall.mp4","drm":true,
            "subtitles":[{"url":"https://subs.example/omit.vtt","lang":"es"}]}),
    ];
    let mut proposed = Links::default();
    renditions::proposals(&streams, &[], &mut proposed).expect("public video");
    let tracks = proposed.segment(Edition::movie(), "media").unwrap().tracks;
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[1].url.as_deref(), Some(caption));

    let mut restricted = Links::default();
    renditions::collect(&streams, &[], &["https://media.example"], &mut restricted)
        .expect("only the approved video");
    let tracks = restricted
        .segment(Edition::movie(), "media")
        .unwrap()
        .tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].url.as_deref(), Some(media));
}

#[test]
fn an_allowed_host_does_not_validate_unsafe_sibling_tracks() {
    let mut links = Links::default();
    let clean = "https://media.example/clean.mp4";
    renditions::proposals(
        &[
            json!({"url":clean}),
            json!({"url":"https://media.example/unsafe.mp4?name=%0aHeader"}),
            json!({"url":"https://media.example/%5cclean.mp4"}),
        ],
        &[json!({"url":"https://media.example/extra.vtt?x=%7F","lang":"es"})],
        &mut links,
    )
    .expect("retain the safe stream");
    let tracks = links
        .segment(Edition::movie(), "media")
        .expect("video")
        .tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].url.as_deref(), Some(clean));
}

#[test]
fn unlabeled_mirrors_survive_reordering_without_leaking_signed_paths() {
    let resolve = |rows: &[Value], origins: Option<&[&str]>| {
        let mut links = Links::default();
        if let Some(approved) = origins {
            renditions::collect(rows, &[], approved, &mut links).unwrap();
        } else {
            renditions::proposals(rows, &[], &mut links).unwrap();
        }
        links.segment(Edition::movie(), "main").unwrap().tracks
    };
    let a = json!({"url":"https://east.example/first/master.m3u8?t=private","quality":"720p"});
    let b = json!({"url":"https://west.example/second/master.m3u8?t=private","quality":"720p"});
    let initial = resolve(&[a.clone(), a.clone(), b.clone()], None);
    let renewed = resolve(
        &[
            json!({"url":"https://west.example/renewed.m3u8?t=other","quality":"720p"}),
            json!({"url":"https://east.example/renewed.m3u8?t=other","quality":"720p"}),
        ],
        None,
    );
    assert_eq!(initial.len(), 2);
    assert_ne!(initial[0].key, initial[1].key);
    assert_eq!(initial[0].key, renewed[1].key);
    assert_eq!(initial[1].key, renewed[0].key);
    assert!(initial.iter().all(|track| !track.key.contains("example")
        && !track.key.contains("private")
        && !track.key.contains("master")));
    let restricted = resolve(&[a.clone(), b], Some(&["https://east.example"]));
    assert_eq!(restricted.len(), 1);
    assert_eq!(restricted[0].key, resolve(&[a], None)[0].key);
}

#[test]
fn provider_keys_win_and_repeated_video_callbacks_can_add_captions() {
    let mut links = Links::default();
    renditions::proposals(
        &[
            json!({"url":"https://one.example/clip.mp4","id":"source1"}),
            json!({"url":"https://one.example/clip.mp4","id":"source1",
            "subtitles":[{"url":"https://one.example/en.vtt","lang":"en"}]}),
            json!({"url":"https://two.example/clip.mp4","id":"source2"}),
            json!({"url":"https://other.example/locked.mp4","id":"source1","drm":true,
            "subtitles":[{"url":"https://other.example/nothing.vtt","lang":"es"}]}),
        ],
        &[],
        &mut links,
    )
    .unwrap();
    let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
    assert_eq!(tracks.len(), 3);
    assert!(tracks[0].key.ends_with(":source1"));
    assert!(tracks[1].key.ends_with(":source2"));
    assert_eq!(tracks[2].language.as_deref(), Some("en"));
}

#[test]
fn duplicate_streams_and_untrusted_subtitles_do_not_mask_other_options() {
    let mut links = Links::default();
    renditions::proposals(
        &[
            json!({"url":"https://media.example/a.m3u8"}),
            json!({"url":"https://media.example/a.m3u8"}),
            json!({"url":"https://media.example/locked.mp4","drm":true}),
        ],
        &[
            json!({"url":"https://media.example/file.vtt","lang":"en"}),
            json!({"url":"http://media.example/file.vtt","lang":"es"}),
        ],
        &mut links,
    )
    .expect("one public stream");
    let tracks = links
        .segment(Edition::movie(), "media")
        .expect("selection")
        .tracks;
    assert_eq!(tracks.len(), 2);
    assert!(tracks[0].adaptive);
    assert!(tracks.iter().all(|t| !t.download && !t.cast));
}

#[test]
fn playlist_routes_require_a_media_hint_and_never_accept_html_or_caption_paths() {
    for path in [
        "stream",
        "edge.php?nonce=synthetic",
        "path/master.m3u8.v2",
        "delivery.4b7CFX",
        "route/",
    ] {
        let url = format!("https://media.example/{path}");
        assert!(!renditions::offered(
            &[json!({"url":url})],
            &["https://media.example"]
        ));
        assert!(
            renditions::offered(
                &[json!({"url":url,"format":"hls"})],
                &["https://media.example"]
            ),
            "{path}"
        );
    }
    for path in [
        "login.html",
        "status.json",
        "clip.mp4",
        "clip.webm",
        "en.vtt",
        "track.srt",
        "preview.jpg",
        "playlist.mpd",
        "link.torrent",
    ] {
        assert!(!renditions::offered(
            &[json!({"url":format!("https://media.example/{path}"),"format":"hls"})],
            &["https://media.example"]
        ));
    }
}
