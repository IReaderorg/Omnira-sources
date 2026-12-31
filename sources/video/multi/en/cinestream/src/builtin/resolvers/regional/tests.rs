// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use omnira_source_sdk::templates::media::Edition;
use serde_json::json;

const TITLE: &str = "Quiet River (2021)";

fn result(text: &str, href: &str) -> Row {
    vec![Some(text.into()), Some(href.into())]
}

fn link(href: &str, label: &str, lang: Option<&str>) -> Row {
    vec![
        Some(href.into()),
        Some(label.into()),
        lang.map(str::to_owned),
        None,
    ]
}

#[test]
fn primary_title_and_year_stay_out_of_work_keys() {
    for meta in [
        json!({"name":"Quiet River", "year":2021}),
        json!({"name":"Quiet River", "releaseInfo":"2021–2023","aliases":["Other"]}),
        json!({"name":"Quiet River (2021)", "year":"2021"}),
    ] {
        assert_eq!(public_title(&meta).as_deref(), Some(TITLE));
    }
    for meta in [
        json!({"name":"Quiet River"}),
        json!({"aliases":["Other"],"year":2021}),
        json!({"name":"Quiet River (2020)","year":2021}),
        json!({"name":"Quiet River","year":2021,"releaseInfo":"2020–"}),
        json!({"name":"https://private.test/title","year":2021}),
        json!({"name":"Quiet River Trailer","year":2021}),
    ] {
        assert!(public_title(&meta).is_none());
    }
}

#[test]
fn one_complete_title_and_season_selects_one_same_site_article() {
    let episode = Some((2, 3));
    let select = |rows: &[Row]| article(SKY, Some(TITLE), episode, rows);
    let correct = result("Quiet River (2021) S02E03", "/movie/quiet.html");
    let other = result("Quiet River (2021) S02E03", "/movie/other.html");
    let rows = [
        result("Quiet River (2020) S02E03", "/movie/old.html"),
        result("Quiet River (2021) S01E03", "/movie/season.html"),
        result("Quiet River (2021) S02E30", "/movie/other.html"),
        result("Quiet River (2021) S02E03 Trailer", "/movie/clip.html"),
        correct.clone(),
        correct.clone(),
    ];
    assert_eq!(
        select(&rows).unwrap(),
        format!("{}/movie/quiet.html", SKY.base())
    );
    assert_eq!(select(&[correct, other]), Err(Failure::Unavailable));
    for href in [
        "https://other.test/movie/title.html",
        "//other.test/movie/title.html",
        "/movie/%2e%2e/other.html",
        "/movie/../other.html",
        "/movie/title.html?next=other",
        "/movie/title.html#other",
        "/login",
    ] {
        assert!(select(&[result("Quiet River (2021) Season 2", href)]).is_err());
    }
    assert_eq!(select(&rows[..4]), Err(Failure::Unavailable));
}

#[test]
fn an_explicit_imdb_mismatch_cannot_be_rescued_by_matching_text() {
    let expected = "tt9100101";
    let valid = vec![Some("https://www.imdb.com/title/tt9100101/".into())];
    let other = vec![Some("https://imdb.com/title/tt91001010/".into())];
    assert_eq!(imdb(expected, &[]), Err(Failure::Unavailable));
    assert!(imdb(expected, std::slice::from_ref(&valid)).is_ok());
    assert_eq!(imdb(expected, &[valid, other]), Err(Failure::Stale));
    assert!(
        imdb(
            expected,
            &[vec![Some("https://notimdb.com/title/tt9100101/".into())]]
        )
        .is_err()
    );
}

