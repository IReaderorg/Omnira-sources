use super::*;

#[test]
fn only_synthetic_film_and_series_paths_are_in_scope() {
    assert_eq!(kind("films/1-light.html"), Ok("movie"));
    assert_eq!(kind("series/2-west.html"), Ok("series"));
    for bad in [
        "films/../x",
        "films/1.html?token=value",
        "series/http://other.invalid",
        "news/a.html",
    ] {
        assert!(kind(bad).is_err());
    }
}

#[test]
fn limits_disclosure_to_a_reviewed_choice() {
    let data = r#"[{"id":"a","title":"720p","file":"https://allmovieland.example.test/media/a.m3u8"},{"id":"b","title":"1080p","file":"https://allmovieland.example.test/media/b.m3u8"}]"#;
    let mut request = Request {
        work_key: "films/1-light.html".into(),
        ..Request::default()
    };
    let index = playback::selection(&request, data).expect("index");
    let tracks = &index.work.parts[0].segments[0].tracks;
    assert!(
        tracks
            .iter()
            .all(|t| t.url.is_none() && !t.download && !t.cast)
    );
    request.part_key = Some("movie".into());
    request.asset_key = Some("b".into());
    let chosen = playback::selection(&request, data).expect("chosen track");
    let tracks = &chosen.work.parts[0].segments[0].tracks;
    assert!(tracks[0].url.is_none());
    assert_eq!(
        tracks[1].url.as_deref(),
        Some("https://allmovieland.example.test/media/b.m3u8")
    );
    assert!(
        playback::selection(
            &request,
            &data.replace("allmovieland.example.test", "outside.invalid")
        )
        .is_err()
    );
    request.asset_key = Some("absent".into());
    assert!(matches!(
        playback::selection(&request, data),
        Err(Failure::Removed)
    ));
}

#[test]
fn repeated_episodes_never_silently_switch_seasons() {
    let row = r#"{"episode":"1","title":"Arrival","folder":[{"id":"v","file":"/media/a.m3u8"}]}"#;
    let request = Request {
        work_key: "series/2-west.html".into(),
        ..Request::default()
    };
    let data = format!(r#"[{{"id":"1","folder":[{row},{row}]}}]"#);
    assert!(matches!(
        playback::selection(&request, &data),
        Err(Failure::InvalidResponse)
    ));
    let data = format!(r#"[{{"id":"1","folder":[{row}]}},{{"id":"2","folder":[{row}]}}]"#);
    let result = playback::selection(&request, &data).expect("two seasons");
    assert_eq!(result.work.parts[0].key, "s1-e1");
    assert_eq!(result.work.parts[1].key, "s2-e1");
}

#[test]
fn missing_episode_titles_keep_the_same_selection() {
    let data = r#"[{"id":"1","folder":[
        {"episode":"2","title":null,"folder":[{"id":"v1","file":"/media/two.m3u8"}]},
        {"episode":"3","folder":[{"id":"v2","file":"/media/three.m3u8"}]}
    ]}]"#;
    let mut request = Request {
        work_key: "series/2-west.html".into(),
        ..Request::default()
    };
    let index = playback::selection(&request, data).expect("untitled episodes");
    assert_eq!(index.work.parts[0].title, "Episode 2");
    assert_eq!(index.work.parts[1].title, "Episode 3");
    request.part_key = Some("s1-e2".into());
    request.asset_key = Some("v1".into());
    let page = playback::selection(&request, data).expect("selected episode");
    assert_eq!(page.work.parts.len(), 1);
    let part = &page.work.parts[0];
    assert_eq!(part.key, "s1-e2");
    assert_eq!(part.title, index.work.parts[0].title);
    assert_eq!(
        part.segments[0].tracks[0].url.as_deref(),
        Some("https://allmovieland.example.test/media/two.m3u8")
    );
}
