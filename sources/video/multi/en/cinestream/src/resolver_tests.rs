// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Failure, Links, Value, renditions, resolve_with, resource_type};
use omnira_source_sdk::templates::media::Edition;
use serde_json::json;

const SERVICE: &str = "https://service.test";
const MANIFEST: &str = "https://service.test/region/manifest.json";
const ORIGINS: &[&str] = &[SERVICE, "https://media.test"];

#[test]
fn malformed_or_explicitly_restricted_manifests_do_not_inherit_open_access() {
    let label = |doc: &Value| resource_type(doc, "stream", "movie", "tt123");
    let mut doc = json!({"resources":["stream"], "types":["movie"]});
    assert_eq!(label(&doc), Some("movie"));
    for denied in [
        json!([]),
        json!(null),
        json!("tt"),
        json!([""]),
        json!(["tt", 2]),
        json!(["kitsu:"]),
        json!(["tt456"]),
    ] {
        doc["idPrefixes"] = denied;
        assert_eq!(label(&doc), None);
    }
    doc["idPrefixes"] = json!(["tt"]);
    assert_eq!(label(&doc), Some("movie"));
    doc["resources"] = json!([{"name":"stream", "types":["movie"], "idPrefixes":[]}]);
    assert_eq!(label(&doc), None);
    doc["resources"] = json!([{"name":"stream", "types":["series"]}]);
    assert_eq!(label(&doc), None);
    doc["resources"] = json!(["subtitles"]);
    assert_eq!(label(&doc), None);
}

#[test]
fn wrong_namespace_or_service_never_dispatches() {
    for (manifest, kind, id, reason) in [
        (MANIFEST, "movie", "tt12:3:4", Failure::InvalidResponse),
        (MANIFEST, "series", "tt12:3", Failure::InvalidResponse),
        (MANIFEST, "anime", "tt12:3:4", Failure::InvalidResponse),
        (MANIFEST, "anime", "kitsu:1:../2", Failure::InvalidResponse),
        (MANIFEST, "movie", "tt12?query", Failure::InvalidResponse),
        (
            "https://service.test.other.test/manifest.json",
            "movie",
            "tt12",
            Failure::Permission,
        ),
        (
            "https://media.test/manifest.json",
            "movie",
            "tt12",
            Failure::Permission,
        ),
    ] {
        let result = resolve_with(
            manifest,
            id,
            kind,
            None,
            ORIGINS,
            &mut Links::default(),
            |_, _| panic!("unexpected request"),
        );
        assert_eq!(result, Err(reason));
    }
}

#[test]
fn matching_resources_preserve_target_and_prefix_with_no_id_prefix_constraint() {
    for (kind, id) in [
        ("movie", "tt12"),
        ("series", "tt12:2:4"),
        ("anime", "kitsu:44:2"),
        ("anime", "kitsu:44"),
    ] {
        let mut links = Links::default();
        let mut requests = Vec::new();
        resolve_with(
            MANIFEST,
            id,
            kind,
            None,
            ORIGINS,
            &mut links,
            |origin, path| {
                assert_eq!(origin, SERVICE);
                requests.push(path.to_owned());
                match requests.len() {
                    1 => Ok(json!({
                        "resources":["stream", {"name":"subtitles", "types":[kind]}],
                        "types":[kind]
                    })),
                    2 => Ok(json!({"streams":[{"url":"https://media.test/story.mp4"}]})),
                    3 => {
                        Ok(json!({"subtitles":[{"url":"https://media.test/en.srt", "lang":"en"}]}))
                    }
                    _ => panic!("unexpected request"),
                }
            },
        )
        .unwrap();
        assert_eq!(
            requests,
            [
                "/region/manifest.json".to_owned(),
                format!("/region/stream/{kind}/{id}.json"),
                format!("/region/subtitles/{kind}/{id}.json"),
            ]
        );
        let tracks = links.segment(Edition::video(), "main").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[1].format.as_deref(), Some("srt"));
    }
}

