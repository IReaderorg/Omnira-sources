//! Rust adaptation of src/all/qtoonunoriginal. See NOTICE.
use mihon_illustrated::{Guest, INVALID, LIMIT, Site};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, PAGINATION},
    content,
    host::pagination,
    protocol::*,
    simple::encode_query_component as encode,
};

static SITE: Site = Site {
    id: "org.omnira.multi.qtoonunoriginal",
    name: "Qtoon (unoriginal)",
    lang: "multi",
    origins: &["https://qtoon.org"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public episode links selected from the current series index.",
};

#[derive(Default)]
struct Provider;

impl mihon_episodes::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const MODE: mihon_episodes::Mode = mihon_episodes::Mode::Qtoon;
}

// QtoonUnoriginal.kt getListing advances over full site pages without a
// translated comic. Keep this provider's pagination policy out of other readers.
type Reader = Guest<mihon_episodes::Family<Provider>, 3>;
#[derive(Default)]
struct Extension(Reader);

const MAX_SCAN: u32 = 8;
const MAX_PAGE: u32 = 10_000;

fn scope(listing: &str, query: &str, filters: &[FilterValue]) -> Result<String, String> {
    if query.len() > 256 || filters.len() > 3 || filters.iter().any(|f| f.value.len() > 256) {
        return Err(LIMIT.into());
    }
    let mut fields = Vec::new();
    for field in filters {
        if !matches!(field.id.as_str(), "lang" | "genre" | "sort")
            || fields.iter().any(|(id, _)| *id == field.id.as_str())
        {
            return Err("source.invalid".into());
        }
        fields.push((field.id.as_str(), field.value.as_str()));
    }
    fields.sort_unstable();
    let mut path = format!("qtoon/{listing}?q={}", encode(query.trim()));
    for (id, value) in fields {
        path.push_str(&format!("&{id}={}", encode(value)));
    }
    Ok(path)
}

// The shared card parser computes has_next_page from the unfiltered 48-card
// response. Never infer a continuation from the number of translated matches.
fn walk(
    page: u32,
    saved: Option<u32>,
    mut fetch: impl FnMut(u32) -> Result<BookPage, String>,
) -> Result<(BookPage, Option<u32>), String> {
    let mut site_page = saved.unwrap_or(1);
    let mut skip = if saved.is_some() { 0 } else { page - 1 };
    if skip >= MAX_SCAN {
        return Err(Failure::Stale.into());
    }
    for _ in 0..MAX_SCAN {
        let mut result = fetch(site_page)?;
        if !result.books.is_empty() {
            if skip == 0 {
                let next = result.has_next_page.then_some(site_page + 1);
                return Ok((result, next));
            }
            skip -= 1;
        }
        if !result.has_next_page {
            result.books.clear();
            return Ok((result, None));
        }
        site_page += 1;
    }
    Err(LIMIT.into())
}

fn listing_page(
    listing: &str,
    query: &str,
    page: u32,
    filters: &[FilterValue],
    fetch: impl FnMut(u32) -> Result<BookPage, String>,
) -> Result<BookPage, String> {
    if !(1..=MAX_PAGE).contains(&page) {
        return Err(INVALID.into());
    }
    let path = scope(listing, query, filters)?;
    let supported = PAGINATION.supported();
    let saved = if supported {
        pagination::resume(&path, page)?
            .map(|hint| {
                hint.parse::<u32>()
                    .ok()
                    .filter(|n| (page..=1 + (page - 1) * MAX_SCAN).contains(n))
                    .ok_or(Failure::Stale)
            })
            .transpose()?
    } else {
        None
    };
    // A missing or expired hint requires rebuilding from the start. Starting
    // at the logical page would repeat a match after a sparse page.
    let (result, next) = walk(page, saved, fetch)?;
    if let Some(site_page) = next {
        if page == MAX_PAGE {
            return Err(LIMIT.into());
        }
        if supported {
            pagination::remember(&path, page + 1, &site_page.to_string())?;
        }
    }
    Ok(result)
}

impl Source for Extension {
    fn manifest(&self) -> SourceManifest {
        self.0.manifest()
    }
    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }
    fn filters(&self) -> Vec<FilterDef> {
        self.0.filters()
    }
    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> Result<BookPage, String> {
        if !matches!(id, "popular" | "latest") {
            return Err(Failure::Unsupported.into());
        }
        listing_page(id, "", page, fields, |n| {
            self.0.get_book_list(id, n, fields)
        })
    }
    fn search(&self, query: &str, page: u32, fields: &[FilterValue]) -> Result<BookPage, String> {
        if query.contains("://") {
            return self.0.search(query, page, fields);
        }
        listing_page("search", query, page, fields, |n| {
            self.0.search(query, n, fields)
        })
    }
    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        self.0.get_book_details(key)
    }
    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        self.0.get_chapters(key, page)
    }
    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl ExtendedSource for Extension {
    fn capabilities(&self) -> Vec<Capability> {
        let mut caps = self.0.capabilities();
        caps.push(PAGINATION.optional());
        caps
    }
    fn content(&self, req: &content::Request) -> Result<content::Page, Failure> {
        self.0.content(req)
    }
    fn resolve(&self, req: &content::Request) -> Result<content::Page, Failure> {
        self.0.resolve(req)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_and_cold_walk_agree_without_repeating_hits() -> Result<(), String> {
        let fetch = |n: u32| {
            Ok(BookPage {
                books: if n == 2 || n == 4 {
                    vec![BookItem {
                        key: n.to_string(),
                        title: n.to_string(),
                        author: None,
                        cover_url: None,
                    }]
                } else {
                    vec![]
                },
                has_next_page: n < 4,
            })
        };
        let (first, hint) = walk(1, None, fetch)?;
        assert_eq!(first.books[0].key, "2");
        assert_eq!(hint, Some(3));
        let mut requests = vec![];
        let (second, next) = walk(2, hint, |n| {
            requests.push(n);
            fetch(n)
        })?;
        assert_eq!(requests, [3, 4]);
        assert_eq!(next, None);
        assert_eq!(second.books[0].key, "4");
        assert_eq!(second.books[0].key, walk(2, None, fetch)?.0.books[0].key);
        Ok(())
    }

    #[test]
    fn hints_are_query_and_edition_specific() -> Result<(), String> {
        let field = |id: &str, value: &str| FilterValue {
            id: id.into(),
            value: value.into(),
        };
        let fields = [field("lang", "Français"), field("genre", "a&b")];
        let a = scope("search", "a", &fields)?;
        assert_eq!(
            a,
            scope(
                "search",
                "a",
                &[field("genre", "a&b"), field("lang", "Français")]
            )?
        );
        assert_ne!(
            a,
            scope("search", "a&genre=a&b", &[field("lang", "Français")])?
        );
        assert_ne!(
            a,
            scope(
                "search",
                "a",
                &[field("genre", "a&b"), field("lang", "English")]
            )?
        );
        assert_ne!(
            scope("popular", "", &fields)?,
            scope("latest", "", &fields)?
        );
        Ok(())
    }
}
omnira_source_sdk::export_extended_source!(Extension);
