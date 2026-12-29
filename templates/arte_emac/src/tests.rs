use super::*;
use omnira_source_sdk::{ExtendedSource, Source, content::Request};

struct Local;
impl Language for Local {
    const CODE: &'static str = "fr";
    const ID: &'static str = "org.omnira.fr.arte";
    const DESCRIPTION: &'static str = "ARTE";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[("CIN", "Cinéma")];
}
type Sample = Arte<Local>;

#[test]
fn malformed_rights_cannot_turn_into_an_open_window() {
    let data = serde_json::json!({"data":{"attributes":{"rights":{"begin":false}}}});
    assert!(matches!(
        player_window(&data, Default::default()),
        Err(Fail::InvalidResponse)
    ));
}

#[test]
fn filters_unavailable_rows_and_language_leaks() {
    let body = r#"{"zones":[{"content":{"pagination":{"page":1,"pages":2},"data":[
        {"kind":{"code":"SHOW"},"title":"Série","url":"/fr/videos/RC-002/serie/"},
        {"kind":{"code":"PROGRAM"},"title":"Film","url":"https://www.arte.tv/fr/videos/123-001-A/slug/"},
        {"title":"Film","url":"/fr/videos/123-001-A/new-title/"},
        {"title":"Wrong translation","url":"/de/videos/456-001-A/"},
        {"kind":{"code":"TOPIC"},"title":"Topic","url":"/fr/videos/999/"},
        {"availability":{"hasVideoStreams":false},"title":"Expired","url":"/fr/videos/888/"},
        {"title":"Unrelated","url":"https://foreign.test/fr/videos/123-001-A/"},
        {"title":"Wrong id","url":"/fr/videos/456/","programId":"123"}
    ]}}]}"#;
    let page = feed("fr", body, Some(1), Default::default()).expect("titles");
    assert_eq!(page.books.len(), 2);
    assert!(page.has_next_page);
    assert_eq!(page.books[0].key, "https://www.arte.tv/fr/videos/RC-002/");
    let site = europe_video::Video::<Sample>::default();
    assert_eq!(site.manifest().id, Local::ID);
    let work = site
        .content(&Request {
            work_key: "fr/videos/RC-002/".into(),
            cursor: None,
            part_key: None,
            asset_key: None,
        })
        .expect("offline catalog")
        .work;
    assert_eq!(work.kind, "series");
    assert!(work.parts.is_empty());
    assert!(Sample::edition("fr/videos/../").is_err());
    assert!(Sample::edition("en/videos/RC-002/").is_err());
}

#[test]
fn seasons_use_real_provider_ids_and_bind_continuations() {
    let doc:Collection=decode(r#"{"code":"RC-001","metadata":{"title":"Série"},"zones":[
        {"id":"ZED_RC-001_RC-003","slug":"saison-2","content":{"pagination":{"page":1,"pages":2},
         "data":[{"title":"Film (1/2)","url":"/fr/videos/222-001-A/a/"},{"title":"Trailer","url":"/fr/videos/RC-002/"}]}},
        {"displayOptions":{"template":"single-collectionContent"},"content":{"data":[{"title":"Other","url":"/fr/videos/333/"}]}}
    ]}"#).expect("collection");
    let rows=episodes("fr","RC-001",doc,|url|{
        assert_eq!(url,"https://api.arte.tv/api/emac/v4/fr/web/zones/ZED/content?page=2&collectionId=RC-001&subCollectionId=RC-003");
        decode(r#"{"pagination":{"page":2,"pages":2},"data":[{"title":"Film (1/2)","url":"/fr/videos/222-001-A/a/"},{"title":"Film (2/2)","subtitle":"Fin","url":"/fr/videos/222-002-A/b/"}]}"#)
    }).expect("episodes");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].id, "222-002-A");
    assert_eq!(rows[1].season, Some(2));
    assert_eq!(rows[1].number, Some(2));
    assert!(rows[1].title.contains("Fin"));
    let request = Request {
        work_key: "fr/videos/RC-001/".into(),
        cursor: None,
        part_key: None,
        asset_key: None,
    };
    let result = europe_video::index::<Sample>(&request, Edition::series(), rows).expect("index");
    assert_eq!(result.work.collections.len(), 1);
    let track = &result.work.parts[1].segments[0].tracks[0];
    assert!(track.url.is_none());
    assert_eq!(
        track.deferred_key.as_deref(),
        Some("links.v1.builtin.arte.s.222-002-A")
    );
}

