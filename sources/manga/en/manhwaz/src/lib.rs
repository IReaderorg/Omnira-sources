//! ManhwaZ Rust WASM source adapted from Keiyoushi `extensions-source@79b9d048914d`
//! (`src/en/manhwaz`). Uses the public QToon JSON API and supports both ABI 1
//! chapter reading and Content v1 illustrated manhwa lookup.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
    host::http,
    protocol::*,
    simple::encode_query_component,
};
use serde::Deserialize;

const SITE: &str = "https://manhwaz.cc";
const API: &str = "https://api.qtoon.ai/api/v1";
const IMG_CDN: &str = "https://img.qtoon.ai";
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_PAGES: usize = 512;

const SORT_LABELS: &[&str] = &[
    "Default",
    "Latest",
    "Popular",
    "Most viewed",
    "Rating",
    "New",
];
const STATUS_LABELS: &[&str] = &[
    "All",
    "Ongoing",
    "Completed",
    "Hiatus",
    "Cancelled",
    "Upcoming",
];

#[derive(Default)]
struct ManhwaZ;

nextreader_source_sdk::export_extended_source!(ManhwaZ);

#[derive(Deserialize)]
struct SeriesListDto {
    items: Vec<SeriesDto>,
    total_pages: u32,
}

#[derive(Deserialize)]
struct SeriesDto {
    slug: String,
    title: String,
    #[serde(default)]
    cover_image_url: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    authors: Vec<AuthorDto>,
}

#[derive(Deserialize)]
struct AuthorDto {
    name: String,
    #[serde(default)]
    roles: Vec<String>,
}

#[derive(Deserialize)]
struct ChapterListDto {
    items: Vec<ChapterDto>,
    total_pages: u32,
}

#[derive(Deserialize)]
struct ChapterDto {
    id: u64,
    slug: String,
    title: String,
    #[serde(default)]
    chapter_number: Option<f64>,
}

#[derive(Deserialize)]
struct PageListDto {
    pages: Vec<PageDto>,
}

#[derive(Deserialize)]
struct PageDto {
    image_url: String,
}

fn is_safe_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !value.contains("..")
}

fn is_allowed_image_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://img.qtoon.ai/")
        .or_else(|| url.strip_prefix("https://manhwaz.cc/"))
    else {
        return false;
    };
    !rest.is_empty()
        && url.len() <= 1024
        && !rest.contains(['\r', '\n', '\t', ' ', '\\'])
        && !rest.split('/').any(|s| matches!(s, "." | ".."))
}

fn parse_book_key(book_key: &str) -> Result<&str, String> {
    let slug = book_key
        .strip_prefix("https://manhwaz.cc/webtoon/")
        .ok_or(DENIED)?;
    if !is_safe_slug(slug) {
        return Err(DENIED.into());
    }
    Ok(slug)
}

fn parse_work_key(work_key: &str) -> Result<&str, Failure> {
    let slug = work_key
        .strip_prefix("webtoon/")
        .ok_or(Failure::Permission)?;
    if !is_safe_slug(slug) {
        return Err(Failure::Permission);
    }
    Ok(slug)
}

fn parse_chapter_path(rest: &str) -> Result<(&str, &str), String> {
    let (slug, chapter_slug) = rest.split_once('/').ok_or(DENIED)?;
    if !is_safe_slug(slug) || !is_safe_slug(chapter_slug) {
        return Err(DENIED.into());
    }
    Ok((slug, chapter_slug))
}

fn parse_chapter_key(chapter_key: &str) -> Result<(&str, &str), String> {
    let rest = chapter_key
        .strip_prefix("https://manhwaz.cc/webtoon/")
        .ok_or(DENIED)?;
    parse_chapter_path(rest)
}

fn sort_param(label: &str) -> Option<&'static str> {
    match label {
        "Latest" => Some("latest"),
        "Popular" => Some("popular"),
        "Most viewed" => Some("views"),
        "Rating" => Some("rating"),
        "New" => Some("new"),
        _ => None,
    }
}

fn status_param(label: &str) -> Option<&'static str> {
    match label {
        "Ongoing" => Some("ongoing"),
        "Completed" => Some("completed"),
        "Hiatus" => Some("hiatus"),
        "Cancelled" => Some("cancelled"),
        "Upcoming" => Some("upcoming"),
        _ => None,
    }
}

