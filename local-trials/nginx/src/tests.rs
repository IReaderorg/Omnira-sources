// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[test]
fn no_built_in_server_or_unlisted_path() {
    assert!(config("origins = []").is_err());
    for href in [
        "../",
        "a%2Fb",
        ".hidden",
        "ab%252fcd",
        "a?b",
        "a#b",
        "a:b",
        "a\\b",
        "%00",
    ] {
        assert!(decode(href).is_none());
    }
    assert_eq!(decode("One%20Two").as_deref(), Some("One Two"));
    assert!(item("Music/A/").is_err());
    assert!(item("Series/A/B/").is_err());
    let mut calls = Vec::new();
    let result = index(
        &Request {
            work_key: "Series/Absent/".into(),
            ..Default::default()
        },
        |path| {
            calls.push(path.to_owned());
            Ok(vec!["Elsewhere/".into()])
        },
    );
    assert!(matches!(result, Err(Failure::Removed)));
    assert_eq!(calls, ["Series/"]);
}

#[test]
fn video_choices_only_match_the_reviewed_stem() {
    let names = [
        "Film.nfo",
        "Film.720p.mp4",
        "Film.1080p.webm",
        "Film.en.vtt",
        "Film2.mp4",
        "Film.jpg",
        "Film.mp3",
        "Film.mp4?key=x",
    ]
    .map(String::from);
    let rows = tracks("Movies/Film/", "Film", &names).expect("tracks");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].label, "720p");
    assert_eq!(rows[1].label, "1080p");
    assert_eq!(rows[2].language.as_deref(), Some("en"));
    assert!(rows.iter().all(|t| !t.cast && !t.download));
}

#[test]
fn sorted_real_seasons_fit_four_reads_and_continue_without_renumbering() {
    let mut req = Request {
        work_key: "Series/Show/".into(),
        ..Default::default()
    };
    let mut calls = 0;
    let mut list = |path: &str| {
        calls += 1;
        Ok(match path {
            "Series/" => vec!["Show/".to_owned()],
            "Series/Show/" => ["tvshow.nfo", "Season%2010/", "Season%2002/", "Season%201/"]
                .map(String::from)
                .to_vec(),
            _ => {
                let season =
                    season_number(path.split('/').nth(2).expect("season")).expect("number");
                ["E10.nfo", "E10.mp4", "E02.nfo", "E02.mp4", "E02.es.srt"]
                    .map(|tail| format!("S{season}{tail}"))
                    .to_vec()
            }
        })
    };
    let page = index(&req, &mut list).expect("page");
    assert_eq!(page.work.parts[0].key, "s1-e2");
    assert_eq!(page.work.parts[1].key, "s1-e10");
    assert_eq!(page.work.parts[2].key, "s2-e2");
    req.cursor = Some(page.next_cursor.expect("more"));
    let last = index(&req, &mut list).expect("last");
    assert_eq!(last.work.parts[0].key, "s10-e2");
    assert!(last.next_cursor.is_none());
    assert_eq!(calls, 7);
}