#[test]
fn refuses_foreign_pages_and_partial_collections() {
    let make = || {
        decode::<Collection>(r#"{"code":"RC-001","metadata":{"title":"Série"},"zones":[
        {"id":"ZONE_RC-001","content":{"pagination":{"page":1,"pages":2},"data":[{"title":"A","url":"/fr/videos/A-001/"}]}}
    ]}"#).expect("series")
    };
    assert!(matches!(
        episodes("fr", "RC-002", make(), |_| panic!("unrelated")),
        Err(Fail::Stale)
    ));
    assert!(matches!(
        episodes("fr", "RC-001", make(), |_| Err(Fail::Network)),
        Err(Fail::Network)
    ));
    assert!(matches!(
        episodes("fr", "RC-001", make(), |_| decode(
            r#"{"data":[],"pagination":{"page":1,"pages":2}}"#
        )),
        Err(Fail::Stale)
    ));
}

#[test]
fn config_matches_the_video_and_only_clear_streams_are_candidates() {
    let body = r#"{"data":{"attributes":{"live":false,"metadata":{"providerId":"222-001-A","title":"Film"},
      "streams":[
        {"protocol":"HLS","url":"https://cdn.test/master.m3u8?version=1","slot":1,"mainQuality":{"label":"1080p"},"versions":[{"code":"VF","shortLabel":"VF","audioLanguage":"fr","subtitleLanguage":"fr"}]},
        {"protocol":"HLS","url":"https://cdn.test/protected.m3u8","slot":2,"drm":true},
        {"protocol":"DASH","url":"https://cdn.test/manifest.mpd","slot":3},
        {"protocol":"HLS","url":"http://cdn.test/unsafe.m3u8","slot":4}
    ]}}}"#;
    assert!(matches!(config("fr", "222-002-A", body), Err(Fail::Stale)));
    let cfg = config("fr", "222-001-A", body).expect("config");
    let mut links = Links::default();
    add_streams(&cfg, Some(2_100_000_000), &mut links).expect("clear rendition");
    let renditions = links
        .segment(Edition::movie(), "renditions")
        .expect("track")
        .tracks;
    assert_eq!(renditions.len(), 1);
    assert!(renditions[0].adaptive);
    assert_eq!(renditions[0].expires_at, Some(2_100_000_000));
    assert!(renditions[0].label.contains("VF"));
    assert!(!renditions[0].download && !renditions[0].cast);
    let blocked = body.replace("\"live\":false", "\"live\":true");
    assert!(config("fr", "222-001-A", &blocked).is_err());
}
#[test]
fn only_an_explicitly_selected_provider_can_request_a_rendition() {
    let site = europe_video::Video::<Sample>::default();
    for key in [
        "links.v1.builtin.arte.m.111-001-A",
        "links.v1.builtin.other.s.111-001-A",
    ] {
        let request = Request {
            work_key: key.into(),
            part_key: None,
            asset_key: None,
            cursor: None,
        };
        // The offline SDK returns no playback.provider. Network access here
        // would fail differently and must not be attempted.
        assert!(matches!(site.resolve(&request), Err(Fail::Permission)));
    }
}

#[test]
fn index_pages_keep_identity_and_stop_at_a_stale_boundary() {
    let rows = || {
        (0..257)
            .map(|n| Programme::single(&format!("P-{n}"), "Episode"))
            .collect::<Vec<_>>()
    };
    let mut request = Request {
        work_key: "fr/videos/RC-001/".into(),
        cursor: None,
        part_key: None,
        asset_key: None,
    };
    let first =
        europe_video::index::<Sample>(&request, Edition::series(), rows()).expect("first window");
    assert_eq!(first.work.parts.len(), 256);
    request.cursor = first.next_cursor;
    let second =
        europe_video::index::<Sample>(&request, Edition::series(), rows()).expect("remainder");
    assert_eq!(second.work.parts.len(), 1);
    assert_eq!(second.work.parts[0].key, "item-P-256");
    assert_eq!(second.work.key, first.work.key);
    assert!(second.next_cursor.is_none());
    let mut changed = rows();
    changed[255].id = "replacement".into();
    assert!(matches!(
        europe_video::index::<Sample>(&request, Edition::series(), changed),
        Err(Fail::Stale)
    ));
}