#[test]
fn direct_episode_media_retain_quality_captions_and_mirror_identity() {
    let rows = [
        link(
            "https://media.example.org/episode-03.mp4",
            "Episode 03 720p",
            None,
        ),
        link(
            "https://copy.example.org/episode-03.mp4",
            "Episode 03 720p",
            None,
        ),
        link(
            "https://media.example.org/main.m3u8",
            "Episode 03 1080p",
            None,
        ),
        link(
            "https://cc.example.org/english.vtt",
            "Episode 03 subtitles",
            Some("en"),
        ),
        link(
            "https://media.example.org/episode-04.mp4",
            "Episode 03",
            None,
        ),
        link("https://media.example.org/next.mp4", "Episode 30", None),
        link("https://media.example.org/pack.mp4", "Combined", None),
        link("https://media.example.org/wrong.mp4", "S03E03", None),
        link("https://cc.example.org/wrong.srt", "Episode 04", Some("es")),
        link("https://media.example.org/preview.mp4", "Episode 03", None),
        link("https://media.example.org/index.html", "Episode 03", None),
    ];
    let get = |r: &[Row]| {
        let mut links = Links::default();
        emit(SKY, Scope::Season(2, 3), r, &mut links).unwrap();
        links
            .segment(Edition::series(), "selection")
            .unwrap()
            .tracks
    };
    let tracks = get(&rows);
    assert_eq!(tracks.len(), 4);
    assert_eq!(tracks[0].label, "720p");
    assert_ne!(tracks[0].key, tracks[1].key);
    assert!(tracks[2].adaptive);
    assert_eq!(tracks[2].label, "1080p");
    assert_eq!(tracks[3].language.as_deref(), Some("en"));
    assert!(
        tracks
            .iter()
            .all(|t| !t.download && !t.cast && t.deferred_key.is_none())
    );
    let reversed = [rows[1].clone(), rows[0].clone()];
    assert_eq!(get(&reversed)[1].key, tracks[0].key);
}

#[test]
fn neither_an_external_player_nor_a_caption_alone_is_a_movie() {
    for site in [MLS, SKY] {
        let invalid = [
            link("https://cc.example.org/film.srt", "Subtitles", Some("es")),
            link("https://player.example.org/view/123", "1080p", None),
            link("http://media.example.org/film.mp4", "Video", None),
            link("https://127.0.0.1/film.mp4", "Video", None),
            link(
                "https://media.example.org/film.mp4?source=other",
                "Video",
                None,
            ),
            link("https://media.example.org/no.mp4", "Episode 1", None),
            link("https://media.example.org/show.S01E01.mp4", "Video", None),
        ];
        assert_eq!(
            emit(site, Scope::Film, &invalid, &mut Links::default()),
            Err(Failure::Unavailable),
        );
    }
}

#[test]
fn an_episode_cannot_fall_back_to_a_different_season_or_a_pack() {
    let target = Some((1, 2));
    assert_eq!(
        heading(TITLE, "Quiet River (2021) Season 1", target),
        Some(Scope::Season(1, 2))
    );
    assert_eq!(
        heading(TITLE, "Quiet River (2021) S01E02", target),
        Some(Scope::Episode(1, 2))
    );
    for text in [
        "Quiet River (2021) S01E20",
        "Quiet River (2021) S02E02",
        "Quiet River (2021) S01E02-04",
        "Quiet River (2021)",
    ] {
        assert!(heading(TITLE, text, target).is_none());
    }
    assert_eq!(
        heading(TITLE, "Quiet River (2021) S01", target),
        Some(Scope::Season(1, 2))
    );
    let scope = Scope::Season(1, 2);
    assert!(scope.permits("Episode02", "/season01/S01x02.mp4"));
    assert!(!scope.permits("Episode 2", "/season10/episode02.vtt"));
    assert!(!scope.permits("Episode 2", "/season01/episode20.mp4"));
    assert!(!Scope::Film.permits("Watch", "/episode3.mp4"));
    assert!(scope.permits("Episode 02", "/full.mp4"));
    for label in [
        "Combined",
        "Season 1",
        "Episode 02-04",
        "Episodes 02 03",
        "E02E03",
        "Episode 02 Sample",
    ] {
        assert!(!scope.permits(label, "/full.mp4"));
    }
}

#[test]
fn only_a_quality_heading_can_offer_a_bollyflix_movie_file() {
    let heading = |v: &str| vec![None, Some(v.into()), None, None];
    let mut links = Links::default();
    let rows = [
        heading("Quiet River 480p"),
        link("https://video.example.org/feature.mp4", "Direct", None),
        heading("Quiet River 720p Trailer"),
        link("https://video.example.org/clip.mp4", "Direct", None),
        heading("Season 2 1080p"),
        link("https://video.example.org/show.mp4", "Direct", None),
        heading("Quiet River 2160p"),
        link("https://video.example.org/watch?id=42", "Server", None),
    ];
    emit(BOLLY, Scope::Film, &rows, &mut links).unwrap();
    let tracks = links.segment(Edition::movie(), "selection").unwrap().tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].label, "480p");
    assert!(!tracks[0].download && !tracks[0].cast);
}

