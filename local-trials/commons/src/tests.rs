use super::*;
use serde_json::json;

#[test]
fn search_filters_and_bounds() {
    let filter = |k: &str, v: &str| FilterValue {
        id: k.into(),
        value: v.into(),
    };
    let filters = [filter("language", "zh"), filter("format", "manhua")];
    let page = Commons.search("黃文農", 1, &filters).expect("author");
    assert_eq!(page.books.len(), 1);
    assert_eq!(
        page.books[0].key,
        format!("{SITE}/w/rest.php/v1/revision/1295622157/html")
    );
    assert!(
        Commons
            .search("Hokusai", 1, &filters)
            .expect("empty")
            .books
            .is_empty()
    );
    assert_eq!(
        Commons
            .search("映画の巻", 1, &[])
            .expect("volume")
            .books
            .len(),
        1
    );
    assert!(
        Commons
            .get_book_list("popular", 2, &[])
            .expect("end")
            .books
            .is_empty()
    );
    assert!(
        Commons
            .search("x", 1, &[filter("format", "novel")])
            .is_err()
    );
}

#[test]
fn every_scan_once_and_no_cross_series_resolution() {
    let mut ids = std::collections::HashSet::new();
    for series in SERIES {
        let key = format!("{SITE}/{}", series.key);
        let chapters = Commons.get_chapters(&key, None).expect("book");
        assert_eq!(chapters.chapters.len(), series.scans.len());
        let request = Request {
            work_key: series.key.into(),
            ..Request::default()
        };
        let preview = Commons.content(&request).expect("catalog");
        assert!(preview.work.parts.is_empty());
        let page = Commons.resolve(&request).expect("reviewable index");
        for (part, chapter) in page.work.parts.iter().zip(&chapters.chapters) {
            assert_eq!(chapter.key, format!("{SITE}/{}", part.key));
            assert_eq!(chapter.title, part.title);
            assert!(part.segments.is_empty());
            assert!(ids.insert(part.key.clone()));
        }
    }
    assert_eq!(ids.len(), 21);
    let request = Request {
        work_key: SERIES[1].key.into(),
        part_key: Some(SERIES[0].scans[0].key()),
        ..Request::default()
    };
    assert!(matches!(
        Commons.resolve(&request),
        Err(Failure::Permission)
    ));
    let large = &SERIES[1].scans[0];
    let template = format!("{THUMBS}/a/ab/Example.pdf/page1-960px-Example.pdf.jpg");
    let pages = large.segments(&template);
    assert_eq!(pages.len(), 210);
    assert!(
        pages
            .iter()
            .all(|s| s.tracks.len() == 1 && !s.tracks[0].download)
    );
    assert_eq!(
        pages[209].tracks[0].url,
        Some(template.replace("page1-", "page210-"))
    );
    assert_eq!(
        Commons.get_chapter_content(&format!("{SITE}/{}", large.key())),
        Err("source.limit".into())
    );
}

#[test]
fn approved_pages_are_bounded_and_rechecked() {
    let scan = Scan {
        id: 42,
        revision: 7,
        pages: 3,
        title: "Example",
        sha1: "synthetic",
    };
    let thumb = format!("{THUMBS}/a/ab/Example.pdf/page1-1280px-Example.pdf.jpg");
    let reply = json!({"query":{"pages":[{"pageid":42,"ns":6,"title":"File:Example.pdf",
        "imageinfo":[{"mime":"application/pdf","sha1":"synthetic","pagecount":3,
        "thumburl":format!("{thumb}?utm_source=commons.wikimedia.org"),
        "extmetadata":{"License":{"value":"pd"},"LicenseShortName":{"value":"Public domain"},
        "Copyrighted":{"value":"False"},"Restrictions":{"value":""}}}]}]}});
    let template = scan.review(&reply).expect("public domain scan");
    assert!(
        scan.segments(template)
            .iter()
            .all(|page| page.tracks[0].download)
    );
    let urls = scan.urls(template);
    assert_eq!(
        urls,
        [
            thumb.clone(),
            thumb.replace("page1-", "page2-"),
            thumb.replace("page1-", "page3-")
        ]
    );
    for (field, value) in [
        ("sha1", json!("changed")),
        ("pagecount", json!(4)),
        ("extmetadata", json!(null)),
        (
            "thumburl",
            json!(thumb.replace("thumb.wikimedia.org", "other.invalid")),
        ),
        ("thumburl", json!(thumb.replace("/a/ab/", "/a/../"))),
        ("thumburl", json!(thumb.replace("Example.pdf", "Other.pdf"))),
    ] {
        let mut changed = reply.clone();
        changed["query"]["pages"][0]["imageinfo"][0][field] = value;
        assert!(scan.review(&changed).is_err());
    }
    for key in ["Restrictions", "License", "Copyrighted", "LicenseShortName"] {
        let mut changed = reply.clone();
        changed["query"]["pages"][0]["imageinfo"][0]["extmetadata"][key]["value"] =
            json!("changed");
        assert!(matches!(scan.review(&changed), Err(Failure::Permission)));
    }
}
