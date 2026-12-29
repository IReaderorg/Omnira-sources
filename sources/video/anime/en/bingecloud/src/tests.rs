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
