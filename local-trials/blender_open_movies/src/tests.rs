use super::*;

#[test]
fn search_matches_episode_names_and_respects_the_type_filter() -> Result<(), String> {
    let provider = OpenMovies;
    let mut kind = FilterValue {
        id: "type".into(),
        value: "Series".into(),
    };
    let hits = provider.search("  LLAMIGOS  ", 1, std::slice::from_ref(&kind))?;
    assert_eq!(hits.books.len(), 1);
    let details = provider.get_book_details(&hits.books[0].key)?;
    assert_eq!(details.title, "Caminandes");
    let credits = details.description.expect("episode credits");
    assert!(credits.contains("creativecommons.org/licenses/by-sa/3.0/"));
    assert!(credits.contains("Jan Morgenstern"));
    kind.value = "Movie".into();
    assert!(provider.search("Llamigos", 1, &[kind])?.books.is_empty());
    assert!(
        provider
            .get_book_details("https://invalid.test/other")
            .is_err()
    );
    Ok(())
}

#[test]
fn sintel_has_its_own_edition_and_caption_grant() -> Result<(), String> {
    let provider = OpenMovies;
    assert_eq!(
        provider.manifest().base_urls,
        [BLENDER, COMMONS, "https://durian.blender.org"]
    );
    let movies = provider.search(
        "Sintel",
        1,
        &[FilterValue {
            id: "type".into(),
            value: "Movie".into(),
        }],
    )?;
    assert_eq!(movies.books.len(), 1);
    let item = &movies.books[0];
    let details = provider.get_book_details(&item.key)?;
    assert!(
        details
            .description
            .expect("credits")
            .contains("© Blender Foundation | durian.blender.org")
    );
    let page = provider.content(&Request {
        work_key: "videos/watch/0eb052d0-fd51-43e6-aa33-ecdbf77a5d40".into(),
        ..Request::default()
    })?;
    let tracks = &page.work.parts[0].segments[0].tracks;
    assert_eq!((tracks[4].width, tracks[4].height), (Some(1920), Some(818)));
    assert_eq!(tracks[4].size, Some(239_096_915));
    Ok(())
}

#[test]
fn only_reviewed_progressive_files_are_selectable() -> Result<(), String> {
    let provider = OpenMovies;
    let hits = provider.get_book_list("popular", 1, &[])?;
    assert_eq!(hits.books.len(), 3);
    assert!(!hits.has_next_page);
    for (item, expected) in hits.books.iter().zip([vec![5], vec![3, 3, 5], vec![5]]) {
        let mut request = Request {
            work_key: item
                .key
                .strip_prefix("https://video.blender.org/")
                .expect("origin")
                .into(),
            ..Request::default()
        };
        let work = provider.content(&request)?.work;
        assert_eq!(work.parts.len(), expected.len());
        if work.kind == "series" {
            assert_eq!(work.collections.len(), 1);
            assert_eq!(work.collections[0].number, Some(1));
        }
        for (i, (part, count)) in work.parts.iter().zip(expected).enumerate() {
            if work.kind == "series" {
                assert_eq!(part.number, Some((i + 1).to_string()));
                assert_eq!(part.collection_key.as_deref(), Some("s1"));
            }
            let tracks = &part.segments[0].tracks;
            let sintel = item.title == "Sintel";
            assert_eq!(tracks.len(), count + usize::from(sintel));
            request.part_key = Some(part.key.clone());
            for track in &tracks[..count] {
                if sintel {
                    assert_eq!(track.duration_ms, Some(888_000));
                }
                let url = track.url.as_deref().expect("progressive link");
                assert!(track.seekable && track.download && !track.adaptive && !track.cast);
                assert_eq!(track.kind, "video");
                if count == 3 {
                    assert!(
                        url.starts_with(
                            "https://upload.wikimedia.org/wikipedia/commons/transcoded/"
                        )
                    );
                    assert!(url.ends_with(".vp9.webm"));
                } else {
                    assert!(
                        url.starts_with("https://video.blender.org/object-storage/web_videos/")
                    );
                    assert!(url.ends_with(".mp4"));
                }
                request.asset_key = Some(track.key.clone());
                let selected = provider.content(&request)?.work;
                assert_eq!(selected.parts.len(), 1);
                assert_eq!(selected.parts[0].key, part.key);
            }
            if sintel {
                let subtitle = &tracks[count];
                assert_eq!(subtitle.kind, "subtitle");
                assert_eq!(subtitle.format.as_deref(), Some("srt"));
                assert_eq!(subtitle.language.as_deref(), Some("en"));
                assert_eq!(
                    subtitle.url.as_deref(),
                    Some("https://durian.blender.org/wp-content/content/subtitles/sintel_en.srt")
                );
                assert!(!subtitle.download && !subtitle.seekable);
                request.asset_key = Some(subtitle.key.clone());
                assert_eq!(provider.content(&request)?.work.title, "Sintel");
            }
            request.asset_key = Some("foreign".into());
            assert!(provider.content(&request).is_err());
        }
    }
    Ok(())
}
