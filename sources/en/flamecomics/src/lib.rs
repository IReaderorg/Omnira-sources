//! Flame Comics Rust WASM source adapted from Keiyoushi `extensions-source@79b9d048914d`
//! (`src/en/flamecomics`). Supports both ABI 1 chapter reading and Content v1
//! illustrated manhwa lookup (`source.content`, `source.resolve`, `source.illustrated`).
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
    host::{html::Node, http},
    protocol::*,
};
use serde::Deserialize;
use std::collections::BTreeMap;

const SITE: &str = "https://flamecomics.xyz";
const CDN: &str = "https://cdn.flamecomics.xyz";
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_PAGES: usize = 512;

#[derive(Default)]
struct FlameComics;

nextreader_source_sdk::export_extended_source!(FlameComics);

#[derive(Deserialize)]
struct BuildIdDoc {
    #[serde(rename = "buildId")]
    build_id: String,
}

#[derive(Deserialize)]
struct NextData<T> {
    #[serde(rename = "pageProps")]
    page_props: T,
}

#[derive(Deserialize)]
struct BrowseProps {
    series: Vec<SeriesDto>,
}

#[derive(Deserialize)]
struct LatestProps {
    #[serde(rename = "allSeries")]
    all_series: Vec<SeriesDto>,
}

#[derive(Deserialize)]
struct SeriesPageProps {
    series: SeriesDto,
    chapters: Vec<SeriesChapterDto>,
}

#[derive(Deserialize)]
struct ChapterPageProps {
    chapter: ChapterDetailDto,
}

#[derive(Deserialize)]
struct SeriesDto {
    title: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    cover: Option<String>,
    #[serde(rename = "type", default)]
    series_type: Option<String>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(default)]
    author: Option<Vec<String>>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    series_id: Option<u64>,
    #[serde(default)]
    last_edit: Option<i64>,
    #[serde(rename = "popularityRank", default)]
    popularity_rank: Option<u32>,
}

#[derive(Deserialize)]
struct SeriesChapterDto {
    #[serde(default)]
    chapter: Option<serde_json::Value>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    release_date: Option<i64>,
    series_id: u64,
    token: String,
}

#[derive(Deserialize)]
struct ChapterDetailDto {
    #[serde(default)]
    chapter: Option<serde_json::Value>,
    #[serde(default)]
    chapter_title: Option<String>,
    #[serde(default)]
    release_date: Option<i64>,
    series_id: u64,
    token: String,
    images: BTreeMap<String, ImageDto>,
}

#[derive(Deserialize)]
struct ImageDto {
    name: String,
}

fn is_safe_segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn is_safe_filename(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.starts_with('.')
        && !value.contains("..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn parse_series_id(value: &str) -> Result<u64, String> {
    if value.is_empty() || value.len() > 20 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DENIED.into());
    }
    value
        .parse::<u64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| DENIED.into())
}

fn parse_book_key(book_key: &str) -> Result<u64, String> {
    let rest = book_key
        .strip_prefix("https://flamecomics.xyz/series/")
        .ok_or(DENIED)?;
    parse_series_id(rest)
}

fn parse_work_key(work_key: &str) -> Result<u64, Failure> {
    let rest = work_key
        .strip_prefix("series/")
        .ok_or(Failure::Permission)?;
    parse_series_id(rest).map_err(|_| Failure::Permission)
}

fn parse_chapter_path(rest: &str) -> Result<(u64, &str), String> {
    let (id_str, token) = rest.split_once('/').ok_or(DENIED)?;
    let id = parse_series_id(id_str)?;
    if !is_safe_segment(token) {
        return Err(DENIED.into());
    }
    Ok((id, token))
}

fn parse_chapter_key(chapter_key: &str) -> Result<(u64, &str), String> {
    let rest = chapter_key
        .strip_prefix("https://flamecomics.xyz/series/")
        .ok_or(DENIED)?;
    parse_chapter_path(rest)
}

fn normalize_title(value: &str) -> String {
    value
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect()
}

fn chapter_number_f64(value: Option<&serde_json::Value>) -> Option<f64> {
    match value? {
        serde_json::Value::Number(n) => n.as_f64().filter(|v| v.is_finite()),
        serde_json::Value::String(s) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        _ => None,
    }
}

