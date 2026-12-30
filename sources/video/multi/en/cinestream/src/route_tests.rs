// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use serde_json::json;

#[test]
fn offline_catalog_and_approved_listings_are_independent_of_setup() {
    for (key, meta) in [
        ("meta/movie/tt01.json", json!({"name":"Film"})),
        (
            "meta/series/tt02.json",
            json!({"videos":[{"id":"tt02:2:1","season":2,"episode":1}]}),
        ),
        (
            "anime/12/",
            json!({"videos":[{"id":"kitsu:12:9","episode":9}]}),
        ),
    ] {
        let request = Request {
            work_key: key.into(),
            ..Request::default()
        };
        let offline = index(&request, false).unwrap().work;
        assert!(offline.parts.is_empty());
        let title = Title::parse(key).unwrap();
        let listed = index_page(title, &meta, &[], true, false, None)
            .unwrap()
            .work;
        assert_eq!(offline.key, listed.key);
        assert_eq!(offline.title, listed.title);
        assert_eq!(offline.kind, listed.kind);
        assert_eq!(listed.parts.len(), 1);
        assert!(listed.parts[0].segments.is_empty());
        assert!(matches!(
            index_page(title, &meta, &[], false, false, None),
            Err(Failure::Unavailable)
        ));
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
    let work = index_page(title, &meta, &services, true, false, None)
        .unwrap()
        .work;
    let keys: Vec<_> = work.parts.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["s1-e1", "s1-e2", "s2-e1"]);
    assert_eq!(work.collections.len(), 2);
    let server = &work.parts[2].segments[0].tracks[0];
    assert_eq!(
        server.deferred_key.as_deref(),
        Some("links.v1.svc.2.series.tt123.2.1")
    );
    assert!(server.url.is_none() && !server.cast && !server.download);
}

#[test]
fn native_specials_have_scoped_servers_and_survive_refresh() {
    let title = Title::parse("meta/series/tt123.json").unwrap();
    let special = json!({
        "id":"tt123%3A0%3A2","season":"00","number":2,"type":"episode",
        "streams":[{"url":format!("{}/special.mp4", catalog::META)}]
    });
    let mut meta = json!({"videos":[
        {"id":"tt123:1:2","season":1,"episode":2},
        {"id":"tt123:0:3","season":0,"episode":3,"type":"trailer"},
        {"id":"tt123:0:4","season":0,"episode":4,"number":5},
        {"id":"tt123:0:5","season":0},
        {"id":"tt123:0:6","season":0,"episode":6,"title":"Preview"},
        {"id":"tt456:0:7","season":0,"episode":7},
        {"id":"tt123:0:8","episode":8},
        {"season":0,"episode":9},
        special
    ]});
    let services = [(1, "player.test".to_owned())];
    let work = index_page(title, &meta, &services, true, true, None)
        .unwrap()
        .work;
    assert_eq!(work.parts.len(), 2);
    assert_eq!(work.parts[0].key, "s0-e2");
    assert_eq!(work.parts[1].key, "s1-e2");
    let tracks = &work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 2);
    assert_eq!(
        tracks[0].deferred_key.as_deref(),
        Some("links.v1.direct.series.tt123.0.2")
    );
    assert_eq!(
        tracks[1].deferred_key.as_deref(),
        Some("links.v1.builtin.archive.series.tt123.0.2")
    );
    assert!(inline(title, "tt123:0:2", &meta).is_ok());
    meta["videos"].as_array_mut().unwrap().push(json!({
        "id":"tt123:0:2","season":0,"episode":2,"title":"Other cut"
    }));
    assert!(matches!(
        inline(title, "tt123:0:2", &meta),
        Err(Failure::Stale)
    ));
    let work = index_page(title, &meta, &services, true, true, None)
        .unwrap()
        .work;
    assert_eq!(work.parts.len(), 1);
    assert_eq!(work.parts[0].key, "s1-e2");
}

