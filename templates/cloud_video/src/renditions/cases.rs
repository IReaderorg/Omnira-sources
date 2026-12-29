// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use omnira_source_sdk::templates::media::Edition;
use serde_json::json;

const MEDIA: &str = "https://cdn.test";

fn tracks(video: &[Value], captions: &[Value]) -> Vec<Track> {
    let mut links = Links::default();
    collect(video, captions, &[MEDIA], &mut links).unwrap();
    links.segment(Edition::movie(), "files").unwrap().tracks
}

#[test]
fn declared_handlers_use_only_compatible_publisher_evidence() {
    for (path, field, value, expected) in [
        ("file", "mimeType", "video/mp4", "mp4"),
        ("video.php?v=1", "format", "webm", "webm"),
        ("stream", "contentType", "application/x-mpegURL", "hls"),
    ] {
        let mut row = json!({"url":format!("{MEDIA}/{path}")});
        assert!(!offered(std::slice::from_ref(&row), &[MEDIA]));
        row[field] = json!(value);
        assert!(offered(std::slice::from_ref(&row), &[MEDIA]));
        let items = tracks(
            &[row],
            &[
                json!({"url":"https://cdn.test/subtitle.ashx","type":"text/vtt","lang":"en"}),
                json!({"url":"https://cdn.test/second","format":"text/x-srt","lang":"en"}),
                json!({"url":"https://other.test/third","format":"vtt"}),
            ],
        );
        assert_eq!(items[0].format.as_deref(), Some(expected));
        assert_eq!(items[1].format.as_deref(), Some("vtt"));
        assert_eq!(items[2].format.as_deref(), Some("srt"));
        assert_eq!(items.len(), 3);
    }
}

#[test]
fn rejected_rows_cannot_supply_nested_captions_or_expire_an_independent_callback() {
    let rows = [
        json!({"url":"https://cdn.test/file?format=mp4"}),
        json!({"url":"https://cdn.test/movie.mp4","contentType":"text/html"}),
        json!({"url":"https://cdn.test/path","type":"hls","format":"webm"}),
        json!({"url":"https://cdn.test/item.mp4","isM3U8":true}),
        json!({"url":"https://cdn.test/item","mimeType":"audio/mp4"}),
        json!({"url":"https://cdn.test/item","format":"mp4","kind":"audio"}),
        json!({"url":"https://cdn.test/trailer.mp4"}),
        json!({"url":"https://cdn.test/other.mp4","behaviorHints":{"requiresAuth":true}}),
        json!({"url":"https://cdn.test/private.mp4","requestHeaders":{}}),
        json!({"url":"https://cdn.test/item.mp4","keySystems":{}}),
        json!({"url":"https://cdn.test/file.mp4?authorization=denied"}),
        json!({"url":"https://cdn.test/file.mp4","expiresAt":0}),
        json!({"url":"https://cdn.test/file.mp4","expiresAt":true}),
    ];
    assert!(!offered(&rows, &[MEDIA]));
    let mut rows = rows.to_vec();
    rows.extend([
        json!({"id":"A","url":"https://cdn.test/asset.mp4?v=1","expiresAt":1,
            "subtitles":[{"url":"https://cdn.test/old.vtt","lang":"de"}]}),
        json!({"id":"A","url":"https://cdn.test/asset.mp4?v=2","expiresAt":2_400_000_000_u64}),
        json!({"id":"A","url":"https://cdn.test/asset.mp4?v=2","expiresAt":2_400_000_000_u64,
            "subtitles":[{"url":"https://cdn.test/sub.vtt","lang":"French","lang_code":"fr"}]}),
    ]);
    let result = tracks(&rows, &[]);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].key, "video:mp4::::MP4:A");
    assert_eq!(
        result[0].url.as_deref(),
        Some("https://cdn.test/asset.mp4?v=2")
    );
    assert_eq!(result[1].language.as_deref(), Some("fr"));
    assert_eq!(result[1].expires_at, Some(2_400_000_000));
}

#[test]
fn same_language_captions_remain_bound_to_their_audio_edition() {
    let rows = [
        json!({"url":"https://cdn.test/dub.m3u8","lang":"en","edition":"dub","server":"A",
            "subtitles":[{"url":"https://cdn.test/dub.vtt","lang":"en","label":"English"},
                         {"url":"https://cdn.test/wrong.vtt","lang":"en","edition":"sub"}]}),
        json!({"url":"https://cdn.test/sub.m3u8","lang":"ja","edition":"sub","server":"A",
            "subtitles":[{"url":"https://cdn.test/sub.vtt","lang":"en","label":"English"}]}),
    ];
    let result = tracks(
        &rows,
        &[
            json!({"url":"https://cdn.test/ambiguous.vtt","lang":"en"}),
            json!({"url":"https://cdn.test/cc.srt","lang":"en","edition":"dub","label":"English CC"}),
            json!({"url":"https://cdn.test/unrelated.vtt","edition":"dual"}),
        ],
    );
    assert_eq!(result.len(), 5);
    assert!(result[..2].iter().all(|t| t.adaptive && t.kind == "video"));
    assert_eq!(result[2].edition.as_deref(), Some("dub"));
    assert_eq!(result[3].edition.as_deref(), Some("dub"));
    assert_eq!(result[4].edition.as_deref(), Some("sub"));
    assert_ne!(result[3].key, result[4].key);
    assert!(
        result[2..]
            .iter()
            .all(|t| t.language.as_deref() == Some("en"))
    );
}

#[test]
fn same_quality_mirrors_keep_their_keys_after_reordering_and_query_rotation() {
    let make = |name: &str, version: u32, codec: &str| {
        json!({"url": format!("{MEDIA}/{name}.mp4?v={version}"),
               "quality":"1080p","codec":codec,"server":"Site / Main"})
    };
    let a = tracks(
        &[
            make("a", 1, "h264"),
            make("a", 1, "h265"),
            make("b", 1, "h264"),
        ],
        &[],
    );
    let b = tracks(
        &[
            make("b", 2, "h264"),
            make("a", 2, "h265"),
            make("a", 2, "h264"),
        ],
        &[],
    );
    assert_eq!(a.len(), 3);
    assert_eq!(b.len(), 3);
    for (first, second) in a.iter().zip(b.iter().rev()) {
        assert_eq!(first.key, second.key);
        assert!(!first.key.contains("cdn.test") && !first.key.contains('?'));
    }
    assert!(a.iter().any(|row| row.key == "video:mp4::::1080p:"));
    assert_ne!(a[0].key, a[1].key);
    assert_ne!(a[1].key, a[2].key);
}

#[test]
fn a_repeated_collector_cannot_mask_the_previous_selection() {
    let mut links = Links::default();
    let rows = [json!({"url":"https://cdn.test/movie.mp4","id":7})];
    collect(&rows, &[], &[MEDIA], &mut links).unwrap();
    collect(
        &rows,
        &[json!({"url":"https://cdn.test/foreign.vtt"})],
        &[MEDIA],
        &mut links,
    )
    .unwrap();
    let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].key, "video:mp4::::MP4:7");
}
