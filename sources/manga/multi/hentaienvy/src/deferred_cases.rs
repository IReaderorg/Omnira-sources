// SPDX-License-Identifier: Apache-2.0
use super::*;

fn resolve(asset: Option<&str>, outside: bool) -> Result<Page, Failure> {
    let request = Request {
        work_key: "gallery/42/".into(),
        part_key: Some("gallery/42/".into()),
        asset_key: asset.map(str::to_owned),
        ..Request::default()
    };
    let row = ChapterRow {
        key: format!("{SITE}/gallery/42/"),
        title: "Synthetic".into(),
        language: Some("es".into()),
        ..ChapterRow::default()
    };
    let plan = DeferredGallery {
        count: 12,
        image: if outside {
            |_, _| Ok("https://ungranted.example.test/page.jpg".into())
        } else {
            |_, i| Ok(format!("{SITE}/synthetic/{i}.jpg"))
        },
    };
    deferred_gallery(&request, &Edition::manga(), &row, &plan)
}

#[test]
fn long_gallery_defers_without_inventing_an_image_origin() {
    let page = resolve(None, false).expect("bounded page descriptors");
    let part = &page.work.parts[0];
    assert_eq!(part.language.as_deref(), Some("es"));
    assert_eq!(part.segments.len(), 12);
    assert!(part.segments.iter().all(|s| s.tracks[0].url.is_none()));
    let selected = resolve(Some("image-10"), false).expect("selected item");
    let items = &selected.work.parts[0].segments;
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].tracks[0].url,
        Some(format!("{SITE}/synthetic/10.jpg"))
    );
    assert!(matches!(
        resolve(Some("image-13"), false),
        Err(Failure::Permission)
    ));
    assert!(matches!(
        resolve(Some("image-1"), true),
        Err(Failure::Permission)
    ));
}