#[test]
fn season_zero_never_derives_an_absolute_or_cross_service_episode() {
    let anime = Title::parse("anime/25/").unwrap();
    let row = json!({"id":"kitsu:25:6","season":0,"episode":6,"imdbSeason":0,"imdbEpisode":2});
    let ids = Ids::one(Namespace::Imdb, "tt123").unwrap();
    assert_eq!(coordinates(anime, &row), None);
    assert_eq!(anime_mapping(&ids, Some(&row)), None);
    assert!(Selection::target(Kind::Series, "tt123:0:2", None).is_err());
    let parse = |id| Selection::target_for(Kind::Series, id, Some("dub"), Seasons::WithSpecials);
    assert!(
        parse("tt123:00:2")
            .unwrap()
            .matches(&parse("tt123:0:2").unwrap())
    );
    for id in [
        "tt123:0",
        "tt123::2",
        "tt123:0:0",
        "tt123:0:2:1",
        "kitsu:25:2",
    ] {
        assert!(parse(id).is_err());
    }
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
    let work = index_page(title, &row, &[], true, false, None)
        .unwrap()
        .work;
    let server = &work.parts[0].segments[0].tracks[0];
    assert_eq!(
        server.deferred_key.as_deref(),
        Some("links.v1.direct.series.tt123.1.1")
    );
    assert!(server.url.is_none());
    assert!(work.parts[1].segments.is_empty());
    assert!(inline(title, "tt123:1:1", &row).is_ok());
    assert!(matches!(
        inline(title, "tt123:1:2", &row),
        Err(Failure::Stale)
    ));
    assert!(matches!(
        inline(title, "tt123:2:1", &row),
        Err(Failure::Stale)
    ));
}

#[test]
fn work_aliases_and_exact_episode_coordinates_stay_separate() {
    let item = Title::parse("anime/25/").unwrap();
    let meta = json!({"id":"kitsu:25","imdb_id":"tt701","tmdb_id":995,"videos":[
        {"id":"kitsu:25:4","episode":4,"imdb_id":"tt111","imdbSeason":3,"imdbEpisode":6},
        {"id":"kitsu:25:5","episode":5,"imdb_id":"tt701","imdbSeason":3,"imdbEpisode":7},
        {"id":"kitsu:25:6","episode":6,"imdb_id":"tt0","imdbSeason":3,"imdbEpisode":8}
    ]});
    let page = index_page(item, &meta, &[(1, "player.test".into())], true, false, None).unwrap();
    let ids = &page.work.external_ids;
    assert_eq!(ids["kitsu"], "25");
    assert_eq!(ids["imdb"], "tt701");
    assert_eq!(ids["tmdb"], "995");
    let handles: Vec<_> = page
        .work
        .parts
        .iter()
        .map(|part| part.segments[0].tracks[0].deferred_key.as_deref())
        .collect();
    assert_eq!(
        handles,
        [
            Some("links.v1.svc.1.anime.kitsu.25.4"),
            Some("links.v1.svc.1.anime.kitsu.25.5.alt.tt701.3.7"),
            Some("links.v1.svc.1.anime.kitsu.25.6"),
        ]
    );
}

#[test]
fn anime_requires_explicit_imdb_episode_mapping() {
    let title = Title::parse("anime/25/").unwrap();
    let meta = json!({"imdb_id":"tt701", "videos":[
        {"id":"kitsu:25:4","episode":4,"imdbSeason":3,"imdbEpisode":6},
        {"id":"kitsu:25:5","episode":5,"imdbSeason":3},
        {"id":"kitsu:26:1","episode":1}
    ]});
    let work = index_page(
        title,
        &meta,
        &[(1, "player.test".into())],
        true,
        false,
        None,
    )
    .unwrap()
    .work;
    assert_eq!(work.parts.len(), 2);
    let handle = |idx: usize| {
        work.parts[idx].segments[0].tracks[0]
            .deferred_key
            .clone()
            .unwrap()
    };
    assert_eq!(handle(0), "links.v1.svc.1.anime.kitsu.25.4.alt.tt701.3.6");
    assert_eq!(handle(1), "links.v1.svc.1.anime.kitsu.25.5");
}

#[test]
fn long_seasons_use_a_stable_catalog_continuation() {
    let title = Title::parse("meta/series/tt40.json").unwrap();
    let videos: Vec<_> = (1..=310)
        .rev()
        .map(|n| json!({"season":1,"episode":n}))
        .collect();
    let meta = json!({"videos":videos});
    let catalog = |cursor: Option<&str>| index_page(title, &meta, &[], true, false, cursor);
    let first = catalog(None).unwrap();
    assert_eq!(first.work.parts.len(), 256);
    let next = catalog(first.next_cursor.as_deref()).unwrap();
    assert_eq!(next.work.parts[0].key, "s1-e257");
    assert_eq!(next.work.parts.len(), 54);
    assert_eq!(next.work.collections.len(), 1);
    assert!(next.next_cursor.is_none());
    assert!(matches!(catalog(Some("256.s1-e15")), Err(Failure::Stale)));
}

