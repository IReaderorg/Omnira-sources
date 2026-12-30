use super::*;
use omnira_source_sdk::templates::media::{Edition, season};
use serde_json::json;

#[test]
fn mixed_catalog_needs_a_verified_key_and_an_available_server() {
    let ed = Edition::series();
    let group = season("season", "Season", Some(2));
    let mut work = ed.work(
        "article",
        "Title",
        vec![
            ed.part_in(
                &group,
                "known",
                "First",
                Some("1"),
                vec![Default::default()],
            ),
            ed.part_in(&group, "missing", "Second", Some("2"), vec![]),
            ed.part_in(
                &group,
                "other",
                "Third",
                Some("3"),
                vec![Default::default()],
            ),
        ],
    );
    work.kind = "mixed".into();
    work.collections = vec![group];
    advertise_imdb(&mut work, "tt1234567", &[1], None).expect("unbound");
    assert!(work.parts.iter().all(|part| part.metadata.is_empty()));
    let keys = BTreeSet::from(["known".into(), "missing".into()]);
    advertise_imdb(&mut work, "tt1234567", &[1], Some(&keys)).expect("bound");
    assert_eq!(
        work.parts[0].metadata[subtitles::METADATA].values["slot1"],
        "series.tt1234567.2.1"
    );
    assert!(work.parts[1..].iter().all(|part| part.metadata.is_empty()));
}

#[test]
fn index_uses_episode_coordinates_and_keeps_specials_and_legacy_slots_untouched() {
    let ed = Edition::series();
    let group = season("new-season", "Latest", Some(8));
    let special = season("special", "Special", Some(0));
    let mut work = ed.work(
        "test",
        "Test",
        vec![
            ed.part_in(&group, "part", "First", Some("2"), vec![]),
            ed.part_in(&special, "other", "Special", Some("1"), vec![]),
            ed.part("unscoped", "Season 1 Episode 5", vec![]),
        ],
    );
    work.collections = vec![group, special];
    advertise_imdb(&mut work, "tt007", &[], None).expect("legacy");
    assert!(work.parts.iter().all(|p| p.metadata.is_empty()));
    advertise_imdb(&mut work, "tt007", &[1, 2], None).expect("index");
    let bound = &work.parts[0].metadata[subtitles::METADATA].values;
    assert_eq!(bound["slot1"], "series.tt007.8.2");
    assert_eq!(bound["slot2"], "series.tt007.8.2");
    assert!(work.parts[1..].iter().all(|p| p.metadata.is_empty()));
}

#[test]
fn targets_are_bound_to_the_source_namespace_and_explicit_positive_episode() {
    for invalid in [
        "svc.0.subtitles.movie.tt1",
        "svc.1.subtitles.series.tt1.0.1",
        "svc.2.subtitles.series.tt1.2",
        "svc.1.subtitles.series.tt1.2.1.alt.tt3",
        "svc.1.subtitles.movie.tt1.2",
        "svc.1.subtitles.movie.tt1?secret",
        "svc.2.subtitles.anime.kitsu.123.1",
    ] {
        assert!(target(Ids::Imdb, invalid).is_err());
    }
    assert!(target(Ids::Kitsu, "svc.1.subtitles.series.tt1.1.2").is_err());
    assert_eq!(
        target(Ids::Kitsu, "svc.1.subtitles.anime.kitsu.123.7").expect("map"),
        ("anime", "kitsu:123:7".into())
    );
}

#[test]
fn kitsu_needs_a_specific_prefix_to_use_a_series_resource() {
    let doc = json!({"resources":["subtitles"], "types":["series"]});
    assert!(!offers(&doc, "series", "kitsu:42:4"));
    let doc = json!({"resources":[{"name":"subtitles","idPrefixes":["kitsu"]}],"types":["series"]});
    assert!(offers(&doc, "series", "kitsu:42:4"));
    let doc = json!({"resources":[{"name":"subtitles","types":["series"]}],"types":["movie"], "idPrefixes":["tt"]});
    assert!(!offers(&doc, "series", "tt123:2:3"));
    assert!(!offers(&doc, "movie", "tt123"));
}

