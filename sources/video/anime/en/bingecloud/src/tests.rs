use super::*;
use serde_json::json;

#[test]
fn only_released_episodes_of_the_selected_work_are_listed() {
    let mut row = json!({"id": 22, "type":"ANIME", "isAdult":false,
        "title":{"romaji":"Example S2"}, "format":"TV","status":"RELEASING",
        "episodes":24,"nextAiringEpisode":{"episode":4}});
    assert_eq!(released(&row), Ok(3));
    assert!(entry("23", &row).is_err());
    row["isAdult"] = json!(true);
    assert!(entry("22", &row).is_err());
    row["nextAiringEpisode"] = json!(null);
    assert!(released(&row).is_err());
    row["status"] = json!("FINISHED");
    assert_eq!(released(&row), Ok(24));
}

#[test]
fn work_keys_cannot_become_graphql_or_foreign_requests() {
    assert_eq!(identify("anime/13"), Ok("13"));
    for bad in [
        "anime/00",
        "anime/0",
        "anime/13?q",
        "anime/13/2",
        "anime/-2",
        "anime/2147483648",
    ] {
        assert!(identify(bad).is_err());
    }
}

#[test]
fn catalog_paging_uses_explicit_continuation_and_rejects_drift() {
    let row = json!({"id":15,"type":"ANIME","isAdult":false,
        "title":{"english":"Example"},"coverImage":{"large":"https://s4.anilist.co/example.jpg"}});
    let body = json!({"pageInfo":{"currentPage":2,"hasNextPage":true},"media":[row,row]});
    let page = catalog_page(&body, 2).unwrap();
    assert!(page.has_next_page);
    assert_eq!(page.books.len(), 1);
    assert_eq!(page.books[0].key, "https://anilist.co/anime/15");
    assert_eq!(catalog_page(&body, 1).err(), Some(Failure::Stale));
}

#[test]
fn long_show_resumes_after_the_previous_episode_without_renumbering() {
    let count = released(&json!({"status":"FINISHED", "episodes":1025})).unwrap();
    let req = Request {
        work_key: "anime/22".into(),
        cursor: Some("1024.22.1024".into()),
        ..Request::default()
    };
    let episodes = (0..count).map(|i| (i + 1, format!("Episode {}", i + 1)));
    let page = guide(&req, "22", "Example", 1, episodes, None, None).unwrap();
    assert_eq!(page.work.parts.len(), 1);
    assert_eq!(page.work.parts[0].key, "s1-e1025");
    assert!(page.next_cursor.is_none());
    assert!(released(&json!({"status":"FINISHED", "episodes":1_000_000})).is_err());
}

#[test]
fn only_distinct_public_titles_of_the_work_become_lookup_choices() {
    let req = Request {
        work_key: "anime/22".into(),
        ..Default::default()
    };
    let mut row = json!({"id":22,"format":"TV","status":"FINISHED","episodes":1,
        "title":{"romaji":"Kawa", "english":"River", "native":"川"}});
    let page = published(&req, "22", &row, "River").expect("three titles");
    let choices = &page.work.parts[0].segments[0].tracks;
    assert_eq!(choices.len(), 3);
    for (choice, (key, title)) in choices.iter().zip([
        ("anizone", "Kawa"),
        ("anizone-english", "River"),
        ("anizone-native", "川"),
    ]) {
        assert_eq!(choice.key, key);
        assert!(choice.url.is_none());
        let metadata = &page.work.metadata[&format!("omnira.playback.provider.{key}")];
        assert_eq!(metadata.values["title"], title);
    }
    row["title"]["english"] = json!("KAWA");
    row["title"]["native"] = json!("https://other.test/");
    let page = published(&req, "22", &row, "KAWA").expect("deduplicated");
    assert_eq!(page.work.parts[0].segments[0].tracks.len(), 1);
    assert_eq!(page.work.metadata.len(), 1);
}