#[test]
fn service_handles_never_borrow_a_catalog_origin() {
    let request = Request {
        work_key: "links.v1.svc.1.movie.tt123".into(),
        ..Request::default()
    };
    let handle = request.playback_links().unwrap().unwrap();
    assert!(matches!(
        resolve(&request, handle),
        Err(Failure::Permission)
    ));
}

#[test]
fn default_resolvers_are_proposals_and_id_lookups_are_opt_in() {
    use omnira_source_sdk::{ExtendedSource, Source};

    let guest = crate::CineStream;
    let origins = guest.manifest().base_urls;
    assert_eq!(
        origins,
        [
            catalog::META,
            catalog::HOME,
            catalog::ANIME,
            catalog::KITSU,
            crate::crosswalk::ORIGIN,
            crate::crosswalk::EPISODES,
        ]
    );
    let switches = guest.preferences().unwrap().items;
    assert_eq!(switches.len(), 2);
    for (field, key) in switches
        .iter()
        .zip(["catalog.anime_ids", "catalog.anime_episodes"])
    {
        assert_eq!(field.key, key);
        assert_eq!(field.defaults, ["false"]);
    }

    let item = Title::parse("meta/movie/tt41.json").unwrap();
    let meta = json!({"type":"movie","id":"tt41","name":"River Light","year":2022});
    let work = index_page(item, &meta, &[], true, true, None).unwrap().work;
    let tracks = &work.parts[0].segments[0].tracks;
    assert!(tracks.iter().any(|t| t.key == "projectfreetv"));
    assert!(tracks.iter().any(|t| t.key == "primesrc"));
    assert!(
        !work
            .metadata
            .contains_key("omnira.playback.provider.anizone")
    );
    for track in tracks {
        let proposal = &work.metadata[&format!("omnira.playback.provider.{}", track.key)];
        assert!(!origins.contains(&proposal.values["origin"]));
        assert!(track.url.is_none() && !track.download && !track.cast);
        let request = Request {
            work_key: track.deferred_key.clone().unwrap(),
            ..Request::default()
        };
        let handle = request.playback_links().unwrap().unwrap();
        assert!(matches!(
            resolve(&request, handle),
            Err(Failure::Permission)
        ));
    }
    let passive = index_page(item, &meta, &[], true, false, None)
        .unwrap()
        .work;
    assert!(passive.parts[0].segments.is_empty());
    assert!(
        passive
            .metadata
            .keys()
            .all(|k| !k.starts_with("omnira.playback.provider."))
    );
}

#[test]
fn builtin_choices_need_no_manifest_and_have_no_media_grant() {
    for (key, meta, expected) in [
        (
            "meta/movie/tt12.json",
            json!({"name":"Film"}),
            "vaplayer.movie.tt12",
        ),
        (
            "meta/series/tt12.json",
            json!({"videos":[{"season":2,"episode":3}]}),
            "vaplayer.series.tt12.2.3",
        ),
        (
            "anime/18/",
            json!({"name":"Lost Moon","videos":[{"episode":4}]}),
            "anizone.anime.kitsu.18.4",
        ),
    ] {
        let item = Title::parse(key).unwrap();
        let work = index_page(item, &meta, &[], true, true, None).unwrap().work;
        let tracks = &work.parts[0].segments[0].tracks;
        if key.starts_with("anime/") {
            assert_eq!(tracks.len(), 1);
        } else {
            assert_eq!(tracks.len(), 2);
            let archive = &tracks[1];
            assert_eq!(archive.key, "archive");
            assert_eq!(
                archive.deferred_key,
                Some(format!(
                    "links.v1.builtin.{}",
                    expected.replace("vaplayer.", "archive.")
                ))
            );
            assert!(archive.url.is_none() && !archive.download && !archive.cast);
            assert_eq!(
                work.metadata["omnira.playback.provider.archive"].values["origin"],
                "https://archive-addon.onrender.com"
            );
        }
        let server = &tracks[0];
        assert_eq!(
            server.deferred_key,
            Some(format!("links.v1.builtin.{expected}"))
        );
        assert!(server.url.is_none() && !server.download && !server.cast);
        let info = &work.metadata[&format!("omnira.playback.provider.{}", server.key)];
        assert_eq!(info.version, 1);
        assert!(info.values["origin"].starts_with("https://"));
        assert_eq!(info.values.contains_key("title"), key.starts_with("anime/"));
        let request = Request {
            work_key: server.deferred_key.clone().unwrap(),
            ..Request::default()
        };
        let handle = request.playback_links().unwrap().unwrap();
        assert!(matches!(
            resolve(&request, handle),
            Err(Failure::Permission)
        ));
    }
}

