// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use serde_json::json;

#[test]
fn offline_catalog_and_approved_listings_are_independent_of_setup() {
    for (key, meta) in [
        ("meta/movie/tt01.json", json!({"name":"Film"})),
        ("meta/series/tt02.json", json!({"videos":[{"id":"tt02:2:1","season":2,"episode":1}]})),
        ("anime/12/", json!({"videos":[{"id":"kitsu:12:9","episode":9}]})),
    ] {
        let request = Request { work_key: key.into(), ..Request::default() };
        let offline = index(&request, false).unwrap().work;
        assert!(offline.parts.is_empty());
        let title = Title::parse(key).unwrap();
        let listed = build_index(title, &meta, &[], true).unwrap().work;
        assert_eq!(offline.key, listed.key);
        assert_eq!(offline.title, listed.title);
        assert_eq!(offline.kind, listed.kind);
        assert_eq!(listed.parts.len(), 1);
        assert!(listed.parts[0].segments.is_empty());
        assert!(matches!(build_index(title, &meta, &[], false), Err(Failure::Unavailable)));
    }
}

#[test]
fn season_and_episode_coordinates_survive_reordering_and_bad_rows() {
    let title = Title::parse("meta/series/tt123.json").unwrap();
    let meta = json!({"videos":[
        {"id":"tt123:2:1","season":2,"episode":1,"name":"Third"},
        {"id":"tt124:1:7","season":1,"episode":7},
        {"id":"tt123:1:8","season":1,"episode":9},
        {"id":"tt123:1:1","season":1,"episode":1,"name":"First"},
        {"id":"tt123:1:1","season":1,"episode":1,"name":"Duplicate"},
        {"id":"tt123:1:2","season":"1","number":"2"}
    ]});
    let services = [(2, "player.test".to_owned())];
    let work = build_index(title, &meta, &services, true).unwrap().work;
    let keys: Vec<_> = work.parts.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["s1-e1", "s1-e2", "s2-e1"]);
    assert_eq!(work.collections.len(), 2);
    let server = &work.parts[2].segments[0].tracks[0];
    assert_eq!(server.deferred_key.as_deref(), Some("links.v1.svc.2.series.tt123.2.1"));
    assert!(server.url.is_none() && !server.cast && !server.download);
}

#[test]
fn direct_tracks_are_resolved_by_identity_and_never_serialize_transport_urls_in_the_index() {
    let title = Title::parse("meta/series/tt123.json").unwrap();
    let row = json!({"videos":[
        {"id":"tt123:1:2", "season":1, "episode":2, "streams":[
            {"url":"https://unreviewed.test/hd.mp4"}
        ]},
        {"id":"tt123:1:1", "season":1, "episode":1, "streams":[
            {"url":format!("{}/hd.mp4?expires=99", catalog::META)}
        ]}
    ]});
    let work = build_index(title, &row, &[], true).unwrap().work;
    let server = &work.parts[0].segments[0].tracks[0];
    assert_eq!(server.deferred_key.as_deref(), Some("links.v1.direct.series.tt123.1.1"));
    assert!(server.url.is_none());
    assert!(work.parts[1].segments.is_empty());
    assert!(inline(title, "tt123:1:1", &row).is_ok());
    assert!(matches!(inline(title, "tt123:1:2", &row), Err(Failure::Stale)));
    assert!(matches!(inline(title, "tt123:2:1", &row), Err(Failure::Stale)));
}

#[test]
fn anime_requires_explicit_imdb_episode_mapping() {
    let title = Title::parse("anime/25/").unwrap();
    let meta = json!({"imdb_id":"tt701", "videos":[
        {"id":"kitsu:25:4","episode":4,"imdbSeason":3,"imdbEpisode":6},
        {"id":"kitsu:25:5","episode":5,"imdbSeason":3},
        {"id":"kitsu:26:1","episode":1}
    ]});
    let work = build_index(title, &meta, &[(1, "player.test".into())], true).unwrap().work;
    assert_eq!(work.parts.len(), 2);
    let handle = |idx: usize| work.parts[idx].segments[0].tracks[0].deferred_key.clone().unwrap();
    assert_eq!(handle(0), "links.v1.svc.1.anime.kitsu.25.4.alt.tt701.3.6");
    assert_eq!(handle(1), "links.v1.svc.1.anime.kitsu.25.5");
}

#[test]
fn long_seasons_use_a_stable_catalog_continuation() {
    let title = Title::parse("meta/series/tt40.json").unwrap();
    let videos: Vec<_> = (1..=310).rev().map(|n| json!({"season":1,"episode":n})).collect();
    let meta = json!({"videos":videos});
    let catalog = || build_index(title, &meta, &[], true).unwrap();
    let first = window(catalog(), None).unwrap();
    assert_eq!(first.work.parts.len(), 256);
    let next = window(catalog(), first.next_cursor.as_deref()).unwrap();
    assert_eq!(next.work.parts[0].key, "s1-e257");
    assert_eq!(next.work.parts.len(), 54);
    assert_eq!(next.work.collections.len(), 1);
    assert!(next.next_cursor.is_none());
    assert!(matches!(window(catalog(), Some("256.s1-e15")), Err(Failure::Stale)));
}

#[test]
fn service_handles_never_borrow_a_catalog_origin() {
    let request = Request {
        work_key: "links.v1.svc.1.movie.tt123".into(),
        ..Request::default()
    };
    let handle = request.playback_links().unwrap().unwrap();
    assert!(matches!(resolve(&request, handle), Err(Failure::Permission)));
}
