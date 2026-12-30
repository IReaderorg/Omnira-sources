// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use serde_json::json;

fn episodes() -> Value {
    json!([{"id":91,"series_id":32,"tmdb_series_id":81,"name":"Hafen",
        "season_number":2,"episode_number":1,"link_count":2}])
}

#[test]
fn published_episode_identity_survives_order_and_rejects_changed_ids() {
    let sample = episodes();
    let mut data = sample.clone();
    let mut other = sample[0].clone();
    other["id"] = 66.into();
    other["episode_number"] = 4.into();
    data.as_array_mut().expect("rows").insert(0, other);
    let expected = series::entries("32", "tt1234567", "81", &sample).expect("one episode");
    let rows = series::entries("32", "tt1234567", "81", &data).expect("two episodes");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, expected[0].id);
    assert_eq!(rows[1].number, Some(4));
    for field in ["tmdb_series_id", "series_id", "link_count", "season_number"] {
        let mut changed = sample.clone();
        changed[0][field] = 0.into();
        assert!(series::entries("32", "tt1234567", "81", &changed).is_err());
    }
    data[0]["episode_number"] = 1.into();
    assert!(matches!(
        series::entries("32", "tt1234567", "81", &data),
        Err(Fail::Stale)
    ));
}

#[test]
fn only_public_declared_data_can_name_the_selected_player() {
    let data =
        r#"const SERVERS = [{"name":"HD","mirrors":["https://meinecloud.click/video/River_09"]}];"#;
    let mut bindings = Bindings::default();
    bindings.read(data).expect("public literal");
    assert!(matches!(bindings.read(data), Err(Fail::Stale)));
    for hidden in [
        format!("/* {data} */"),
        format!("const other = '{data}';"),
        format!("function hidden() {{ {data} }}"),
        "const SERVERS = fetch('/private');".into(),
    ] {
        let mut bindings = Bindings::default();
        let read = bindings.read(&hidden);
        assert!(read.is_err() || bindings.servers.is_none());
    }
}

#[test]
fn same_catalog_id_cannot_change_edition_or_authorize_another_origin() {
    for path in [
        "movie/08",
        "title/8",
        "series/8/2",
        "movie/8?user=1",
        "series/../8",
    ] {
        assert!(KinoKing::validate(path).is_err(), "{path}");
    }
    let part = Part::Episode(2, 1);
    let mut tracks = vec![];
    mirrors(part, &json!([
        {"host":"Test","locked":true,"urls":["https://vidoza.net/embed-Other001.html"]},
        {"host":"S02E03","urls":["https://vidoza.net/embed-Other002.html"]},
        {"host":"HD","urls":["https://dr0pstream.com/Other003","https://video.example.org/raw.mp4"]},
        {"host":"S02E01","urls":["https://meinecloud.click/video/River_09","https://meinecloud.click/video/River_09"]}
    ]), &mut tracks).expect("one independent public mirror");
    assert_eq!(tracks.len(), 1);
    assert_eq!(
        tracks[0].deferred_key.as_deref(),
        Some("extract/org.omnira.de.meinecloud/s.2.1.csx1.video.River_09")
    );
    assert!(tracks[0].url.is_none());
}