#[test]
fn anime_only_maps_to_tv_with_explicit_coordinates_and_keeps_other_services() {
    let item = Title::parse("anime/81/").unwrap();
    let meta = json!({"name":"Lost Moon", "imdb_id":"tt44","videos":[
        {"episode":9,"imdbSeason":2,"imdbEpisode":3}, {"episode":10}
    ]});
    let work = index_page(item, &meta, &[(1, "media.test".into())], true, true, None)
        .unwrap()
        .work;
    let tracks = &work.parts[0].segments[0].tracks;
    assert_eq!(tracks[0].key, "anizone");
    assert_eq!(
        tracks[1].deferred_key.as_deref(),
        Some("links.v1.builtin.vaplayer.anime.tt44.2.3")
    );
    assert_eq!(
        tracks[2].deferred_key.as_deref(),
        Some("links.v1.builtin.archive.anime.tt44.2.3")
    );
    assert_eq!(tracks[3].key, "service-1");
    assert!(
        !work.parts[1].segments[0]
            .tracks
            .iter()
            .any(|t| matches!(t.key.as_str(), "vaplayer" | "archive"))
    );
    let film = json!({"name":"Film","type":"movie","imdb_id":"tt45"});
    let work = index_page(item, &film, &[], true, true, None).unwrap().work;
    let tracks = &work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 2);
    assert_eq!(
        tracks[1].deferred_key.as_deref(),
        Some("links.v1.builtin.archive.anime.tt45")
    );
    assert_eq!(
        tracks[0].deferred_key.as_deref(),
        Some("links.v1.builtin.vaplayer.anime.tt45")
    );
}

#[test]
fn many_long_episodes_keep_a_server_and_stay_within_the_player_budget() {
    let item = Title::parse("meta/series/tt40.json").unwrap();
    let videos: Vec<_> = (1..=512).map(|n| json!({"season":1,"episode":n})).collect();
    let services = [(1, "one.test".into()), (2, "two.test".into())];
    let meta = json!({"videos":videos});
    let mut cursor = None;
    let mut count = 0;
    loop {
        let page = index_page(item, &meta, &services, true, true, cursor.as_deref()).unwrap();
        let mut choices = 0;
        for part in page.work.parts {
            count += 1;
            assert_eq!(part.key, format!("s1-e{count}"));
            let tracks = &part.segments[0].tracks;
            for key in ["vaplayer", "archive", "service-1", "service-2"] {
                assert!(tracks.iter().any(|t| t.key == key));
            }
            choices += tracks.len();
        }
        assert!(choices <= MAX_CHOICES);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
        assert!(count < 512);
    }
    assert_eq!(count, 512);
}

#[test]
fn independent_subtitle_targets_are_bound_to_each_reviewed_episode() {
    let item = Title::parse("meta/series/tt123.json").unwrap();
    let meta = json!({"videos":[
        {"id":"tt123:2:1","season":2,"episode":1},
        {"id":"tt123:2:2","season":2,"episode":2}
    ]});
    let mut work = index_page(
        item,
        &meta,
        &[(2, "service.test".to_owned())],
        true,
        false,
        None,
    )
    .unwrap()
    .work;
    assert_eq!(work.parts.len(), 2);
    assert!(!work.parts[0].metadata.contains_key("omnira.subtitles"));
    super::advertise_subtitles(&mut work).expect("valid episode targets");
    for (index, part) in work.parts.iter().enumerate() {
        let metadata = &part.metadata["omnira.subtitles"];
        assert_eq!(metadata.version, 1);
        assert_eq!(metadata.values.len(), 1);
        assert_eq!(
            metadata.values["slot2"],
            format!("series.tt123.2.{}", index + 1)
        );
    }
}