fn format_chapter_number(n: f64) -> String {
    if (n - n.trunc()).abs() < 1e-9 {
        format!("{n:.0}")
    } else {
        let s = format!("{n}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn format_chapter_title(number: Option<&serde_json::Value>, title: Option<&str>) -> String {
    let mut out = match chapter_number_f64(number) {
        Some(n) => format!("Chapter {}", format_chapter_number(n)),
        None => "Chapter".to_owned(),
    };
    if let Some(extra) = title.map(str::trim).filter(|s| !s.is_empty()) {
        out.push_str(" - ");
        out.push_str(extra);
    }
    out
}

fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_owned()
}

fn cover_url(id: u64, cover: Option<&str>, last_edit: Option<i64>) -> Option<String> {
    let file = cover.map(str::trim).filter(|s| is_safe_filename(s))?;
    Some(match last_edit.filter(|ts| *ts > 0) {
        Some(ts) => format!("{CDN}/uploads/images/series/{id}/{file}?{ts}"),
        None => format!("{CDN}/uploads/images/series/{id}/{file}"),
    })
}

fn page_image_url(id: u64, token: &str, name: &str, release_date: Option<i64>) -> Option<String> {
    if !is_safe_segment(token) || !is_safe_filename(name) {
        return None;
    }
    Some(match release_date.filter(|ts| *ts > 0) {
        Some(ts) => format!("{CDN}/uploads/images/series/{id}/{token}/{name}?{ts}"),
        None => format!("{CDN}/uploads/images/series/{id}/{token}/{name}"),
    })
}

fn to_book_item(row: &SeriesDto) -> Option<BookItem> {
    let id = row.series_id.filter(|v| *v > 0)?;
    let title = row.title.trim();
    if title.is_empty() {
        return None;
    }
    Some(BookItem {
        key: format!("{SITE}/series/{id}"),
        title: title.to_owned(),
        author: row
            .author
            .as_ref()
            .map(|items| {
                items
                    .iter()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty()),
        cover_url: cover_url(id, row.cover.as_deref(), row.last_edit),
    })
}

fn to_book_details(row: &SeriesDto, id: u64) -> Result<BookDetails, String> {
    if row.series_id != Some(id) {
        return Err(INVALID.into());
    }
    let title = row.title.trim();
    if title.is_empty() {
        return Err(INVALID.into());
    }
    let author = row
        .author
        .as_ref()
        .map(|items| {
            items
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());
    let status = row
        .status
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .and_then(|s| match s.as_str() {
            "ongoing" => Some("Ongoing".to_owned()),
            "completed" => Some("Completed".to_owned()),
            "hiatus" => Some("Hiatus".to_owned()),
            "dropped" => Some("Dropped".to_owned()),
            _ => None,
        });
    let mut genres = Vec::new();
    if let Some(kind) = row
        .series_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        genres.push(kind.to_owned());
    }
    if let Some(tags) = &row.tags {
        for tag in tags.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if !genres.iter().any(|existing| existing == tag) {
                genres.push(tag.to_owned());
            }
        }
    }
    let description = row
        .description
        .as_deref()
        .map(strip_html_tags)
        .filter(|s| !s.is_empty());

    Ok(BookDetails {
        key: format!("{SITE}/series/{id}"),
        title: title.to_owned(),
        author,
        status,
        cover_url: cover_url(id, row.cover.as_deref(), row.last_edit),
        description,
        genres,
    })
}

fn ordered_image_urls(
    detail: &ChapterDetailDto,
    expected_id: u64,
    expected_token: &str,
) -> Result<Vec<String>, String> {
    if detail.series_id != expected_id || detail.token != expected_token {
        return Err(INVALID.into());
    }
    let mut indexed = Vec::with_capacity(detail.images.len());
    for (k, img) in &detail.images {
        let ordinal = k.parse::<u32>().map_err(|_| INVALID)?;
        let url = page_image_url(
            detail.series_id,
            &detail.token,
            &img.name,
            detail.release_date,
        )
        .ok_or(INVALID)?;
        indexed.push((ordinal, url));
    }
    if indexed.is_empty() || indexed.len() > MAX_PAGES {
        return Err(INVALID.into());
    }
    indexed.sort_by_key(|(ordinal, _)| *ordinal);
    Ok(indexed.into_iter().map(|(_, url)| url).collect())
}

fn get_raw(url: &str, accept: &str) -> Result<String, String> {
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("Accept".into(), accept.into());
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
    Ok(response.body)
}

fn extract_build_id(html: &str) -> Result<String, String> {
    let doc = Node::parse(html)?;
    let script = doc
        .select_first("script#__NEXT_DATA__")?
        .ok_or(INVALID)?
        .text();
    let parsed: BuildIdDoc = serde_json::from_str(&script).map_err(|_| INVALID)?;
    if !is_safe_segment(&parsed.build_id) {
        return Err(INVALID.into());
    }
    Ok(parsed.build_id)
}

fn fetch_next_json<T: for<'de> Deserialize<'de>>(path_and_query: &str) -> Result<T, String> {
    let home = get_raw(&format!("{SITE}/"), "text/html")?;
    let build_id = extract_build_id(&home)?;
    let url = format!("{SITE}/_next/data/{build_id}/{path_and_query}");
    let body = get_raw(&url, "application/json")?;
    let envelope: NextData<T> = serde_json::from_str(&body).map_err(|_| INVALID)?;
    Ok(envelope.page_props)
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

impl Source for FlameComics {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.en.flamecomics".into(),
            name: "Flame Comics".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.into(), CDN.into()],
            supports_latest: true,
            description: "Reads English manhwa and manga series from Flame Comics.".into(),
        }
    }

    fn get_book_list(
        &self,
        listing_id: &str,
        page: u32,
        _filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if page != 1 {
            return Ok(BookPage {
                books: Vec::new(),
                has_next_page: false,
            });
        }
        let books = match listing_id {
            "popular" => {
                let mut rows = fetch_next_json::<BrowseProps>("browse.json")?.series;
                rows.sort_by_key(|row| row.popularity_rank.unwrap_or(u32::MAX));
                rows.iter().filter_map(to_book_item).collect()
            }
            "latest" => fetch_next_json::<LatestProps>("latest.json")?
                .all_series
                .iter()
                .filter_map(to_book_item)
                .collect(),
            _ => return Err("source.unsupported".into()),
        };
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn search(&self, query: &str, page: u32, _filters: &[FilterValue]) -> Result<BookPage, String> {
        if query.trim().is_empty() || query.len() > 256 {
            return Err("source.limit".into());
        }
        if page != 1 {
            return Ok(BookPage {
                books: Vec::new(),
                has_next_page: false,
            });
        }
        let needle = normalize_title(query);
        let rows = fetch_next_json::<BrowseProps>("browse.json")?.series;
        let books = rows
            .iter()
            .filter(|row| normalize_title(&row.title).contains(&needle))
            .filter_map(to_book_item)
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        let id = parse_book_key(book_key)?;
        let props: SeriesPageProps = fetch_next_json(&format!("series/{id}.json"))?;
        to_book_details(&props.series, id)
    }

    fn get_chapters(&self, book_key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let id = parse_book_key(book_key)?;
        if page.unwrap_or(1) != 1 {
            return Ok(ChapterPage {
                chapters: Vec::new(),
                has_next_page: false,
            });
        }
        let props: SeriesPageProps = fetch_next_json(&format!("series/{id}.json"))?;
        let mut chapters = Vec::with_capacity(props.chapters.len());
        // API returns newest first; reverse for reading order.
        for row in props.chapters.iter().rev() {
            if row.series_id != id || !is_safe_segment(&row.token) {
                return Err(INVALID.into());
            }
            chapters.push(ChapterItem {
                key: format!("{SITE}/series/{id}/{}", row.token),
                title: format_chapter_title(row.chapter.as_ref(), row.title.as_deref()),
                number: chapter_number_f64(row.chapter.as_ref()).map(|v| v as f32),
                date_upload: row.release_date.and_then(|s| s.checked_mul(1000)),
            });
        }
        Ok(ChapterPage {
            chapters,
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, chapter_key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let (id, token) = parse_chapter_key(chapter_key)?;
        let props: ChapterPageProps = fetch_next_json(&format!("series/{id}/{token}.json"))?;
        let urls = ordered_image_urls(&props.chapter, id, token)?;
        Ok(urls
            .into_iter()
            .map(|url| ChapterPageContent::ImageUrl { url, alt: None })
            .collect())
    }
}

impl ExtendedSource for FlameComics {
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
        Ok(Work::illustrated_catalog(&request.work_key, "manhwa", "Flame Comics").into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        let id = parse_work_key(&request.work_key)?;
        if request.cursor.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        if let Some(part_key) = &request.part_key {
            let rest = part_key
                .strip_prefix("series/")
                .ok_or(Failure::Permission)?;
            let (part_id, token) = parse_chapter_path(rest).map_err(|_| Failure::Permission)?;
            if part_id != id {
                return Err(Failure::Permission);
            }
            let props: ChapterPageProps =
                fetch_next_json(&format!("series/{id}/{token}.json")).map_err(map_failure)?;
            let urls = ordered_image_urls(&props.chapter, id, token).map_err(map_failure)?;
            let title = format_chapter_title(
                props.chapter.chapter.as_ref(),
                props.chapter.chapter_title.as_deref(),
            );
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
                title,
                language: Some("en".into()),
                direction: Some("vertical".into()),
                segments,
                ..Part::default()
            };
            return Ok(Work {
                key: request.work_key.clone(),
                kind: "manhwa".into(),
                title: "Flame Comics".into(),
                language: Some("en".into()),
                parts: vec![part],
                ..Work::default()
            }
            .into());
        }

        let props: SeriesPageProps =
            fetch_next_json(&format!("series/{id}.json")).map_err(map_failure)?;
        let mut parts = Vec::with_capacity(props.chapters.len());
        for row in props.chapters.iter().rev() {
            if row.series_id != id || !is_safe_segment(&row.token) {
                return Err(Failure::InvalidResponse);
            }
            parts.push(Part {
                key: format!("series/{id}/{}", row.token),
                kind: "chapter".into(),
                title: format_chapter_title(row.chapter.as_ref(), row.title.as_deref()),
                number: chapter_number_f64(row.chapter.as_ref()).map(format_chapter_number),
                language: Some("en".into()),
                direction: Some("vertical".into()),
                ..Part::default()
            });
        }
        Ok(Work {
            key: request.work_key.clone(),
            kind: "manhwa".into(),
            title: "Flame Comics".into(),
            language: Some("en".into()),
            parts,
            ..Work::default()
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_series_and_chapter_keys() {
        assert_eq!(
            parse_book_key("https://flamecomics.xyz/series/165").ok(),
            Some(165)
        );
        assert!(parse_book_key("https://flamecomics.xyz/series/0").is_err());
        assert!(parse_book_key("https://flamecomics.xyz/series/165/extra").is_err());
        assert!(parse_book_key("https://evil.example/series/165").is_err());

        assert_eq!(
            parse_chapter_key("https://flamecomics.xyz/series/165/abc_123-def").ok(),
            Some((165, "abc_123-def"))
        );
        assert!(parse_chapter_key("https://flamecomics.xyz/series/165/..").is_err());
        assert!(parse_chapter_key("https://flamecomics.xyz/series/165/a/b").is_err());
    }

    #[test]
    fn formats_chapter_titles_identically_for_string_and_numeric_values() {
        assert_eq!(
            format_chapter_title(Some(&json!("23.00")), Some("Awakening")),
            "Chapter 23 - Awakening"
        );
        assert_eq!(
            format_chapter_title(Some(&json!(23.5)), None),
            "Chapter 23.5"
        );
        assert_eq!(
            format_chapter_title(Some(&json!("12.50")), Some("  ")),
            "Chapter 12.5"
        );
    }

    #[test]
    fn sorts_chapter_images_numerically_not_lexicographically() {
        let mut images = BTreeMap::new();
        images.insert(
            "10".into(),
            ImageDto {
                name: "p10.jpg".into(),
            },
        );
        images.insert(
            "2".into(),
            ImageDto {
                name: "p02.jpg".into(),
            },
        );
        images.insert(
            "0".into(),
            ImageDto {
                name: "p00.jpg".into(),
            },
        );
        let detail = ChapterDetailDto {
            chapter: Some(json!("1.00")),
            chapter_title: Some("Start".into()),
            release_date: Some(1_700_000_000),
            series_id: 42,
            token: "tok1".into(),
            images,
        };
        let urls = ordered_image_urls(&detail, 42, "tok1").expect("ordered");
        assert_eq!(
            urls,
            vec![
                "https://cdn.flamecomics.xyz/uploads/images/series/42/tok1/p00.jpg?1700000000",
                "https://cdn.flamecomics.xyz/uploads/images/series/42/tok1/p02.jpg?1700000000",
                "https://cdn.flamecomics.xyz/uploads/images/series/42/tok1/p10.jpg?1700000000",
            ]
        );
    }

    #[test]
    fn offline_content_returns_illustrated_manhwa_catalog() {
        let req = Request {
            work_key: "series/165".into(),
            ..Request::default()
        };
        let page = FlameComics.content(&req).expect("offline catalog");
        assert_eq!(page.work.kind, "manhwa");
        assert_eq!(page.work.key, "series/165");
        assert_eq!(
            page.work.metadata["nextreader.illustrated"].values["catalog"],
            "online"
        );
        let bad = Request {
            work_key: "series/abc".into(),
            ..Request::default()
        };
        assert!(matches!(
            FlameComics.content(&bad),
            Err(Failure::Permission)
        ));
    }
}
