// SPDX-License-Identifier: Apache-2.0
//! The public DLE form is an optional write. Without negotiated writes the
//! same query filters two public catalog pages locally. Never retry a denial.
use super::{Catalog, Failure, Flemmix, Guest, Page, Request, Result, Web, web};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, HTTP_V2, WRITES},
    discovery,
    host::request::{Body, Request as Http},
    preferences,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterValue, Listing,
        SourceManifest,
    },
};

#[derive(Default)]
pub(crate) struct Public(Guest<Catalog, 5>);

impl Source for Public {
    fn manifest(&self) -> SourceManifest {
        self.0.manifest()
    }
    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }
    fn get_book_list(
        &self,
        id: &str,
        n: u32,
        f: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        self.0.get_book_list(id, n, f)
    }
    fn search(&self, q: &str, n: u32, f: &[FilterValue]) -> std::result::Result<BookPage, String> {
        self.0.search(q, n, f)
    }
    fn get_book_details(&self, path: &str) -> std::result::Result<BookDetails, String> {
        self.0.get_book_details(path)
    }
    fn get_chapters(&self, path: &str, n: Option<u32>) -> std::result::Result<ChapterPage, String> {
        self.0.get_chapters(path, n)
    }
    fn get_chapter_content(
        &self,
        key: &str,
    ) -> std::result::Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl ExtendedSource for Public {
    fn capabilities(&self) -> Vec<Capability> {
        let mut list = self.0.capabilities();
        list.extend([HTTP_V2.optional(), WRITES.optional()]);
        list
    }
    fn content(&self, r: &Request) -> Result<Page> {
        self.0.content(r)
    }
    fn resolve(&self, r: &Request) -> Result<Page> {
        self.0.resolve(r)
    }
    fn discovery(&self, r: &discovery::Request) -> Result<discovery::Response> {
        self.0.discovery(r)
    }
    fn preferences(&self) -> Result<preferences::Schema> {
        self.0.preferences()
    }
}

fn send(request: Http) -> Result<String> {
    let received = request.send().map_err(|e| match e.as_str() {
        "source.permission" => Failure::Permission,
        "source.authentication" => Failure::Authentication,
        "source.removed" => Failure::Removed,
        "source.verification" => Failure::Verification,
        "source.region" => Failure::Region,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        "source.invalid_response" => Failure::InvalidResponse,
        _ => Failure::Network,
    })?;
    if received.final_url != request.url {
        return Err(Failure::Permission);
    }
    if received
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || received.body.contains("<title>Just a moment...</title>")
        || received
            .body
            .contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match received.status {
        200 if !received.body.is_empty() && received.body.len() <= 2 * 1024 * 1024 => {
            Ok(received.body)
        }
        200 => Err(Failure::InvalidResponse),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        300..=399 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

pub(super) fn get(path: &str) -> Result<String> {
    web::route(path)?;
    let url = format!("{}/{path}", Flemmix::BASE);
    if HTTP_V2.supported() {
        send(Http::get(url))
    } else {
        web::fetch::<Flemmix>(&url)
    }
}

pub(super) fn search(term: &str, page: u32) -> Result<BookPage> {
    if HTTP_V2.supported() && WRITES.supported() {
        if page != 1 {
            return Ok(web::empty());
        }
        let form = Body::Form {
            fields: vec![
                ("do".into(), "search".into()),
                ("subaction".into(), "search".into()),
                ("story".into(), term.into()),
            ],
        };
        let response = send(Http::new("POST", format!("{}/", Flemmix::BASE)).with_body(form))?;
        return super::catalog(&response, None, page);
    }
    let terms = term.to_lowercase();
    let mut movies = Flemmix::list("movie", page)?;
    let series = Flemmix::list("tv", page)?;
    movies.books.extend(series.books);
    movies.books.retain(|item| {
        let name = item.title.to_lowercase();
        terms.split_whitespace().all(|s| name.contains(s))
    });
    movies.has_next_page =
        !movies.books.is_empty() && (movies.has_next_page || series.has_next_page);
    Ok(movies)
}
