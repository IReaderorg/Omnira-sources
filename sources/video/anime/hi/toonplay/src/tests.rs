use super::*;
use serde_json::json;

#[test]
fn data_and_query_results_keep_only_returned_catalog_ids() {
    let rows = json!([{"id":"series-example","title":"One"},{"id":"series-example","title":"Duplicate"},
        {"id":"../external","title":"Invalid"},{"id":"second","title":"Locked","vip":true}]);
    for reply in [
        json!({"data":{"results":rows}}),
        json!({"results":rows}),
        json!({"data":{"anime":rows}}),
    ] {
        let page = cards(&reply, None).unwrap();
        assert_eq!(page.books.len(), 1);
        assert_eq!(
            page.books[0].key,
            "https://toonplay.in/watch/series-example"
        );
    }
}

#[test]
fn no_guessed_or_foreign_episode_or_cross_season_replacement() {
    let page = json!({"id":"series-example","title":"One","seasonsList":[
        {"season":2,"episodes":[{"number":7,"id":"episode/example-2x7","title":"New"},
            {"number":8},{"number":9,"id":"https://animesalt.cx.other.test/episode/other/"}]},
        {"season":"1","episodes":[{"number":7,"id":"episode/example-1x7"}]}]});
    let episodes = rows(&page, "series-example").unwrap();
    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0].season, 1);
    assert_eq!(episodes[1].number, 7);
    assert_eq!(episodes[1].key, "example-2x7");
    assert!(target("episode/example?x=foreign").is_none());
    assert!(target("https://animesalt.cx/episode/../private/").is_none());
    assert!(rows(&page, "series-other").is_err());
}

#[test]
fn only_plain_public_renditions_are_projected() {
    let part = Episode {
        key: "example-2x7".into(),
        title: "Fixture".into(),
        season: 2,
        number: 7,
        movie: false,
    };
    let reply = json!({"data":{"watchServers":[
        {"url":"https://media.example.test/hi-720p.m3u8","name":"One"},
        {"url":"https://media.example.test/locked.mp4","isPremium":true},
        {"url":"https://media.example.test/encrypted.mp4","drm":true}],
        "videoPlayerUrls":["https://media.example.test/hi-720p.m3u8","https://other.example.test/frame"],
        "videoPlayerUrl":"https://media.example.test/video-1080p.mp4"}});
    let streams = directs(&reply, &part).unwrap();
    assert_eq!(streams.len(), 2);
    assert_eq!(streams[0]["server"], "One");
    assert_eq!(streams[1]["quality"], "1080p");
    assert!(
        directs(
            &json!({"data":{"requiresLogin": true,"videoPlayerUrl":"https://media.test/a.mp4"}}),
            &part
        )
        .is_err()
    );
}

#[test]
fn numeric_titles_match_only_the_same_catalog_identifier() {
    let row =
        json!({"id":1234,"title":"Example","image":"//animesalt.streamindia.co.in/images/one.jpg"});
    assert_eq!(check(&row, "1234"), Ok(()));
    assert_eq!(check(&row, "01234"), Err(Failure::Stale));
    for id in [json!(-1), json!(1.5), json!(true), json!(null)] {
        assert_eq!(title_id(&id), None);
    }
    let page = cards(
        &json!({"results":[row,{"id":"1234","title":"Duplicate"}]}),
        None,
    )
    .unwrap();
    assert_eq!(page.books.len(), 1);
    assert_eq!(
        page.books[0].cover_url.as_deref(),
        Some("https://animesalt.streamindia.co.in/images/one.jpg")
    );
}
