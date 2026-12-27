use super::*;
use std::collections::HashSet;

#[test]
fn catalog_matches_the_original_and_stops_after_one_page() {
    for query in ["Ubuntu", "UBUNCHU", "うぶんちゅ", "Hiroshi Seo"] {
        let page = Ubunchu.search(query, 1, &[]).expect("search");
        assert_eq!(page.books.len(), 1);
        assert_eq!(page.books[0].key, BOOK);
        assert!(!page.has_next_page);
    }
    assert!(
        Ubunchu
            .search("unrelated", 1, &[])
            .expect("empty")
            .books
            .is_empty()
    );
    assert!(
        Ubunchu
            .get_book_list("popular", 2, &[])
            .expect("end")
            .books
            .is_empty()
    );
    assert!(Ubunchu.get_book_list("popular", 0, &[]).is_err());
    assert!(
        Ubunchu
            .get_book_details("https://example.org/ubunchu/")
            .is_err()
    );
}

#[test]
fn both_reader_paths_use_the_same_ordered_japanese_release() {
    let chapters = Ubunchu.get_chapters(BOOK, None).expect("chapters");
    let mut request = Request {
        work_key: WORK.into(),
        ..Default::default()
    };
    let index = Ubunchu.content(&request).expect("offline index").work;
    assert_eq!(chapters.chapters.len(), 8);
    assert_eq!(index.parts.len(), 8);
    let mut urls = HashSet::new();
    for (chapter, part) in chapters.chapters.iter().zip(index.parts) {
        assert!(part.segments.is_empty());
        assert_eq!(chapter.title, part.title);
        assert_eq!(part.direction.as_deref(), Some("rtl"));
        let legacy = Ubunchu.get_chapter_content(&chapter.key).expect("pages");
        request.part_key = Some(part.key);
        let selected = Ubunchu.content(&request).expect("chapter").work;
        assert_eq!(selected.parts.len(), 1);
        let pages = &selected.parts[0].segments;
        assert_eq!(legacy.len(), 12);
        assert_eq!(pages.len(), 12);
        for (image, page) in legacy.into_iter().zip(pages) {
            let ChapterPageContent::ImageUrl { url, .. } = image else {
                panic!("expected image")
            };
            assert_eq!(page.tracks.len(), 1);
            assert_eq!(page.tracks[0].url.as_ref(), Some(&url));
            assert!(page.tracks[0].download);
            assert!(url.starts_with(&format!(
                "{RAW}/ubunchu-translators/ubunchu/{REV}/chapters/"
            )));
            assert!(urls.insert(url));
        }
    }
    assert_eq!(urls.len(), 96);
    for suffix in [
        "01/ubunchu01_ja_release/ubunchu01_11.png",
        "02/ubunchu02_ja_release/ubunchu01_00.png",
        "02/ubunchu02_ja_release/ubunchu02_01.png",
        "03/ubunchu03_ja_release/ubunchu03_0000.png",
        "04/ubunchu04_ja-release/ubunchu04_0000.png",
        "08/ubunchu08_ja-release/ubunchu08_0011.png",
    ] {
        assert!(urls.iter().any(|url| url.ends_with(suffix)));
    }
}

#[test]
fn unknown_editions_and_unlisted_chapters_never_produce_pages() {
    assert!(
        Ubunchu
            .get_chapter_content("https://example.org/ubunchu01/")
            .is_err()
    );
    let mut request = Request {
        work_key: WORK.into(),
        ..Default::default()
    };
    for key in ["chapter/09", "chapter/15", "chapter/01?lang=en", "../01"] {
        request.part_key = Some(key.into());
        assert!(Ubunchu.content(&request).is_err());
    }
    request.part_key = Some("chapter/01".into());
    request.asset_key = Some("page-1".into());
    assert!(Ubunchu.content(&request).is_err());
    request.asset_key = None;
    request.work_key = "ubunchu/en".into();
    assert!(Ubunchu.content(&request).is_err());
}