#[test]
fn caption_limits_apply_to_the_requested_episode_and_each_valid_translation() {
    let target = "kitsu:42:4";
    let tracks = lookup(
        "https://svc.test/manifest.json",
        &["https://svc.test".to_owned()],
        "anime",
        target,
        |url| {
            Ok(if url.ends_with("/manifest.json") {
                json!({"resources":["subtitles"],"types":["series"],"idPrefixes":["kitsu"]})
            } else {
                assert_eq!(url, "https://svc.test/subtitles/series/kitsu:42:4.json");
                json!({
                    "videoId":target,"expiresAt":4102444900_u64,
                    "behaviorHints":{"expires_at":4102444800_u64},
                    "subtitles":[
                        {"lang":"en","url":"https://svc.test/en.vtt","behaviorHints":{"video_id":"kitsu:42:5"}},
                        {"lang":"en","url":"https://svc.test/en.vtt","id":"translation-1","videoId":target},
                        {"lang":"es","url":"https://svc.test/es.srt","expires_at":4102444700_u64},
                        {"lang":"de","url":"https://svc.test/de.srt","behaviorHints":{"server":"mirror"}},
                        {"lang":"fr","url":"https://svc.test/fr.srt","behaviorHints":{"expiresAt":"bad"}}
                    ]
                })
            }.to_string())
        },
    ).expect("valid translations");
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].expires_at, Some(4102444800));
    assert_eq!(tracks[1].expires_at, Some(4102444700));
}

#[test]
fn subtitle_envelopes_cannot_silently_drop_conflicting_scope_or_lifetime() {
    let id = "tt123:1:2";
    for value in [
        json!({"videoId":id, "video_id":"tt123:1:3"}),
        json!({"behaviorHints":{"videoId":"tt123:2:2"}}),
        json!({"server":"mirror"}),
        json!({"behaviorHints":{"filename":"another.mkv"}}),
        json!({"behaviorHints":{"edition":"dubbed"}}),
        json!({"expiresAt":0}),
        json!({"expiresAt":null,"expires_at":4102444800_u64}),
    ] {
        assert!(caption_scope(&value, id, None).is_err());
    }
}

#[test]
fn selected_service_cannot_add_an_origin_a_stream_or_an_unrelated_cut() {
    let origins = [
        "https://svc.test".to_owned(),
        "https://files.test".to_owned(),
    ];
    let manifest = "https://svc.test/region/manifest.json";
    let mut requests = Vec::new();
    let tracks = lookup(manifest, &origins, "series", "tt123:4:2", |url| {
        requests.push(url.to_owned());
        Ok(if url == manifest {
            json!({"resources":["subtitles","stream"],"types":["series"],"idPrefixes":["tt"]})
        } else {
            json!({"subtitles":[
                {"url":"https://files.test/en.vtt","lang":"English"},
                {"url":"https://files.test/en.vtt","lang":"en"},
                {"url":"https://files.test/en2.srt","lang":"en"},
                {"url":"https://files.test.other.test/de.vtt","lang":"de"},
                {"url":"https://files.test/protected.srt","lang":"es","drm":true},
                {"url":"https://files.test/login.srt","lang":"es","authenticationRequired":true},
                {"url":"https://files.test/other.srt","lang":"es","videoId":"tt123:4:3"},
                {"url":"https://files.test/movie.srt","lang":"it","edition":"alternate"},
                {"url":"https://files.test/c.vtt","lang":"ru","headers":{"Cookie":"fake"}},
                {"url":"https://files.test/video.mp4","lang":"it"}
            ]})
        }
        .to_string())
    })
    .expect("approved subtitle choices");
    assert_eq!(
        requests,
        [
            manifest,
            "https://svc.test/region/subtitles/series/tt123:4:2.json"
        ]
    );
    assert_eq!(tracks.len(), 2);
    assert_ne!(tracks[0].key, tracks[1].key);
    assert!(
        tracks
            .iter()
            .all(|t| t.language.as_deref() == Some("en") && !t.cast && !t.download)
    );
}

#[test]
fn rejected_service_never_falls_through_to_video_or_another_slot() {
    let origins = ["https://svc.test".to_string()];
    assert!(
        lookup(
            "https://svc.test.evil.test/manifest.json",
            &origins,
            "movie",
            "tt123",
            |_| panic!("unexpected request")
        )
        .is_err()
    );
    for doc in [
        json!({"resources":["stream"],"types":["movie"]}),
        json!({"configurationRequired":true}),
        json!({"resources":["subtitles"],"types":["series"]}),
        json!({"error":{"code":429}}),
    ] {
        let mut count = 0;
        assert!(
            lookup(
                "https://svc.test/manifest.json",
                &origins,
                "movie",
                "tt123",
                |_| {
                    count += 1;
                    Ok(doc.to_string())
                }
            )
            .is_err()
        );
        assert_eq!(count, 1);
    }
}
