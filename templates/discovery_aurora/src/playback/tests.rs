// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use omnira_source_sdk::{host::request::Body, templates::media::Edition};

const ID: &str = "71001";

#[test]
fn the_exchange_is_optional_and_requests_no_account_or_cookie_capabilities() {
    use crate::{Channel, Guest};
    use omnira_source_sdk::{ExtendedSource, Source};

    struct Example;
    impl Channel for Example {
        const ID: &'static str = "test.de.example";
        const NAME: &'static str = "Example";
        const ORIGIN: &'static str = "https://catalog.example.org";
        const ENVIRONMENT: &'static str = "catalogde";
        const LIBRARY: &'static str = "sendungen";
    }

    let source = Guest::<Example>::default();
    assert_eq!(source.manifest().base_urls, [Example::ORIGIN, SITE]);
    let features = source.capabilities();
    for (name, version) in [
        ("source.preferences", 1),
        ("source.playback_links", 1),
        ("source.playback_services", 1),
        ("source.playback_providers", 1),
        ("host.http", 2),
        ("host.http.write", 1),
        ("host.playback_context", 1),
        ("host.playback_exchange", 1),
        ("host.playback_switches", 1),
    ] {
        assert!(
            features
                .iter()
                .any(|c| c.id == name && c.version == version && !c.required)
        );
    }
    assert!(!features.iter().any(|c| matches!(
        c.id.as_str(),
        "host.http.cookies" | "host.http.bearer" | "source.accounts"
    )));
}

#[test]
fn only_bound_ids_survive_the_film_episode_split() {
    let item = Selection {
        work_key: "sendungen/feldtest",
        part_key: "episode-71001",
        episode: true,
    };
    assert_eq!(video_id(item), Some(ID));
    assert_eq!(
        video_id(Selection {
            part_key: "film-71001",
            episode: false,
            ..item
        }),
        Some(ID)
    );
    for part_key in [
        "film-71001",
        "episode-",
        "episode-0",
        "episode-007",
        "episode-+1",
        "episode-1/2",
        "episode-1?query",
        "episode-symbol",
        "episode-18446744073709551616",
    ] {
        assert_eq!(video_id(Selection { part_key, ..item }), None);
    }
}

#[test]
fn selected_exchange_only_supplies_public_device_fields_and_the_issued_id() {
    let (get, post) = requests(ID).expect("exchange");
    for request in [&get, &post] {
        assert!(request.headers.is_empty());
        assert!(!request.allow_redirects && !request.bearer && !request.use_cookies);
        assert!(!request.bytes && request.retries == 0);
    }
    assert_eq!(get.method, "GET");
    assert_eq!(get.url, format!("{SITE}/token?realm=de"));
    assert!(get.body.is_none());
    assert_eq!(post.method, "POST");
    assert_eq!(post.url, format!("{SITE}/playback/v3/videoPlaybackInfo"));
    let Some(Body::Json { text }) = post.body else {
        panic!("expected JSON")
    };
    assert_eq!(
        decode::<Value>(&text).expect("body"),
        json!({
            "videoId": "71001",
            "deviceInfo": {
                "adBlocker":false,"drmSupported":false,"hdrCapabilities":["SDR"],
                "hwDecodingCapabilities":[],"soundCapabilities":["STEREO"]
            },
            "visteriaProperties": {}
        })
    );
}

fn row() -> Value {
    json!({"url":"https://media.example.org/field/master.m3u8","type":"hls",
           "protection":{"drmEnabled":false,"clearkeyEnabled":false}})
}

fn answer(rows: Vec<Value>) -> Value {
    json!({"data":{"type":"video","id":ID,"attributes":{"streaming":rows}}})
}

fn read(value: &Value) -> Result<Vec<omnira_source_sdk::content::Track>> {
    let mut links = Links::default();
    proposals(ID, &value.to_string(), &mut links)?;
    Ok(links.segment(Edition::movie(), "video")?.tracks)
}

#[test]
fn only_clear_direct_video_is_proposed_for_later_origin_review() {
    let mut allowed = row();
    allowed["subtitles"] = json!([{"url":"https://other.example.org/secret.vtt"}]);
    let mut protected = row();
    protected["protection"]["drmEnabled"] = json!(true);
    protected["url"] = json!("https://other.example.org/other.m3u8");
    let tracks = read(&answer(vec![protected, allowed])).expect("clear candidate");
    assert_eq!(tracks.len(), 1);
    let track = &tracks[0];
    assert_eq!(track.key, "video:hls::::HLS:");
    assert_eq!(
        track.url.as_deref(),
        Some("https://media.example.org/field/master.m3u8")
    );
    assert_eq!(track.format.as_deref(), Some("hls"));
    assert!(track.adaptive && !track.download && !track.cast && track.deferred_key.is_none());
}

