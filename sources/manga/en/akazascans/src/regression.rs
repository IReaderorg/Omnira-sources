// SPDX-License-Identifier: Apache-2.0
// Pure guest inputs, no HTTP or ambient settings.
use super::*;

fn selected(urls: &[&str]) -> Result<Page, Failure> {
    let req = Request {
        work_key: "manga/example/".into(),
        part_key: Some("chapter/one/".into()),
        ..Request::default()
    };
    let mut row = ChapterRow {
        title: "Vol. 3 Chapter 5.5".into(),
        ..ChapterRow::default()
    };
    row.fill_numbers();
    selected_images(
        &req,
        &Edition::manga(),
        &row,
        urls.iter().map(|s| s.to_string()).collect(),
    )
}

#[test]
fn mixed_pages_keep_position_and_review_only_the_external_image() {
    let first = format!("{SITE}/pages/10.jpg");
    let last = format!("{SITE}/pages/2.jpg");
    let cdn = "https://images.example.test/read/one.jpg";
    let page = selected(&[&first, cdn, &last]).expect("one public candidate");
    let part = &page.work.parts[0];
    assert_eq!(part.number.as_deref(), Some("5.5"));
    assert_eq!(part.collection_key.as_deref(), Some("volume-3"));
    assert_eq!(page.work.collections[0].number, Some(3));
    let images = &part.segments;
    assert_eq!(images.len(), 3);
    assert_eq!(images[0].tracks[0].url.as_deref(), Some(first.as_str()));
    assert_eq!(images[1].tracks[0].url.as_deref(), Some(cdn));
    assert_eq!(images[2].tracks[0].url.as_deref(), Some(last.as_str()));
    assert!(images[0].metadata.is_empty());
    assert!(images[1].metadata.contains_key("omnira.illustrated"));
    assert!(images[2].metadata.is_empty());
}

#[test]
fn multiple_unapproved_hosts_and_non_public_paths_are_denied() {
    assert!(
        selected(&[
            "https://one.example.test/1.jpg",
            "https://two.example.test/2.jpg"
        ])
        .is_err()
    );
    assert!(selected(&["https://one.example.test/1.jpg?temporary=1"]).is_err());
    assert!(selected(&["https://one.example.test/../2.jpg"]).is_err());
}

#[test]
fn title_digits_are_not_chapter_numbers() {
    let mut row = ChapterRow {
        title: "The 42 Gardens".into(),
        ..ChapterRow::default()
    };
    row.fill_numbers();
    assert_eq!(row.number, None);
    row.title = "Chapter 7".into();
    row.number = Some(4.0);
    row.fill_numbers();
    assert_eq!(row.number, Some(4.0));
}