fn filter_value<'a>(filters: &'a [FilterValue], id: &str) -> Option<&'a str> {
    filters
        .iter()
        .find(|f| f.id == id)
        .map(|f| f.value.as_str())
}

fn authors_text(authors: &[AuthorDto]) -> Option<String> {
    let preferred: Vec<&str> = authors
        .iter()
        .filter(|a| a.roles.iter().any(|r| r.eq_ignore_ascii_case("author")))
        .map(|a| a.name.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let list = if !preferred.is_empty() {
        preferred
    } else {
        authors
            .iter()
            .map(|a| a.name.trim())
            .filter(|s| !s.is_empty())
            .collect()
    };
    (!list.is_empty()).then(|| list.join(", "))
}

fn map_status(raw: Option<&str>) -> Option<String> {
    match raw?.trim().to_ascii_lowercase().as_str() {
        "ongoing" => Some("Ongoing".into()),
        "completed" => Some("Completed".into()),
        "hiatus" => Some("Hiatus".into()),
        "cancelled" => Some("Cancelled".into()),
        "upcoming" => Some("Upcoming".into()),
        _ => None,
    }
}

fn to_book_item(row: &SeriesDto) -> Option<BookItem> {
    if !is_safe_slug(&row.slug) {
        return None;
    }
    let title = row.title.trim();
    if title.is_empty() {
        return None;
    }
    let cover_url = row
        .cover_image_url
        .as_deref()
        .map(str::trim)
        .filter(|url| is_allowed_image_url(url))
        .map(str::to_owned);
    Some(BookItem {
        key: format!("{SITE}/webtoon/{}", row.slug),
        title: title.to_owned(),
        author: authors_text(&row.authors),
        cover_url,
    })
}

fn api_get<T: for<'de> Deserialize<'de>>(path_and_query: &str) -> Result<T, String> {
    let url = format!("{API}{path_and_query}");
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let response = http::request(&req)?;
    if response.final_url != req.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 => {}
        401 | 403 => return Err(DENIED.into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    if response.body.len() > MAX_BODY_BYTES {
        return Err("source.limit".into());
    }
    serde_json::from_str(&response.body).map_err(|_| INVALID.into())
}

fn fetch_series_list(
    page: u32,
    sort: Option<&str>,
    query: Option<&str>,
    status: Option<&str>,
) -> Result<BookPage, String> {
    if page == 0 || page > 10_000 {
        return Err("source.limit".into());
    }
    let mut qs = format!("/series?page={page}&page_size=60");
    if let Some(value) = sort {
        qs.push_str("&sort=");
        qs.push_str(value);
    }
    if let Some(value) = query {
        qs.push_str("&q=");
        qs.push_str(&encode_query_component(value));
    }
    if let Some(value) = status {
        qs.push_str("&status=");
        qs.push_str(value);
    }
    let list: SeriesListDto = api_get(&qs)?;
    let books = list.items.iter().filter_map(to_book_item).collect();
    Ok(BookPage {
        books,
        has_next_page: page < list.total_pages,
    })
}

fn fetch_chapter_pages(
    slug: &str,
    chapter_slug: &str,
) -> Result<(ChapterDto, Vec<String>), String> {
    let chapter: ChapterDto = api_get(&format!("/series/{slug}/chapters/{chapter_slug}"))?;
    if chapter.id == 0 || chapter.slug != chapter_slug {
        return Err(INVALID.into());
    }
    let page_list: PageListDto = api_get(&format!("/chapters/{}/pages", chapter.id))?;
    if page_list.pages.is_empty() || page_list.pages.len() > MAX_PAGES {
        return Err(INVALID.into());
    }
    let mut urls = Vec::with_capacity(page_list.pages.len());
    for p in page_list.pages {
        let url = p.image_url.trim();
        if !is_allowed_image_url(url) {
            return Err(DENIED.into());
        }
        urls.push(url.to_owned());
    }
    Ok((chapter, urls))
}

fn page_cursor(cursor: Option<&str>) -> Result<u32, Failure> {
    match cursor {
        None => Ok(1),
        Some("2") => Ok(2),
        Some("3") => Ok(3),
        Some("4") => Ok(4),
        _ => Err(Failure::InvalidResponse),
    }
}

fn map_failure(err: String) -> Failure {
    match err.as_str() {
        DENIED => Failure::Permission,
        INVALID => Failure::InvalidResponse,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        "source.unsupported" => Failure::Unsupported,
        _ => Failure::Network,
    }
}

impl Source for ManhwaZ {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.en.manhwaz".into(),
            name: "ManhwaZ".into(),
            lang: "en".into(),
            version: 2,
            nsfw: true,
            base_urls: vec![SITE.into(), "https://api.qtoon.ai".into(), IMG_CDN.into()],
            supports_latest: true,
            description: "Reads English manhwa and webtoon series from ManhwaZ.".into(),
        }
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![
            FilterDef::Select {
                id: "sort".into(),
                label: "Sort by".into(),
                options: SORT_LABELS.iter().map(|s| (*s).to_owned()).collect(),
            },
            FilterDef::Select {
                id: "status".into(),
                label: "Status".into(),
                options: STATUS_LABELS.iter().map(|s| (*s).to_owned()).collect(),
            },
        ]
    }

    fn get_book_list(
        &self,
        listing_id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        let sort = match listing_id {
            "popular" => "popular",
            "latest" => "latest",
            _ => return Err("source.unsupported".into()),
        };
        let status = filter_value(filters, "status").and_then(status_param);
        fetch_series_list(page, Some(sort), None, status)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        let trimmed = query.trim();
        if trimmed.len() > 256 {
            return Err("source.limit".into());
        }
        let sort = filter_value(filters, "sort").and_then(sort_param);
        let status = filter_value(filters, "status").and_then(status_param);
        fetch_series_list(page, sort, (!trimmed.is_empty()).then_some(trimmed), status)
    }

    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        let slug = parse_book_key(book_key)?;
        let row: SeriesDto = api_get(&format!("/series/{slug}"))?;
        if row.slug != slug {
            return Err(INVALID.into());
        }
        let title = row.title.trim();
        if title.is_empty() {
            return Err(INVALID.into());
        }
        Ok(BookDetails {
            key: format!("{SITE}/webtoon/{slug}"),
            title: title.to_owned(),
            author: authors_text(&row.authors),
            status: map_status(row.status.as_deref()),
            cover_url: row
                .cover_image_url
                .as_deref()
                .map(str::trim)
                .filter(|u| is_allowed_image_url(u))
                .map(str::to_owned),
            description: row
                .description
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            genres: row
                .genres
                .into_iter()
                .map(|g| g.trim().to_owned())
                .filter(|g| !g.is_empty())
                .collect(),
        })
    }

    fn get_chapters(&self, book_key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let slug = parse_book_key(book_key)?;
        let p = page.unwrap_or(1);
        if p == 0 || p > 100 {
            return Err("source.limit".into());
        }
        let list: ChapterListDto = api_get(&format!(
            "/series/{slug}/chapters?page={p}&page_size=200&order=asc"
        ))?;
        let mut chapters = Vec::with_capacity(list.items.len());
        for row in list.items {
            if !is_safe_slug(&row.slug) {
                return Err(INVALID.into());
            }
            let title = row.title.trim();
            if title.is_empty() {
                return Err(INVALID.into());
            }
            chapters.push(ChapterItem {
                key: format!("{SITE}/webtoon/{slug}/{}", row.slug),
                title: title.to_owned(),
                number: row
                    .chapter_number
                    .filter(|n| n.is_finite())
                    .map(|n| n as f32),
                date_upload: None,
            });
        }
        Ok(ChapterPage {
            chapters,
            has_next_page: p < list.total_pages,
        })
    }

    fn get_chapter_content(&self, chapter_key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let (slug, chapter_slug) = parse_chapter_key(chapter_key)?;
        let (_, urls) = fetch_chapter_pages(slug, chapter_slug)?;
        Ok(urls
            .into_iter()
            .map(|url| ChapterPageContent::ImageUrl { url, alt: None })
            .collect())
    }
}