#[test]
fn alternate_namespace_requires_explicit_kitsu_support_and_caption_consent_is_separate() {
    let doc = json!({"resources":[
        {"name":"stream", "types":["series","movie"], "idPrefixes":["kitsu:"]},
        {"name":"subtitles", "types":["series"], "idPrefixes":["tt"]}
    ]});
    let episode = "kitsu:44:2";
    assert_eq!(
        resource_type(&doc, "stream", "anime", episode),
        Some("series")
    );
    assert_eq!(
        resource_type(&doc, "stream", "anime", "kitsu:44"),
        Some("movie")
    );
    assert_eq!(resource_type(&doc, "subtitles", "anime", episode), None);
    let unrelated = json!({"resources":["stream"], "types":["series"]});
    assert_eq!(resource_type(&unrelated, "stream", "anime", episode), None);
}

#[test]
fn configuration_denial_is_typed_and_precedes_stream_request() {
    let result = resolve_with(
        MANIFEST,
        "tt12",
        "movie",
        None,
        ORIGINS,
        &mut Links::default(),
        |_, path| {
            assert_eq!(path, "/region/manifest.json");
            Ok(json!({
                "resources":["stream"],
                "types":["movie"],
                "behaviorHints":{"configurationRequired":true}
            }))
        },
    );
    assert_eq!(result, Err(Failure::Authentication));
}

#[test]
fn unavailable_optional_subtitles_keep_playable_variants_and_embedded_captions() {
    let mut links = Links::default();
    resolve_with(
        MANIFEST,
        "tt12",
        "movie",
        None,
        ORIGINS,
        &mut links,
        |_, path| match path {
            "/region/manifest.json" => Ok(json!({
                "resources":["stream","subtitles"],"types":["movie"]
            })),
            "/region/stream/movie/tt12.json" => Ok(json!({"streams":[
                {"url":"https://media.test/low.mp4","quality":"480p",
                 "subtitles":[{"lang":"en","url":"https://media.test/caption.vtt"}]},
                {"url":"https://media.test/manifest","mimeType":"application/dash+xml"},
                {"url":"https://media.test/high.m3u8","name":"Server 1080p"}
            ]})),
            "/region/subtitles/movie/tt12.json" => Err(Failure::Network),
            _ => panic!("unexpected request"),
        },
    )
    .unwrap();
    let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
    assert_eq!(tracks.len(), 4);
    assert_eq!(tracks[0].label, "480p");
    assert_eq!(tracks[1].format.as_deref(), Some("dash"));
    assert_eq!(tracks[2].label, "1080p");
    assert!(tracks[1].adaptive && tracks[2].adaptive);
    assert_eq!(tracks[3].kind, "subtitle");
    assert_eq!(tracks[3].language.as_deref(), Some("en"));
    assert!(tracks.iter().all(|t| !t.download && !t.cast));
}

#[test]
fn eligibility_and_collection_agree_on_invalid_and_unsupported_rows() {
    let mut rows = vec![
        json!({"url":"https://media.test.other.test/a.mp4"}),
        json!({"url":"http://media.test/a.mp4"}),
        json!({"url":"https://user@media.test/a.mp4"}),
        json!({"url":"https://media.test/a.mp4","drm":true}),
        json!({"url":"https://media.test/a.mp4","behaviorHints":{"proxyHeaders":{}}}),
        json!({"url":"https://media.test/a.mp4","infoHash":"opaque"}),
        json!({"url":"https://media.test/page.html"}),
        json!({"url":"https://media.test/en.vtt"}),
    ];
    assert!(!renditions::offered(&rows, ORIGINS));
    let mut links = Links::default();
    assert_eq!(
        renditions::collect(&rows, &[], ORIGINS, &mut links),
        Err(Failure::Unavailable)
    );
    rows.push(json!({"url":"https://media.test/video.webm", "resolution":"1280x720"}));
    assert!(renditions::offered(&rows, ORIGINS));
    renditions::collect(&rows, &[], ORIGINS, &mut links).unwrap();
    let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].height, Some(720));
}

