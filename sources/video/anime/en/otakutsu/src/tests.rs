use super::*;

#[test]
fn watch_rows_are_bound_to_one_catalog_id() {
    let owner = "al-3";
    assert_eq!(episode(owner, "/watch/al-3?ep=12"), Some(12));
    for url in [
        "/watch/al-30?ep=12",
        "/watch/al-3?ep=0",
        "/watch/al-3?ep=2&ep=3",
        "https://others.test/watch/al-3?ep=3",
        "/watch/al-3?ep=1#2",
    ] {
        assert_eq!(episode(owner, url), None);
    }
    assert!(identify("anime/1234567890abcdef12345678").is_ok());
    assert!(identify("anime/al-3/../../private").is_err());
}

#[test]
fn invalid_or_repeated_results_are_not_another_work() {
    let page = search_results(r#"{"results":[
        {"id":"al-3","title":{"english":"null","romaji":"One"},"cover_image":{"large":"https://s4.anilist.co.fake.test/b.jpg"}},
        {"id":"al-3","title":{"english":"Duplicate"}},
        {"id":"../private","title":{"english":"Foreign"}}]}"#).unwrap();
    assert_eq!(page.books.len(), 1);
    assert_eq!(page.books[0].title, "One");
    assert_eq!(page.books[0].cover_url, None);
}

#[test]
fn search_does_not_replace_a_clear_title_with_an_adult_or_ambiguous_hit() {
    let page = search_results(r#"{"results":[
        {"id":"al-3","title":{"english":"Hidden"},"isAdult":true},
        {"id":"al-5","title":{"english":"Ambiguous"},"nsfw":"unknown"},
        {"id":"al-3","title":{"english":"River"},"is_adult":false}
    ]}"#).unwrap();
    assert_eq!(page.books.len(), 1);
    assert_eq!(page.books[0].title, "River");
}
