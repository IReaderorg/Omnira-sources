//! Offline IReader migration example. Only the transport knows the fixture routes.
use nextreader_source_sdk::{
    Source,
    protocol::{
        BookItem, BookPage, ChapterItem, ChapterPage, ChapterPageContent, FilterDef, FilterValue,
        HostHttpRequest, HostHttpResponse, Listing, SourceManifest,
    },
    templates::{Page, catalog::Select},
};
use nextreader_template_simple_html::factory::{
    Browse, Definition, Factory, ListingRoute, Operation, Route, Site, Use,
};

const ORIGIN: &str = "https://shelf.example.test";
const BOOK: &str = "https://shelf.example.test/books/7";
const CHAPTER: &str = "https://shelf.example.test/chapters/42";
const REGION: Select<'static> = Select {
    id: "region",
    label: "Region",
    options: &[("All", ""), ("Korean", "korean-novel")],
};

#[derive(Default)]
struct Shelf;

impl Site for Shelf {
    fn definition(&self) -> Definition<'_> {
        let mut def = Definition::custom(SourceManifest {
            id: "test.novel.shelf".into(),
            name: "Shelf".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![ORIGIN.into()],
            supports_latest: false,
            description: String::new(),
        });
        def.listings = &[ListingRoute {
            id: "popular",
            label: "Popular",
            route: Route {
                pattern: "/books?sort=popular",
                next: None,
            },
        }];
        def.search = Some(Route {
            pattern: "/find?q={query}&page={page}",
            next: Some("a.next"),
        });
        def
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![REGION.definition()]
    }

    // Delegate after normalizing the query. Listing uses Site::list unchanged.
    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        self.definition()
            .fetch_catalog(self, Browse::Search(query.trim()), page, filters)
    }

    fn request(
        &self,
        def: &Definition<'_>,
        action: Operation<'_>,
    ) -> Result<HostHttpRequest, String> {
        let Operation::Catalog(browse, page, filters) = action else {
            return def.request(action);
        };
        // Filter.Select sends a label. Only the paired provider slug goes on the wire.
        let mut url = def.catalog_page(browse, page)?.url().to_owned();
        if let Some(region) = REGION.selected(filters)?.filter(|slug| !slug.is_empty()) {
            url.push_str("&region=");
            url.push_str(region);
        }
        Ok(HostHttpRequest::get(url))
    }

    // In-memory response fixtures. No request reaches the host.
    fn send(&self, request: &HostHttpRequest) -> Result<HostHttpResponse, String> {
        let (body, next) = match request.url.strip_prefix(ORIGIN) {
            Some("/books?sort=popular" | "/find?q=Sea%20%26%20Sky&page=2&region=korean-novel") => {
                ("/books/7\tSea & Sky", None)
            }
            Some("/find?q=Sea%20%26%20Sky&page=1&region=korean-novel") => ("ad", Some("2")),
            _ => return Err("fixture.unexpected_request".into()),
        };
        let mut response = HostHttpResponse {
            status: 200,
            final_url: request.url.clone(),
            headers: Default::default(),
            body: body.into(),
        };
        if let Some(number) = next {
            response.headers.insert("x-next-page".into(), number.into());
        }
        Ok(response)
    }

    fn parse_catalog(
        &self,
        def: &Definition<'_>,
        _: Browse<'_>,
        _: u32,
        _: &[FilterValue],
        response: &HostHttpResponse,
    ) -> Result<BookPage, String> {
        let mut page = Page {
            items: Vec::new(),
            next: response.headers.get("x-next-page").cloned(),
        };
        for row in response.body.lines() {
            if row == "ad" {
                page.items.push(None);
                continue;
            }
            let (path, title) = row.split_once('\t').ok_or("source.invalid_response")?;
            page.items.push(Some(BookItem {
                key: def.link(&response.final_url, path, Use::Page)?,
                title: title.into(),
                author: None,
                cover_url: None,
            }));
        }
        // A provider page containing only skipped rows can still have a successor.
        Ok(page.flatten().into())
    }

    fn chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        if key != BOOK || page.unwrap_or(1) != 1 {
            return Err("source.invalid".into());
        }
        Ok(ChapterPage {
            chapters: vec![ChapterItem {
                key: CHAPTER.into(),
                title: "The crossing".into(),
                number: Some(1.0),
                date_upload: None,
            }],
            has_next_page: false,
        })
    }

    // Bypass the HTML content default: this fixture already has ordered text blocks.
    fn content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        if key != CHAPTER {
            return Err("source.invalid".into());
        }
        Ok(["The tide turned.", "The boat left."]
            .into_iter()
            .map(|text| ChapterPageContent::Text { text: text.into() })
            .collect())
    }
}

#[test]
fn listing_and_filtered_search_open_the_same_chapter() -> Result<(), String> {
    Shelf.definition().validate()?;
    let source = Factory::<Shelf>::default();
    assert_eq!(source.listings(), [Listing::popular()]);
    let listing = source.get_book_list("popular", 1, &[])?;
    assert!(!listing.has_next_page);
    assert_eq!(listing.books[0].key, BOOK);

    let [FilterDef::Select { id, options, .. }] = &source.filters()[..] else {
        panic!("expected the region selector");
    };
    assert_eq!(options, &["All", "Korean"]);
    let filters = [FilterValue {
        id: id.clone(),
        value: options[1].clone(),
    }];
    let first = source.search(" Sea & Sky ", 1, &filters)?;
    assert!(first.books.is_empty() && first.has_next_page);
    let last = source.search("Sea & Sky", 2, &filters)?;
    assert_eq!(last, listing);

    let chapters = source.get_chapters(&last.books[0].key, None)?;
    assert!(!chapters.has_next_page);
    let text = source.get_chapter_content(&chapters.chapters[0].key)?;
    assert!(matches!(
        &text[..],
        [ChapterPageContent::Text { text: a }, ChapterPageContent::Text { text: b }]
            if a == "The tide turned." && b == "The boat left."
    ));
    assert!(source.get_chapter_content(BOOK).is_err());
    Ok(())
}