#[test]
fn rotating_media_urls_preserve_selection_keys_and_never_appear_in_labels() {
    let choice = |path: &str| {
        let mut links = Links::default();
        let stream = json!({
            "id":"HD", "url":format!("https://media.test/{path}.mp4"),
            "title":format!("1080p https://media.test/{path}.mp4"), "language":"es"
        });
        renditions::collect(&[stream.clone(), stream], &[], ORIGINS, &mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].label, "1080p");
        tracks.into_iter().next().unwrap().key
    };
    assert_eq!(choice("first"), choice("second"));
}

#[test]
fn anime_mapping_uses_the_exact_catalog_target_when_only_imdb_is_supported() {
    for (native, mapped, kind) in [
        ("kitsu:44", "tt31", "movie"),
        ("kitsu:44:27", "tt52:3:8", "series"),
    ] {
        let mut requests = Vec::new();
        resolve_with(
            MANIFEST,
            native,
            "anime",
            Some(mapped),
            ORIGINS,
            &mut Links::default(),
            |_, path| {
                requests.push(path.to_owned());
                match requests.len() {
                    1 => Ok(json!({"resources":["stream"],"types":[kind],"idPrefixes":["tt"]})),
                    2 => Ok(json!({"streams":[{"url":"https://media.test/film.mp4"}]})),
                    _ => panic!("unexpected additional lookup"),
                }
            },
        )
        .unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1], format!("/region/stream/{kind}/{mapped}.json"));
    }
}

#[test]
fn native_kitsu_stream_and_mapped_imdb_subtitles_are_selected_independently() {
    let mut links = Links::default();
    resolve_with(
        MANIFEST,
        "kitsu:44:27",
        "anime",
        Some("tt52:3:8"),
        ORIGINS,
        &mut links,
        |_, path| match path {
            "/region/manifest.json" => Ok(json!({"resources":[
                {"name":"stream","types":["anime","series"],"idPrefixes":["tt","kitsu:"]},
                {"name":"subtitles","types":["series"],"idPrefixes":["tt"]}
            ]})),
            "/region/stream/anime/kitsu:44:27.json" => {
                Ok(json!({"streams":[{"url":"https://media.test/story.mp4"}]}))
            }
            "/region/subtitles/series/tt52:3:8.json" => {
                Ok(json!({"subtitles":[{"url":"https://media.test/en.vtt","lang":"en"}]}))
            }
            _ => panic!("wrong target"),
        },
    )
    .unwrap();
    let tracks = links.segment(Edition::anime(), "main").unwrap().tracks;
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[1].kind, "subtitle");
}

#[test]
fn a_denied_or_unavailable_native_stream_does_not_trigger_a_mapped_retry() {
    for reason in [Failure::Permission, Failure::Unavailable] {
        let mut calls = 0;
        let result = resolve_with(
            MANIFEST,
            "kitsu:44:27",
            "anime",
            Some("tt52:3:8"),
            ORIGINS,
            &mut Links::default(),
            |_, path| {
                calls += 1;
                match path {
                    "/region/manifest.json" => Ok(json!({
                        "resources":["stream","subtitles"],
                        "types":["series"],
                        "idPrefixes":["kitsu:","tt"]
                    })),
                    "/region/stream/series/kitsu:44:27.json" => Err(reason),
                    _ => panic!("unexpected fallback"),
                }
            },
        );
        assert_eq!(result, Err(reason));
        assert_eq!(calls, 2);
    }
}

#[test]
fn only_matching_explicit_imdb_targets_are_considered() {
    for (kind, native, mapped) in [
        ("anime", "kitsu:44:27", "tt52"),
        ("anime", "kitsu:44", "tt52:3:8"),
        ("anime", "kitsu:44:27", "tt52:3"),
        ("anime", "kitsu:44:27", "tt52:3:8/other"),
        ("series", "tt31:1:4", "tt52:3:8"),
    ] {
        let result = resolve_with(
            MANIFEST,
            native,
            kind,
            Some(mapped),
            ORIGINS,
            &mut Links::default(),
            |_, _| panic!("unexpected request"),
        );
        assert_eq!(result, Err(Failure::InvalidResponse));
    }
}

