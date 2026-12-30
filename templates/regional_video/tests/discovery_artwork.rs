// SPDX-License-Identifier: Apache-2.0
use omnira_regional_video::{
    Guest, Site,
    raghav::{Catalog, Raghav, Show},
};
use omnira_source_sdk::{
    ExtendedSource,
    capabilities::Failure,
    discovery::{Query, Request, Response},
    protocol::{BookItem, BookPage},
};

struct Fixture;

impl Catalog for Fixture {
    const ID: &'static str = "org.omnira.test.posters";
    const NAME: &'static str = "Posters";
    const BASE: &'static str = "https://catalog.example";
    const PATH: &'static str = "info";
    const INFO: &'static str = "Offline discovery fixture";

    fn query(_: &str, _: u32, _: Option<&str>) -> Result<BookPage, Failure> {
        let books = [
            Some("https://catalog.example/images/one.jpg"),
            None,
            Some("https://catalog.example.unrelated.test/images/three.jpg"),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, cover)| BookItem {
            key: format!("{}/info/{}", Self::BASE, index + 1),
            title: format!("Title {}", index + 1),
            author: None,
            cover_url: cover.map(str::to_owned),
        })
        .collect();
        Ok(BookPage {
            books,
            has_next_page: true,
        })
    }

    fn show(_: u32) -> Result<Show, Failure> {
        Err(Failure::Unsupported)
    }
}

#[test]
fn discovery_preserves_local_artwork_and_partial_results_without_a_cdn_capability() {
    type Provider = Raghav<Fixture>;
    let guest = Guest::<Provider>::default();
    let request = Request::Query(Box::new(Query {
        section: Provider::LISTS[0].0.into(),
        ..Query::default()
    }));
    let Response::Page(page) = guest.discovery(&request).expect("catalog") else {
        panic!("expected results");
    };
    assert_eq!(page.items.len(), 3);
    assert_eq!(
        page.items[0].cover_url.as_deref(),
        Some("https://catalog.example/images/one.jpg")
    );
    assert_eq!(page.items[0].book_url, "https://catalog.example/info/1");
    assert!(page.items[1].cover_url.is_none());
    assert!(page.items[2].cover_url.is_none());
    assert!(page.next_cursor.is_some());
}