impl ExtendedSource for ManhwaZ {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ]
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        parse_work_key(&request.work_key)?;
        if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Work::illustrated_catalog(&request.work_key, "manhwa", "ManhwaZ").into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        let slug = parse_work_key(&request.work_key)?;
        if request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        if let Some(part_key) = &request.part_key {
            if request.cursor.is_some() {
                return Err(Failure::Unsupported);
            }
            let rest = part_key
                .strip_prefix("webtoon/")
                .ok_or(Failure::Permission)?;
            let (part_slug, chapter_slug) =
                parse_chapter_path(rest).map_err(|_| Failure::Permission)?;
            if part_slug != slug {
                return Err(Failure::Permission);
            }
            let (chapter, urls) = fetch_chapter_pages(slug, chapter_slug).map_err(map_failure)?;
            let title = chapter.title.trim();
            if title.is_empty() {
                return Err(Failure::InvalidResponse);
            }
            let segments = urls
                .into_iter()
                .enumerate()
                .map(|(i, url)| {
                    let n = i + 1;
                    Segment {
                        key: format!("page-{n}"),
                        kind: "image".into(),
                        tracks: vec![Track::file(
                            &format!("image-{n}"),
                            "image",
                            &format!("Page {n}"),
                            url,
                        )],
                        ..Segment::default()
                    }
                })
                .collect();
            let part = Part {
                key: part_key.clone(),
                kind: "chapter".into(),
                title: title.to_owned(),
                language: Some("en".into()),
                direction: Some("vertical".into()),
                segments,
                ..Part::default()
            };
            return Ok(Work {
                key: request.work_key.clone(),
                kind: "manhwa".into(),
                title: "ManhwaZ".into(),
                language: Some("en".into()),
                parts: vec![part],
                ..Work::default()
            }
            .into());
        }

        let p = page_cursor(request.cursor.as_deref())?;
        let list: ChapterListDto = api_get(&format!(
            "/series/{slug}/chapters?page={p}&page_size=200&order=asc"
        ))
        .map_err(map_failure)?;
        if list.items.is_empty() || (p == 4 && p < list.total_pages) {
            return Err(Failure::Unavailable);
        }
        let mut parts = Vec::with_capacity(list.items.len());
        for row in list.items {
            if !is_safe_slug(&row.slug) {
                return Err(Failure::InvalidResponse);
            }
            let title = row.title.trim();
            if title.is_empty() {
                return Err(Failure::InvalidResponse);
            }
            parts.push(Part {
                key: format!("webtoon/{slug}/{}", row.slug),
                kind: "chapter".into(),
                title: title.to_owned(),
                number: row
                    .chapter_number
                    .filter(|n| n.is_finite())
                    .map(|n| format!("{n}")),
                language: Some("en".into()),
                direction: Some("vertical".into()),
                ..Part::default()
            });
        }
        Ok(Page {
            work: Work {
                key: request.work_key.clone(),
                kind: "manhwa".into(),
                title: "ManhwaZ".into(),
                language: Some("en".into()),
                parts,
                ..Work::default()
            },
            next_cursor: (p < list.total_pages).then(|| (p + 1).to_string()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_webtoon_and_chapter_keys() {
        assert_eq!(
            parse_book_key("https://manhwaz.cc/webtoon/solo-quest").ok(),
            Some("solo-quest")
        );
        assert!(parse_book_key("https://manhwaz.cc/webtoon/..").is_err());
        assert!(parse_book_key("https://evil.example/webtoon/solo-quest").is_err());

        assert_eq!(
            parse_chapter_key("https://manhwaz.cc/webtoon/solo-quest/chapter-1").ok(),
            Some(("solo-quest", "chapter-1"))
        );
        assert!(parse_chapter_key("https://manhwaz.cc/webtoon/solo-quest/a/b").is_err());
    }

    #[test]
    fn rejects_unapproved_image_origins() {
        assert!(is_allowed_image_url(
            "https://img.qtoon.ai/chapters/1/01.webp"
        ));
        assert!(is_allowed_image_url("https://manhwaz.cc/covers/1.jpg"));
        assert!(!is_allowed_image_url(
            "http://img.qtoon.ai/chapters/1/01.webp"
        ));
        assert!(!is_allowed_image_url("https://evil.example/01.webp"));
        assert!(!is_allowed_image_url(
            "https://img.qtoon.ai/chapters/../secret"
        ));
    }

    #[test]
    fn offline_content_returns_illustrated_manhwa_catalog() {
        let req = Request {
            work_key: "webtoon/solo-quest".into(),
            ..Request::default()
        };
        let page = ManhwaZ.content(&req).expect("offline catalog");
        assert_eq!(page.work.kind, "manhwa");
        assert_eq!(page.work.key, "webtoon/solo-quest");
        assert_eq!(
            page.work.metadata["nextreader.illustrated"].values["catalog"],
            "online"
        );
        let bad_cursor = Request {
            work_key: "webtoon/solo-quest".into(),
            cursor: Some("5".into()),
            ..Request::default()
        };
        assert!(matches!(
            ManhwaZ.resolve(&bad_cursor),
            Err(Failure::InvalidResponse)
        ));
    }
}