#[test]
fn optional_subtitles_only_use_their_selected_namespace_and_lifetime() {
    for stale in [true, false] {
        let mut links = Links::default();
        resolve_with(
            MANIFEST,
            "kitsu:44:2",
            "anime",
            Some("tt12:2:4"),
            ORIGINS,
            &mut links,
            |_, path| match path {
                "/region/manifest.json" => Ok(json!({"resources":[
                    {"name":"stream","types":["anime"],"idPrefixes":["kitsu:"]},
                    {"name":"subtitles","types":["series"],"idPrefixes":["tt"]}
                ]})),
                "/region/stream/anime/kitsu:44:2.json" => Ok(json!({"streams":[{
                    "url":"https://media.test/hd.m3u8","quality":"720p","lang":"ja","edition":"Sub",
                    "subtitles":[{"lang":"fr","url":"https://media.test/inline.vtt"}]
                }]})),
                "/region/subtitles/series/tt12:2:4.json" => Ok(json!({
                    "videoId": if stale {"tt12:2:3"} else {"tt12:2:4"},
                    "expiresAt": 4102444800_u64,
                    "subtitles": [
                        {"videoId":"kitsu:44:2","lang":"es","url":"https://media.test/wrong.vtt"},
                        {"videoId":"tt12:2:4","lang_code":"en","label":"English SDH","edition":"Sub",
                            "expires_at":4102444700_u64,"url":"https://media.test/right.vtt"}
                    ]
                })),
                _ => panic!("unexpected request"),
            },
        )
        .unwrap();
        let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
        assert_eq!(tracks.len(), if stale { 2 } else { 3 });
        let video = &tracks[0];
        assert_eq!(video.label, "720p");
        assert_eq!(video.language.as_deref(), Some("ja"));
        assert!(video.adaptive);
        assert!(tracks.iter().any(|t| t.language.as_deref() == Some("fr")));
        if !stale {
            let added = tracks.iter().find(|t| t.label == "English SDH").unwrap();
            assert_eq!(added.language.as_deref(), Some("en"));
            assert_eq!(added.edition.as_deref(), Some("Sub"));
            assert_eq!(added.expires_at, Some(4102444700));
        }
    }
}

#[test]
fn restricted_or_unmatched_subtitle_rows_cannot_authorize_a_whole_cut() {
    for restriction in [
        json!({"videoId":"tt12", "video_id":"tt34"}),
        json!({"videoSize":32}),
        json!({"behaviorHints":{"videoHash":"other"}}),
        json!({"expiresAt":0}),
        json!({"authenticationRequired":true}),
    ] {
        let result =
            super::subtitles_with(
                MANIFEST,
                "tt12",
                "movie",
                None,
                ORIGINS,
                |_, path| match path {
                    "/region/manifest.json" => {
                        Ok(json!({"resources":["subtitles"], "types":["movie"]}))
                    }
                    "/region/subtitles/movie/tt12.json" => {
                        let mut row = restriction.clone();
                        row["url"] = json!("https://media.test/one.vtt");
                        Ok(json!({"subtitles":[row]}))
                    }
                    _ => panic!("unexpected request"),
                },
            );
        assert!(matches!(result, Err(Failure::Unavailable)));
    }
}

#[test]
fn independent_captions_use_only_a_reviewed_manifest_and_the_exact_episode() {
    for (kind, id, mapped, path) in [
        ("movie", "tt12", None, "/region/subtitles/movie/tt12.json"),
        (
            "series",
            "tt12:2:4",
            None,
            "/region/subtitles/series/tt12:2:4.json",
        ),
        (
            "anime",
            "kitsu:44:2",
            Some("tt12:2:4"),
            "/region/subtitles/series/tt12:2:4.json",
        ),
    ] {
        let mut requests = vec![];
        let tracks = super::subtitles_with(
            MANIFEST, id, kind, mapped, ORIGINS,
            |origin, route| {
                assert_eq!(origin, SERVICE);
                requests.push(route.to_owned());
                match route {
                    "/region/manifest.json" => Ok(json!({"resources":["subtitles"], "types":["movie","series"], "idPrefixes":["tt"]})),
                    r if r == path => Ok(json!({"subtitles":[
                        {"lang":"en","url":"https://media.test/text.vtt"},
                        {"lang":"en","url":"https://media.test/text.vtt"},
                        {"lang":"de","url":"https://other.test/no.srt"},
                        {"lang":"es","url":"https://media.test/file.exe"},
                        {"lang":"fr","url":"https://media.test/other.srt","server":"wrong"},
                        {"lang":"fa","url":"https://media.test/text.srt"}
                    ]})),
                    _ => panic!("unexpected request"),
                }
            },
        ).unwrap();
        assert_eq!(requests, ["/region/manifest.json", path]);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].language.as_deref(), Some("en"));
        assert_eq!(tracks[1].language.as_deref(), Some("fa"));
        assert!(
            tracks
                .iter()
                .all(|t| t.kind == "subtitle" && !t.download && !t.cast)
        );
    }
}