#[test]
fn missing_exchange_identity_never_selects_a_different_episode() {
    let mut reply = answer(vec![row()]);
    reply["data"].as_object_mut().unwrap().remove("id");
    assert!(matches!(read(&reply), Err(Fail::Stale)));
}

#[test]
fn clear_sibling_retains_only_its_explicit_language() {
    let mut clear = row();
    clear["language"] = json!("de_DE");
    clear["lang_code"] = json!("de-DE");
    let mut other = row();
    other["videoId"] = json!("71002");
    other["language"] = json!("en");
    let mut malformed = row();
    malformed["protection"]["drmEnabled"] = json!("unknown");
    let tracks = read(&answer(vec![malformed, other, clear.clone()])).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].language.as_deref(), Some("de-de"));
    clear["lang"] = json!("en");
    assert!(read(&answer(vec![clear])).unwrap()[0].language.is_none());
    assert!(read(&answer(vec![row()])).unwrap()[0].language.is_none());
}

#[test]
fn ambiguous_access_never_defaults_to_clear_playback() {
    for flags in [
        json!(null),
        json!({}),
        json!({"drmEnabled":false}),
        json!({"drmEnabled":true,"clearkeyEnabled":false}),
        json!({"drmEnabled":false,"clearkeyEnabled":true}),
        json!({"drmEnabled":false,"clearkeyEnabled":false,"other":false}),
    ] {
        let mut candidate = row();
        candidate["protection"] = flags;
        assert!(matches!(
            read(&answer(vec![candidate])),
            Err(Fail::Permission)
        ));
    }
    let mut missing = row();
    missing
        .as_object_mut()
        .expect("stream")
        .remove("protection");
    assert!(matches!(
        read(&answer(vec![missing])),
        Err(Fail::Permission)
    ));
    for (field, value) in [
        ("protected", json!(true)),
        ("licenseUrl", json!("not-a-media-url")),
        ("type", json!("unknown")),
        ("url", json!("http://media.example.org/sample.m3u8")),
    ] {
        let mut candidate = row();
        candidate[field] = value;
        assert!(read(&answer(vec![candidate])).is_err());
    }
    let mut restricted = answer(vec![row()]);
    restricted["data"]["attributes"]["subscriptionRequired"] = json!(true);
    assert!(matches!(read(&restricted), Err(Fail::Subscription)));
    let mut wrong = answer(vec![row()]);
    wrong["data"]["id"] = json!("71002");
    assert!(matches!(read(&wrong), Err(Fail::Stale)));
    assert!(matches!(
        read(&answer(vec![row(); 129])),
        Err(Fail::InvalidResponse)
    ));
    assert!(matches!(read(&answer(vec![])), Err(Fail::Unavailable)));
}

#[test]
fn approved_exchange_consumes_only_the_empty_host_acknowledgement_then_the_clear_response() {
    let item = Selection {
        work_key: "sendungen/field",
        part_key: "episode-71001",
        episode: true,
    };
    let mut sent = 0;
    let mut links = Links::default();
    exchange(item, &mut links, |request, limit| {
        sent += 1;
        assert!(!request.allow_redirects && !request.bearer && !request.use_cookies);
        match (sent, request.method.as_str(), limit) {
            (1, "GET", 64) => Ok("{}".into()),
            (2, "POST", 524288) => Ok(answer(vec![row()]).to_string()),
            _ => Err(Fail::Permission),
        }
    })
    .unwrap();
    assert_eq!(sent, 2);
    let segment = links.segment(Edition::series(), "renditions").unwrap();
    assert_eq!(segment.tracks.len(), 1);
    assert_eq!(segment.tracks[0].format.as_deref(), Some("hls"));
}

#[test]
fn no_submission_after_denied_or_unredacted_bootstrap() {
    let item = Selection {
        work_key: "mediathek/field",
        part_key: "film-71001",
        episode: false,
    };
    for first in [
        Err(Fail::Permission),
        Ok("[]".into()),
        Ok(r#"{"unexpected":true}"#.into()),
    ] {
        let mut count = 0;
        let result = exchange(item, &mut Links::default(), |_, _| {
            count += 1;
            first.clone()
        });
        assert_eq!(count, 1);
        assert_eq!(result, Err(Fail::Permission));
    }
}

#[test]
fn clear_flags_do_not_override_denials_on_the_response_or_stream() {
    let mut response = answer(vec![row()]);
    response["data"]["attributes"]["playable"] = json!(false);
    assert!(matches!(read(&response), Err(Fail::Unavailable)));
    let mut denied = row();
    denied["geoBlocked"] = json!(true);
    assert!(matches!(
        read(&answer(vec![denied.clone()])),
        Err(Fail::Region)
    ));
    let mut allowed = row();
    allowed["expiresAt"] = json!(2400000000u64);
    let tracks = read(&answer(vec![denied, allowed])).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].expires_at, Some(2400000000));
}
