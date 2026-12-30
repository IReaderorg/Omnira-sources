// SPDX-License-Identifier: Apache-2.0
use super::*;
use serde_json::json;

const MANIFEST: &str = "https://service.test/region/manifest.json";

fn request(target: &str) -> Request {
    Request {
        work_key: format!("links.v1.svc.{target}"),
        ..Default::default()
    }
}

#[test]
fn selected_episode_loads_only_advertised_streams_and_scoped_inline_captions() {
    let req = request("2.series.tt0000001.2.3");
    let origins = [
        "https://service.test".to_string(),
        "https://media.test".to_string(),
    ];
    let mut calls = vec![];
    let page = selected(&req, MANIFEST, &origins, |url| {
        calls.push(url.to_owned());
        Ok(if url == MANIFEST {
            json!({"resources":[{"name":"stream","types":["series"],"idPrefixes":["tt"]},"subtitles"]})
        } else {
            json!({"videoId":"tt0000001:2:3","expiresAt":2100001200u64,"streams":[
                {"url":"https://media.test/one.mp4","name":"1080p","languages":[{"name":"Hindi"}],
                 "seekable":true,"expiresAt":2100000000u64,"subtitles":[
                     {"url":"https://media.test/c.vtt","lang":"English","expiresAt":2100005000u64},
                     {"url":"https://media.test/stale.vtt","lang":"Tamil","episode":2},
                     {"url":"https://media.test/file.vtt","lang":"Hindi","edition":"alternate"}
                 ]},
                {"url":"https://media.test/private.mp4","behaviorHints":{"proxyHeaders":{}}},
                {"url":"https://media.test.invalid/outside.mp4"},
                {"url":"https://media.test/two.m3u8","quality":"720p","lang":"ta","videoId":"tt0000001:2:3"},
                {"url":"https://media.test/other.mp4","videoId":"tt0000001:2:4"},
                {"url":"https://media.test/blocked.mp4","drm":true},
                {"url":"https://media.test/private.mp4?ticket=excluded"},
                {"externalUrl":"https://outside.test/post"},{"infoHash":"excluded"}
            ],"subtitles":[{"url":"https://outside.test/c.srt","lang":"es"}]})
        }.to_string())
    }).expect("public selected tracks");
    assert_eq!(
        calls,
        [
            MANIFEST,
            "https://service.test/region/stream/series/tt0000001:2:3.json"
        ]
    );
    assert_eq!(page.work.key, req.work_key);
    let tracks = &page.work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[0].label, "1080p");
    assert!(tracks[0].seekable);
    assert_eq!(tracks[0].language.as_deref(), Some("hi"));
    assert_eq!(tracks[1].label, "720p");
    assert!(tracks[1].adaptive);
    assert_eq!(tracks[1].language.as_deref(), Some("ta"));
    assert_eq!(tracks[2].kind, "subtitle");
    assert_eq!(tracks[2].language.as_deref(), Some("en"));
    assert_eq!(tracks[0].expires_at, Some(2100000000));
    assert_eq!(tracks[1].expires_at, Some(2100001200));
    assert_eq!(tracks[2].expires_at, tracks[0].expires_at);
    assert!(
        tracks
            .iter()
            .all(|t| !t.download && !t.cast && t.deferred_key.is_none())
    );
}

#[test]
fn a_stale_or_inaccessible_stream_reply_never_loads_a_fallback_service() {
    let req = request("1.series.tt0000001.2.3");
    for (bad, expected) in [
        (json!({"videoId":"tt0000001:2:4"}), Failure::Stale),
        (json!({"imdbId":"tt0000002"}), Failure::Stale),
        (json!({"season":2,"episode":4}), Failure::Stale),
        (json!({"expiresAt":"unreadable"}), Failure::InvalidResponse),
        (json!({"error":{"code":429}}), Failure::RateLimited),
        (
            json!({"authenticationRequired":true}),
            Failure::Authentication,
        ),
    ] {
        let mut calls = 0;
        let result = selected(&req, MANIFEST, &["https://service.test".into()], |url| {
            calls += 1;
            if calls == 1 {
                assert_eq!(url, MANIFEST);
                return Ok(json!({"resources":["stream"],"types":["series"]}).to_string());
            }
            assert_eq!(
                url,
                "https://service.test/region/stream/series/tt0000001:2:3.json"
            );
            let mut reply = bad.clone();
            reply["streams"] = json!([{"url":"https://service.test/player.mp4"}]);
            Ok(reply.to_string())
        });
        assert!(matches!(result,Err(error) if error==expected));
        assert_eq!(calls, 2);
    }
}

#[test]
fn movie_resource_cannot_use_another_slot_kind_manifest_or_subtitle_lookup() {
    let origins = ["https://service.test".to_string()];
    let movie = request("1.movie.tt0000001");
    for target in [
        "3.movie.tt0000001",
        "1.subtitles.movie.tt0000001",
        "1.series.tt0000001.0.2",
        "1.movie.tt0000001.1.1",
    ] {
        assert!(selected(&request(target), MANIFEST, &origins, |_| panic!("no fetch")).is_err());
    }
    assert!(
        selected(
            &movie,
            "https://service.test.invalid/manifest.json",
            &origins,
            |_| panic!("no fetch")
        )
        .is_err()
    );
    for doc in [
        json!({"resources":["subtitles"],"types":["movie"]}),
        json!({"resources":["stream"],"types":["series"]}),
        json!({"resources":[{"name":"stream","idPrefixes":["kitsu"]}],"types":["movie"]}),
        json!({"resources":["stream"],"types":["movie"],"authenticationRequired":true}),
        json!({"resources":["stream"],"types":["movie"],"behaviorHints":{"adult":true}}),
        json!({"resources":[{"name":"stream","private":true}],"types":["movie"]}),
    ] {
        let mut calls = 0;
        assert!(
            selected(&movie, MANIFEST, &origins, |url| {
                calls += 1;
                assert_eq!(url, MANIFEST);
                Ok(doc.to_string())
            })
            .is_err()
        );
        assert_eq!(calls, 1);
    }
    let page = selected(&movie, MANIFEST, &origins, |url| {
        Ok(match url {
            MANIFEST => json!({"resources":["stream"],"types":["movie"]}),
            "https://service.test/region/stream/movie/tt0000001.json" =>
                json!({"streams":[{"url":"https://service.test/title.mp4","languages":["Hindi","English"]}]}),
            _ => panic!("unexpected request"),
        }.to_string())
    }).expect("movie");
    assert_eq!(page.work.kind, "movie");
    let track = &page.work.parts[0].segments[0].tracks[0];
    assert_eq!(track.edition.as_deref(), Some("Multi"));
    assert!(track.language.is_none());
}

#[test]
fn distinct_approved_hosts_keep_same_quality_choices_through_url_changes() {
    let origins = [
        "https://service.test".to_owned(),
        "https://media.test".to_owned(),
    ];
    let track = |url: &str| {
        rendition(
            &json!({"url":url,"quality":"1080p","languages":["Tamil"]}),
            "tt0000001",
            &origins,
        )
        .expect("public rendition")
    };
    let first = track("https://media.test/one.mp4");
    let second = track("https://service.test/two.mp4");
    assert_ne!(first.key, second.key);
    assert_eq!(first.key, track("https://media.test/renewed.mp4").key);
    assert_eq!(first.language.as_deref(), Some("ta"));
    assert_eq!(first.server.as_deref(), Some("media.test"));
}