#[test]
fn independent_captions_never_fall_back_to_stream_or_invent_an_episode() {
    for doc in [
        json!({"resources":["stream"],"types":["series"]}),
        json!({"resources":["subtitles"],"types":["series"],"idPrefixes":["tt"]}),
        json!({"resources":["subtitles"],"types":["anime"],"authenticationRequired":true}),
    ] {
        let result =
            super::subtitles_with(MANIFEST, "kitsu:1:2", "anime", None, ORIGINS, |_, path| {
                assert_eq!(path, "/region/manifest.json");
                Ok(doc.clone())
            });
        assert!(matches!(
            result,
            Err(Failure::Unavailable | Failure::Authentication)
        ));
    }
    for id in ["tt12:0:2", "tt12:1:../../3", "tt12:2"] {
        assert!(
            super::subtitles_with(MANIFEST, id, "series", None, ORIGINS, |_, _| panic!(
                "unexpected request"
            ))
            .is_err()
        );
    }
}

#[test]
fn stream_and_separate_captions_keep_their_own_resource_identity() {
    let mut links = Links::default();
    resolve_with(
        MANIFEST,
        "kitsu:44:27",
        "anime",
        Some("tt52:3:8"),
        ORIGINS,
        &mut links,
        |_, path| match path {
            "/region/manifest.json" => Ok(json!({"resources":[
                {"name":"stream","types":["anime"],"idPrefixes":["kitsu:"]},
                {"name":"subtitles","types":["series"],"idPrefixes":["tt"]}
            ]})),
            "/region/stream/anime/kitsu:44:27.json" => Ok(json!({
                "videoId":"kitsu:44:27",
                "expiresAt": 2100000000,
                "streams":[
                    {"url":"https://media.test/other.mp4","videoId":"tt52:3:8"},
                    {"url":"https://media.test/story.mp4","subtitles":[
                        {"lang":"de","url":"https://media.test/other.vtt","videoId":"tt52:3:8"},
                        {"lang":"es","url":"https://media.test/es.vtt","behaviorHints":{"video_id":"kitsu:44:27"}}
                    ]}
                ],
                "subtitles":[{"lang":"pl","video_id":"kitsu:44:28","url":"https://media.test/pl.vtt"}]
            })),
            "/region/subtitles/series/tt52:3:8.json" => Ok(json!({
                "expiresAt": 2110000000,
                "subtitles":[
                    {"lang":"de","video_id":"kitsu:44:27","url":"https://media.test/de.vtt"},
                    {"lang":"en","videoId":"tt52:3:8","url":"https://media.test/en.vtt"}
                ]
            })),
            _ => panic!("unexpected resource"),
        },
    )
    .unwrap();
    let tracks = links.segment(Edition::anime(), "main").unwrap().tracks;
    assert_eq!(tracks.len(), 3);
    assert_eq!(
        tracks[0].url.as_deref(),
        Some("https://media.test/story.mp4")
    );
    assert_eq!(tracks[0].expires_at, Some(2100000000));
    let mut captions: Vec<_> = tracks[1..]
        .iter()
        .map(|t| (t.language.as_deref(), t.expires_at))
        .collect();
    captions.sort();
    assert_eq!(
        captions,
        [
            (Some("en"), Some(2110000000)),
            (Some("es"), Some(2100000000))
        ]
    );
}