#[test]
fn labelled_media_keep_their_audio_and_caption_variants() {
    let mut links = Links::default();
    let rows = [
        link("/hi.mp4", "Episode 03 Hindi Dubbed 720p", None),
        link("/en.mp4", "Episode 03 English Audio 720p", None),
        link("/dual.m3u8", "Episode 03 Hindi English Dual Audio", None),
        link("/hi.vtt", "Hindi CC Episode 03", None),
        link("/en.vtt", "English SDH Episode 03", Some("en")),
        link("/other.mp4", "Episode 03 to 05", None),
        link("/adult.mp4", "Episode 03 18+", None),
    ];
    emit(SKY, Scope::Season(2, 3), &rows, &mut links).unwrap();
    let tracks = links
        .segment(Edition::series(), "selection")
        .unwrap()
        .tracks;
    assert_eq!(tracks.len(), 5);
    assert_eq!(tracks[0].language.as_deref(), Some("hi"));
    assert_eq!(tracks[0].edition.as_deref(), Some("Dubbed"));
    assert_eq!(tracks[1].language.as_deref(), Some("en"));
    assert_eq!(tracks[2].edition.as_deref(), Some("Dual audio"));
    assert!(tracks[2].language.is_none());
    assert_eq!(tracks[3].language.as_deref(), Some("hi"));
    assert_eq!(tracks[4].label, "English SDH Episode 03");
    assert_eq!(
        heading(TITLE, "Quiet River (2021) Hindi Dubbed 360p HDRip", None),
        Some(Scope::Film)
    );
    assert_eq!(
        heading(TITLE, "Quiet River (2021) Redux Hindi Dubbed", None),
        None
    );
    assert_eq!(heading(TITLE, "Quiet River (2021) || 18+", None), None);
}

#[test]
fn download_links_stop_at_the_next_section_and_ids_must_be_canonical() {
    let mut links = Links::default();
    let section = |name: &str| vec![None, Some(name.into()), None, None];
    let rows = [
        link("/unrelated.mp4", "720p", None),
        section("Download Now"),
        link("/film.webm", "720p Bengali Audio", None),
        section("Related"),
        link("/advert.mp4", "1080p", None),
    ];
    emit(MLS, Scope::Film, &rows, &mut links).unwrap();
    let tracks = links.segment(Edition::movie(), "selection").unwrap().tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].language.as_deref(), Some("bn"));
    assert_eq!(
        imdb(
            "tt9100101",
            &[vec![Some(
                "https://www.imdb.com/title/tt9100101/../tt9100199".into()
            )]]
        ),
        Err(Failure::Stale)
    );
}

#[test]
fn caption_editions_follow_the_selected_audio_even_with_shared_episode_sidecars() {
    let rows = [
        link(
            "https://media.example.org/main.mp4",
            "Episode 03 720p Hindi Dubbed",
            None,
        ),
        link(
            "https://media.example.org/alternate.mp4",
            "Episode 03 1080p Dual Audio",
            None,
        ),
        link(
            "https://cc.example.org/common.vtt",
            "Episode 03 English SDH",
            Some("en"),
        ),
        link(
            "https://cc.example.org/dub.vtt",
            "Episode 03 Dubbed",
            Some("fr"),
        ),
        link(
            "https://cc.example.org/wrong.vtt",
            "Episode 03 Multi Audio",
            Some("it"),
        ),
    ];
    for scope in [Scope::Season(2, 3), Scope::Episode(2, 3)] {
        let mut links = Links::default();
        emit(ROG, scope, &rows, &mut links).unwrap();
        let tracks = links
            .segment(Edition::series(), "selection")
            .unwrap()
            .tracks;
        let captions: Vec<_> = tracks.iter().filter(|t| t.kind == "subtitle").collect();
        assert_eq!(
            captions.len(),
            if matches!(scope, Scope::Season(..)) {
                2
            } else {
                1
            }
        );
        assert!(captions.iter().all(|t| t.language.as_deref() != Some("it")));
        let dub = captions
            .iter()
            .find(|t| t.language.as_deref() == Some("fr"))
            .unwrap();
        assert_eq!(dub.edition.as_deref(), Some("Dubbed"));
    }
}

#[test]
fn an_unrelated_cut_cannot_supply_a_single_edition_caption() {
    let rows = [
        link(
            "https://media.example.org/main.mp4",
            "Episode 03 720p",
            None,
        ),
        link(
            "https://cc.example.org/wrong.vtt",
            "Episode 03 English Dubbed",
            Some("en"),
        ),
    ];
    let mut links = Links::default();
    emit(ROG, Scope::Episode(2, 3), &rows, &mut links).unwrap();
    let tracks = links
        .segment(Edition::series(), "selection")
        .unwrap()
        .tracks;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].kind, "video");
}
