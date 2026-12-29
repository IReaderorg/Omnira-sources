use super::*;
use serde_json::json;

fn episode(number: u32, id: &str) -> Value {
    json!({"number":number, "episodeId":id,"title":"A story","thumbnailUrl":"",
        "streamUrl":"https://media.example.test/720p.m3u8"})
}

#[test]
fn public_episodes_use_zero_based_numbers_and_persistent_ids() {
    let page =
        json!({"video":{"title":"Shorts"},"episodes":[episode(2,"c"),episode(0,"a")]}).to_string();
    let block = format!(
        "self.__next_f.push([1,{}])",
        serde_json::to_string(&page).unwrap()
    );
    let found = parse(&block).unwrap();
    assert_eq!(found.title, "Shorts");
    assert_eq!(found.episodes[0].number, 1);
    assert_eq!(found.episodes[1].number, 3);
    assert_eq!(found.episodes[1].key, "c");
    let index = build("watch/example", &found.episodes, None).unwrap();
    let track = &index.work.parts[1].segments[0].tracks[0];
    assert!(track.url.is_none());
    assert_eq!(
        track.deferred_key.as_deref(),
        Some("links.v1.builtin.watchdrama.example.c")
    );
    assert!(!track.download && !track.cast);
    assert_eq!(find(&found.episodes, "removed").err(), Some(Failure::Stale));
}

#[test]
fn locked_ambiguous_or_protected_rows_cannot_be_selected() {
    for flag in [
        "locked",
        "isPaid",
        "drm",
        "headers",
        "requiresLogin",
        "trailer",
    ] {
        let mut row = episode(0, "x");
        row[flag] = json!(true);
        assert!(decode(&row).is_none());
    }
    for url in [
        "https://example.test/iframe",
        "http://example.test/v.mp4",
        "https://x@y.test/a.m3u8",
        "https://127.0.0.1/a.mp4",
    ] {
        let mut row = episode(0, "x");
        row["streamUrl"] = json!(url);
        assert!(decode(&row).is_none());
    }
    let page = json!({"video":{"title":"Fixture"},"episodes":[episode(0,"a"),episode(0,"b")]});
    assert!(parse(&page.to_string()).is_err());
    assert!(identify("watch/example?query").is_err());
}
