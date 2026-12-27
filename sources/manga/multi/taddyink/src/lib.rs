//! Independent Rust adaptation of Keiyoushi extensions-source/src/all/taddyink
//! (Apache-2.0). Uses Taddy's original public SSS feeds, no mirrors or sessions.
//! https://taddy.org/terms-of-service/developer-policy
use nextreader_source_sdk::{Source, host, protocol::*, simple::encode_query_component};
use serde::Deserialize;

mod illustrated;
mod series;
use series::Series;
#[cfg(test)]
mod tests;

const SITE: &str = "https://taddy.org";
const FEED: &str = "https://taddy.org/feeds/sss/comicseries/";
const COVERS: &str = "https://ax1.taddy.org";
const PAGES: &str = "https://ay1.taddy.org";
const DESCRIPTION: &str = "Public Taddy Ink feeds. Ratings are checked on opening. Adult, unrated and locked issues are unavailable.";
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const UNSUPPORTED: &str = "source.unsupported";
const LIMIT: usize = 25;
const ISSUES_PER_PAGE: usize = 256;
const GENRES: &[&str] = &[
    "All",
    "Action",
    "Comedy",
    "Drama",
    "Educational",
    "Fantasy",
    "Historical",
    "Horror",
    "Inspirational",
    "Mystery",
    "Romance",
    "Sci Fi",
    "Slice of Life",
    "Superhero",
    "Supernatural",
    "Wholesome",
    "BL",
    "GL",
    "LGBTQ+",
    "Thriller",
    "Zombies",
    "Post Apocalyptic",
    "School",
    "Sports",
    "Animals",
    "Gaming",
];

#[derive(Default)]
struct Taddy;
nextreader_source_sdk::export_extended_source!(Taddy);

fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(n, b)| match n {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

fn request<T: serde::de::DeserializeOwned>(url: String) -> Result<T, String> {
    let mut req = HostHttpRequest::get(url);
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let r = host::http::request(&req)?;
    if r.final_url != req.url {
        return Err(DENIED.into());
    }
    match r.status {
        200 => serde_json::from_str(&r.body).map_err(|_| INVALID.to_owned()),
        401 | 403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn directory_filters(filters: &[FilterValue]) -> Result<String, String> {
    let mut params = String::new();
    let mut seen = std::collections::BTreeSet::new();
    for f in filters {
        let v = f.value.trim();
        if !seen.insert(&f.id) || v.len() > 256 {
            return Err(UNSUPPORTED.into());
        }
        match f.id.as_str() {
            "genre" if GENRES.contains(&v) => {
                if v != "All" {
                    params.push_str("&genre=COMICSERIES_");
                    params.push_str(
                        &v.trim_end_matches('+')
                            .to_ascii_uppercase()
                            .replace(' ', "_"),
                    );
                }
            }
            "creator" | "tags" => {
                if !v.is_empty() {
                    params.push_str(&format!("&{}={}", f.id, encode_query_component(v)));
                }
            }
            _ => return Err(UNSUPPORTED.into()),
        }
    }
    Ok(params)
}

fn directory_url(query: &str, page: u32, filters: &[FilterValue]) -> Result<String, String> {
    if page == 0 || query.len() > 512 {
        return Err("source.limit".into());
    }
    let params = directory_filters(filters)?;
    let action = if query.is_empty() && params.is_empty() {
        "list?".into()
    } else {
        format!("search?q={}&", encode_query_component(query))
    };
    Ok(format!(
        "{SITE}/feeds/directory/{action}lang=&taddyType=comicseries&ua=omnira&page={page}&limit={LIMIT}{params}"
    ))
}

#[derive(Deserialize)]
struct Directory {
    status: String,
    comicseries: Vec<Row>,
}
#[derive(Deserialize)]
struct Row {
    identifier: String,
    url: String,
    name: String,
    creators: Option<Vec<Creator>>,
}
#[derive(Deserialize)]
struct Creator {
    name: Option<String>,
}

fn author(creators: Option<Vec<Creator>>) -> Option<String> {
    let names = creators
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| c.name)
        .filter(|name| !name.trim().is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    (!names.is_empty()).then_some(names)
}

fn browse(query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
    let d: Directory = request(directory_url(query, page, filters)?)?;
    if d.status != "success" || d.comicseries.len() > LIMIT {
        return Err(INVALID.into());
    }
    let mut books = Vec::new();
    for row in d.comicseries {
        if !valid_id(&row.identifier)
            || row.url != format!("{FEED}{}", row.identifier)
            || row.name.trim().is_empty()
        {
            return Err(INVALID.into());
        }
        // The directory omits ratings. Only the rated feed may expose art.
        books.push(BookItem {
            key: row.url,
            title: row.name,
            author: author(row.creators),
            cover_url: None,
        });
    }
    Ok(BookPage {
        has_next_page: books.len() == LIMIT,
        books,
    })
}

impl Source for Taddy {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.taddyink".into(),
            name: "Taddy Ink".into(),
            lang: "multi".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.into(), COVERS.into(), PAGES.into()],
            supports_latest: false,
            description: DESCRIPTION.into(),
        }
    }
    fn listings(&self) -> Vec<Listing> {
        vec![Listing::popular()]
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            FilterDef::Select {
                id: "genre".into(),
                label: "Genre".into(),
                options: GENRES.iter().map(|g| (*g).into()).collect(),
            },
            FilterDef::Text {
                id: "creator".into(),
                label: "Creator".into(),
            },
            FilterDef::Text {
                id: "tags".into(),
                label: "Tags".into(),
            },
        ]
    }
    fn get_book_list(
        &self,
        listing_id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if listing_id != "popular" {
            return Err(UNSUPPORTED.into());
        }
        browse("", page, filters)
    }
    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        let query = query.trim();
        if !query.contains("://") {
            return browse(query, page, filters);
        }
        // Never forward a pasted URL as a search term or follow it as a redirect.
        if !query.strip_prefix(FEED).is_some_and(valid_id) {
            return Err(DENIED.into());
        }
        if page != 1 || !directory_filters(filters)?.is_empty() {
            return Err(UNSUPPORTED.into());
        }
        let item = Series::fetch(query)?.details();
        Ok(BookPage {
            books: vec![BookItem {
                key: item.key,
                title: item.title,
                author: item.author,
                cover_url: item.cover_url,
            }],
            has_next_page: false,
        })
    }
    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        Ok(Series::fetch(key)?.details())
    }
    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let start = (page.unwrap_or(1) as usize)
            .checked_sub(1)
            .and_then(|n| n.checked_mul(ISSUES_PER_PAGE))
            .ok_or(UNSUPPORTED)?;
        let feed = Series::fetch(key)?;
        let has_next_page = feed.issues.len().saturating_sub(start) > ISSUES_PER_PAGE;
        let chapters = feed
            .issues
            .into_iter()
            .skip(start)
            .take(ISSUES_PER_PAGE)
            .map(|i| ChapterItem {
                key: format!("{key}#{}", i.identifier),
                title: i.name,
                number: None,
                date_upload: None,
            })
            .collect();
        Ok(ChapterPage {
            chapters,
            has_next_page,
        })
    }
    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let (book, id) = key
            .split_once('#')
            .filter(|(_, i)| valid_id(i))
            .ok_or(DENIED)?;
        let pages = Series::fetch(book)?.issue(id)?.pages()?;
        // A larger issue can still use the illustrated reader. Never hand
        // an incomplete issue to the 128-image legacy chapter assembler.
        if pages.len() > 128 {
            return Err("source.limit".into());
        }
        Ok(pages
            .into_iter()
            .map(|url| ChapterPageContent::ImageUrl { url, alt: None })
            .collect())
    }
}
