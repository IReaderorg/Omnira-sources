use super::*;
use serde_json::json;

fn record(index: u32, rev: u32, title: &str) -> Value {
    json!({"index":index,"ns":6,"title":format!("File:{title}.pdf"),"lastrevid":rev,
        "imageinfo":[{"mime":"application/pdf","pagecount":8,
        "extmetadata":{"License":{"value":"pd"},"Copyrighted":{"value":"False"},
        "Restrictions":{"value":""},"LicenseShortName":{"value":"Public domain"}}}]})
}

#[test]
fn ordered_reviewed_volumes_only() {
    let mut restricted = record(2, 102, "NDL502 漫画の春");
    restricted["imageinfo"][0]["extmetadata"]["Restrictions"]["value"] = json!("permission needed");
    let response = json!({"continue":{"gsroffset":LIMIT},"query":{"pages":[
        record(4,104,"NDL504 冬漫画 part2"), restricted,
        record(3,103,"NDL503 漫画小説"),record(1,101,"NDL501 春漫画"),
        record(5,105,"NDL505 漫画研究"),record(6,106,"Other 漫画")
    ]}});
    let page = results(&response, Kind::Manga, 0).expect("catalog");
    assert!(page.has_next_page);
    assert_eq!(page.books.len(), 2);
    assert_eq!(page.books[0].key, format!("{SITE}/{REV}/101/html"));
    assert!(page.books[1].title.contains("part2"));
    assert!(
        results(&response, Kind::Manhua, 0)
            .expect("wrong catalog")
            .books
            .is_empty()
    );
    assert!(results(&response, Kind::Manga, LIMIT).is_err());
}

#[test]
fn only_the_selected_edition_can_resolve() {
    let request = Request {
        work_key: format!("{REV}/42/with_html"),
        ..Request::default()
    };
    assert_eq!(
        Archive.content(&request).expect("index").work.kind,
        "manhua"
    );
    for part in [
        format!("{REV}/43"),
        format!("{REV}/042"),
        format!("{REV}/42?lang=zh"),
    ] {
        let query = Request {
            part_key: Some(part),
            ..request.clone()
        };
        assert!(matches!(Archive.resolve(&query), Err(Failure::Permission)));
    }
    assert!(identity(&format!("{REV}/0/html")).is_err());
    assert!(identity(&format!("{REV}/42/with_html/extra")).is_err());
    let row = record(1, 42, "NLC404-01JF2815-1785 時代漫畫");
    assert!(matches!(
        Scan::from_page(&row, Some(43)),
        Err(Failure::Stale)
    ));
    assert!(Scan::from_page(&row, None).is_ok());
}

#[test]
fn thumbnail_shape_and_limits() {
    let mut page = record(1, 32, "WZLib-DB-100 春漫畫 2");
    let filename = encode_query_component("WZLib-DB-100_春漫畫_2.pdf");
    let first = format!("{THUMB}/f/f2/{filename}/page1-960px-{filename}.jpg");
    page["imageinfo"][0]["thumburl"] = json!(format!("{first}?utm_source=example"));
    let scan = Scan::from_page(&page, Some(32)).expect("approved");
    let pages = scan.urls(&page).expect("ordered pages");
    assert_eq!(pages.len(), 8);
    assert_eq!(pages[0], first);
    assert_eq!(pages[7], first.replace("/page1-", "/page8-"));
    for url in [
        first.replace("thumb.wikimedia.org", "example.invalid"),
        first.replace("f2", ".."),
        first.replace("page1-", "page3-"),
    ] {
        page["imageinfo"][0]["thumburl"] = json!(url);
        assert!(scan.urls(&page).is_err());
    }
    page["imageinfo"][0]["pagecount"] = json!(129);
    assert!(!Scan::from_page(&page, None).expect("online").offline());
    page["imageinfo"][0]["pagecount"] = json!(513);
    assert!(Scan::from_page(&page, None).is_err());
}

#[test]
fn query_is_a_literal_and_filters_intersect() {
    let filter = |k: &str, v: &str| FilterValue {
        id: k.into(),
        value: v.into(),
    };
    let out = Archive
        .search(
            "抗戰",
            1,
            &[filter("language", "ja"), filter("format", "manhua")],
        )
        .expect("empty");
    assert!(out.books.is_empty());
    assert!(query(Kind::Manhua, "A\" OR filetype:bitmap").is_err());
    assert!(
        query(Kind::Manhua, "抗戰")
            .expect("query")
            .contains("intitle:\"抗戰\"")
    );
    assert!(Archive.search("x", 0, &[]).is_err());
}