#[test]
fn a_split_cour_keeps_joined_and_local_episode_numbers_separate() {
    let req = Request {
        work_key: "anime/22".into(),
        ..Default::default()
    };
    let mut row = json!({"id":22, "type":"ANIME", "isAdult":false, "format":"TV",
    "status":"FINISHED","episodes":2,"title":{"english":"River"},
    "relations":{"edges":[{"relationType":"SEQUEL","node":{
        "id":23,"type":"ANIME","isAdult":false,"format":"TV",
        "title":{"english":"River Part 2"},"episodes":12,"status":"RELEASING",
        "nextAiringEpisode":{"episode":3}
    }}]}});
    let page = published(&req, "22", &row, "River").expect("aired parts");
    assert_eq!(page.work.parts.len(), 4);
    assert_eq!(page.work.parts[1].segments[0].tracks.len(), 1);
    let first = &page.work.parts[2];
    assert_eq!(first.number.as_deref(), Some("3"));
    let choices = &first.segments[0].tracks;
    assert_eq!(choices.len(), 2);
    assert_eq!(
        choices[0].deferred_key.as_deref(),
        Some("links.v1.builtin.anizone.anime.22.3")
    );
    assert_eq!(
        choices[1].deferred_key.as_deref(),
        Some("links.v1.builtin.anizone-part2.anime.23.1")
    );
    assert!(
        choices
            .iter()
            .all(|track| track.url.is_none() && !track.cast && !track.download)
    );
    assert_eq!(
        page.work.metadata["omnira.playback.provider.anizone-part2"].values["title"],
        "River Part 2"
    );

    let edge = row["relations"]["edges"][0].clone();
    for (key, value) in [
        ("id", json!(22)),
        ("isAdult", json!(true)),
        ("type", json!("MANGA")),
        ("status", json!("NOT_YET_RELEASED")),
        ("format", json!("MOVIE")),
        ("title", json!({"english":"River Season 2 Part 2"})),
    ] {
        row["relations"]["edges"][0] = edge.clone();
        row["relations"]["edges"][0]["node"][key] = value;
        let page = published(&req, "22", &row, "River").expect("keep base");
        assert_eq!(page.work.parts.len(), 2);
        assert!(
            !page
                .work
                .metadata
                .contains_key("omnira.playback.provider.anizone-part2")
        );
    }
    let mut another = edge.clone();
    another["node"]["id"] = json!(24);
    row["relations"]["edges"] = json!([edge, another]);
    assert_eq!(
        published(&req, "22", &row, "River")
            .unwrap()
            .work
            .parts
            .len(),
        2
    );
}

#[test]
fn an_anime_movie_has_no_fictional_season_but_keeps_the_saved_key() {
    let mut req = Request {
        work_key: "anime/22".into(),
        ..Default::default()
    };
    let row = json!({"format":"MOVIE","status":"FINISHED","episodes":null});
    let page = published(&req, "22", &row, "River").expect("released film");
    assert!(page.work.collections.is_empty());
    let film = &page.work.parts[0];
    assert_eq!((film.key.as_str(), film.kind.as_str()), ("s1-e1", "movie"));
    assert!(film.collection_key.is_none() && film.number.is_none());
    assert!(film.segments.is_empty() && page.work.metadata.is_empty());
    req.cursor = Some("128.22.128".into());
    assert_eq!(
        published(&req, "22", &row, "River").err(),
        Some(Failure::Stale)
    );
}

#[test]
fn a_continuation_at_the_split_is_bound_to_the_related_work() {
    let mut req = Request {
        work_key: "anime/22".into(),
        ..Default::default()
    };
    let mut row = json!({"id":22,"format":"TV","status":"FINISHED","episodes":128,
    "relations":{"edges":[{"relationType":"SEQUEL","node":{
        "id":23,"type":"ANIME","isAdult":false,"format":"TV",
        "title":{"english":"River Part 2"},"episodes":1,"status":"FINISHED"
    }}]}});
    let page = published(&req, "22", &row, "River").expect("base season");
    assert!(
        !page
            .work
            .metadata
            .contains_key("omnira.playback.provider.anizone-part2")
    );
    req.cursor = page.next_cursor;
    let page = published(&req, "22", &row, "River").expect("sequel page");
    assert_eq!(page.work.parts[0].key, "part2-23-e1");
    row["relations"]["edges"][0]["node"]["id"] = json!(24);
    assert_eq!(
        published(&req, "22", &row, "River").err(),
        Some(Failure::Stale)
    );
}