#[test]
fn a_rejected_candidate_does_not_poison_the_other_languages() {
    for invalid in [
        "https://cdn.test/a%5Cb.m3u8",
        "https://cdn.test/a%0d.m3u8",
        "https://cdn.test/a%7F.m3u8",
        "https://cdn.test/%2e%2e/m.m3u8",
        "https://cdn.test:443/video",
        "https://cdn.test/private#x",
        "https://127.0.0.1/live",
        "http://cdn.test/other",
        "https://user@cdn.test/episode",
    ] {
        assert!(https(invalid).is_none());
    }
    assert_eq!(
        https("https://cdn.test/episode%20one.m3u8"),
        Some("https://cdn.test/episode%20one.m3u8")
    );
}

#[test]
fn config_rejects_other_locales_and_pairs_master_audio_with_caption_languages() {
    let body = r#"{"data":{"attributes":{"live":false,
        "metadata":{"providerId":"A-001","language":"fr","title":"Série","subtitle":"Finale"},
        "streams":[
            {"protocol":"HLS","slot":1,"url":"https://cdn.test/a.m3u8","externalId":"one",
             "versions":[{"code":"VO","audioLanguage":"de","subtitleLanguage":"fr","closedCaptioning":true},
                         {"code":"VF","audioLanguage":"fr","audioDescription":true}]},
            {"protocol":"HLS","slot":1,"url":"https://cdn.test/b.m3u8","externalId":"two",
             "versions":[{"code":"VF","audioLanguage":"fr"},{"code":"VO","audioLanguage":"de"}]},
            {"protocol":"HLS","slot":1,"url":"https://cdn.test/locked.m3u8",
             "versions":[{"code":"VO","drm":true}]}
        ]}}}"#;
    assert!(matches!(config("de", "A-001", body), Err(Fail::Stale)));
    let data = config("fr", "A-001", body).unwrap();
    assert_eq!(
        display_title(&data["data"]["attributes"]["metadata"]).unwrap(),
        "Série – Finale"
    );
    let mut links = Links::default();
    add_streams(&data, None, &mut links).unwrap();
    let tracks = links
        .segment(Edition::movie(), "renditions")
        .unwrap()
        .tracks;
    assert_eq!(tracks.len(), 2);
    assert_ne!(tracks[0].key, tracks[1].key);
    assert!(tracks[0].label.contains("de [fr] CC"));
    assert!(tracks[0].label.contains("fr AD"));
    assert!(
        tracks
            .iter()
            .all(|track| track.adaptive && track.language.is_none())
    );
    assert!(!Sample::supports("RC-001", true));
}

#[test]
fn only_available_local_episode_genres_and_consistent_coordinates_are_used() {
    let data: Collection = decode(
        r#"{"code":"RC-1","language":"fr","metadata":{"title":"A"},
        "zones":[{"slug":"saison-1","content":{"data":[
            {"title":"A (1/3)","genre":{"label":"Nature"},"url":"/fr/videos/A-1/"},
            {"title":"Gone","availability":{"hasVideoStreams":false},
             "genre":{"label":"Expired"},"url":"/fr/videos/B/"},
            {"title":"Foreign","genre":{"label":"Foreign"},"url":"/it/videos/C/"},
            {"title":"A (2/3)","genre":{"genreName":"Nature"},"url":"/fr/videos/A-1/"}
        ]}}]}"#,
    )
    .unwrap();
    assert_eq!(genres(&data, "fr"), ["Nature"]);
    assert!(matches!(
        episodes("fr", "RC-1", data, |_| panic!("complete")),
        Err(Fail::Stale)
    ));
}
