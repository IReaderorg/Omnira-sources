use super::detail::{Evidence, IMAGE, PARAM};

use super::*;

#[test]
fn one_anonymous_series_with_ten_credited_episodes() {
    assert_eq!(Keep.manifest().base_urls, [SITE]);
    for query in ["물", "기후변화", "Water", "MANHWA", "식량"] {
        let results = Keep.search(query, 1, &[]).expect("local search");
        assert_eq!(results.books.len(), 1);
        assert!(!results.has_next_page);
    }
    assert!(
        Keep.search("unrelated", 1, &[])
            .expect("no match")
            .books
            .is_empty()
    );
    let book = Keep.get_book_details(BOOK).expect("details");
    let credits = book.description.expect("credits");
    for field in [POLICY, LICENSE, DATE, PUBLISHER, CREDIT] {
        assert!(credits.contains(field));
    }
    let chapters = Keep.get_chapters(BOOK, None).expect("chapters");
    assert_eq!(chapters.chapters.len(), 10);
    for (index, chapter) in chapters.chapters.iter().enumerate() {
        assert_eq!(chapter.number, Some((index + 1) as f32));
        assert!(credits.contains(&chapter.key));
        assert!(credits.contains(&chapter.title));
    }
    assert!(
        Keep.get_chapters(BOOK, Some(2))
            .expect("end")
            .chapters
            .is_empty()
    );
    assert!(
        Keep.get_chapter_content(&format!("{BOOK}?cntntsid=12602"))
            .is_err()
    );
}

#[test]
fn catalog_and_selected_chapter_have_separate_access() {
    let mut req = Request {
        work_key: WORK.into(),
        ..Default::default()
    };
    let catalog = Keep.content(&req).expect("offline marker");
    assert_eq!(catalog.work.kind, "manhwa");
    assert!(catalog.work.parts.is_empty());
    let headers = Keep.resolve(&req).expect("episode headers");
    assert_eq!(headers.work.parts.len(), 10);
    assert!(
        headers
            .work
            .parts
            .iter()
            .all(|part| part.segments.is_empty()
                && part.direction.as_deref() == Some("vertical")
                && part.publisher.as_deref() == Some(PUBLISHER))
    );
    req.part_key = Some("episode/12601".into());
    assert!(matches!(Keep.resolve(&req), Err(Failure::Permission)));
    req.part_key = Some(headers.work.parts[0].key.clone());
    assert!(Keep.content(&req).is_err());
    req.asset_key = Some("page-1".into());
    assert!(matches!(Keep.resolve(&req), Err(Failure::Unsupported)));
}

fn fixture() -> Evidence {
    let mut fields = include_str!("../fixtures/water.txt").lines();
    Evidence {
        title: fields.next().expect("title").into(),
        publisher: fields.next().expect("publisher").into(),
        date: fields.next().expect("date").into(),
        license: fields.next().expect("link").into(),
        notice: fields.next().expect("notice").into(),
        images: fields
            .map(|id| format!("{IMAGE}{id}{PARAM}{}", "x".repeat(32)))
            .collect(),
    }
}

#[test]
fn only_live_type_one_pages_enable_download_in_document_order() {
    let episode = &EPISODES[0];
    let pages = fixture().pages(episode).expect("licensed");
    let part = episode.part(pages);
    assert_eq!(part.segments.len(), 10);
    assert_eq!(part.direction.as_deref(), Some("vertical"));
    for (i, segment) in part.segments.iter().enumerate() {
        assert_eq!(segment.key, format!("page-{}", i + 1));
        assert!(segment.tracks[0].download);
        assert!(
            segment.tracks[0]
                .url
                .as_deref()
                .is_some_and(|url| url.starts_with(&format!(
                    "{SITE}{IMAGE}{}{PARAM}",
                    [95, 31, 62, 48, 53, 79, 10, 11, 81, 14][i]
                )))
        );
        let caption = segment.alt.as_deref().expect("caption");
        assert!(!caption.contains(PARAM));
        assert!(!caption.contains("://"));
        assert!(!caption.contains(['\r', '\n']));
    }
    assert_eq!(
        part.segments[0].alt.as_deref(),
        Some(concat!(
            "환경기념일 연계 웹툰 1. 물 · 1쪽 · 환경교육포털 · 2022-02-25",
            " · 공공누리 제1유형 (KOGL Type 1) · 콘텐츠 번호 12602"
        ))
    );
    for change in 0..10 {
        let mut bad = fixture();
        match change {
            0 => bad.title.push('!'),
            1 => bad.publisher.clear(),
            2 => bad.date.clear(),
            3 => bad.license.push_str("?other"),
            4 => bad.notice = "제2유형:출처표시".into(),
            5 => bad.images.truncate(9),
            6 => bad.images[2] = bad.images[0].clone(),
            7 => bad.images[0].insert_str(0, "//other.invalid"),
            8 => bad.images[5].push_str("&extra=1"),
            _ => bad.images[2].clear(),
        }
        assert!(bad.pages(episode).is_err());
    }
}
