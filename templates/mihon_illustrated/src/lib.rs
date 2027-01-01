//! ABI 1 + online illustrated adapter for single-index Mihon readers.
//! No download rights or implicit cross-origin grants.
pub use omnira_source_sdk::protocol::*;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
    host::http,
};

pub const INVALID: &str = "source.invalid_response";
pub const DENIED: &str = "source.permission";
pub const LIMIT: &str = "source.limit";
pub const UNSUPPORTED: &str = "source.unsupported";
pub type ResultOf<T> = Result<T, String>;

pub struct Site {
    pub id: &'static str,
    pub name: &'static str,
    pub lang: &'static str,
    pub origins: &'static [&'static str],
    pub nsfw: bool,
    pub latest: bool,
    pub direction: &'static str,
    pub kind: &'static str,
    pub description: &'static str,
}

impl Site {
    pub fn base(&self) -> &'static str {
        self.origins[0]
    }

    pub fn image(&self, raw: &str) -> ResultOf<String> {
        let url = if raw.starts_with('/') && !raw.starts_with("//") {
            format!("{}{raw}", self.base())
        } else {
            raw.to_owned()
        };
        let path = self
            .origins
            .iter()
            .find_map(|base| url.strip_prefix(*base)?.strip_prefix('/'))
            .ok_or(DENIED)?;
        safe_path(path)?;
        Ok(url)
    }
}

pub fn safe_path(path: &str) -> ResultOf<()> {
    if path.is_empty()
        || path.len() > 2048
        || path.contains(['\\', '#'])
        || path.chars().any(|c| c.is_control() || c.is_whitespace())
        || path.split('?').next().ok_or(DENIED)?.split('/').any(|s| {
            let s = s.to_ascii_lowercase();
            matches!(s.as_str(), "." | "..")
                || ["%2e", "%2f", "%5c", "%25"].iter().any(|x| s.contains(x))
        })
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn get(url: &str) -> ResultOf<String> {
    Ok(response(url)?.body)
}

pub fn localized(url: &str, lang: &str) -> ResultOf<String> {
    if lang.is_empty()
        || lang.len() > 24
        || !lang.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
    {
        return Err(DENIED.into());
    }
    let mut request = HostHttpRequest::get(url);
    request
        .headers
        .insert("Accept-Language".into(), lang.into());
    Ok(anonymous(request)?.body)
}

pub fn response(url: &str) -> ResultOf<HostHttpResponse> {
    anonymous(HostHttpRequest::get(url))
}

fn anonymous(mut request: HostHttpRequest) -> ResultOf<HostHttpResponse> {
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = http::request(&request)?;
    if response.final_url != request.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => Ok(response),
        200 => Err(LIMIT.into()),
        401 => Err("source.authentication".into()),
        403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn failure(message: String) -> Failure {
    match message.as_str() {
        DENIED => Failure::Permission,
        INVALID | LIMIT => Failure::InvalidResponse,
        UNSUPPORTED => Failure::Unsupported,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.subscription" => Failure::Subscription,
        "source.removed" => Failure::Removed,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    }
}

pub trait Reader: Default {
    const VERSION: u32 = 2;
    fn site(&self) -> &'static Site;
    fn filters(&self) -> Vec<FilterDef> {
        Vec::new()
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage>;
    fn details(&self, key: &str) -> ResultOf<BookDetails>;
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>>;
    fn chapter_work<'a>(&self, key: &'a str) -> Option<&'a str> {
        key.split_once("/chapter/").map(|(work, _)| work)
    }
    // Return the current public chapter index when resolving a part. Never fetch a
    // caller-supplied arbitrary reader URL.
    fn images(&self, work: &str, chapter: &str) -> ResultOf<Vec<String>>;
    fn illustrated_pages(
        &self,
        work: &str,
        chapter: &str,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(self
            .images(work, chapter)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
    // Only resolve() can supply a chapter from this call's fresh index.
    // Keep legacy lookups on the reader's normal membership checks.
    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        self.illustrated_pages(work, &chapter.key)
    }
    // A selected chapter may keep its provider key while returning its page
    // list in bounded continuations. The cursor belongs to this one chapter.
    fn illustrated_batch(
        &self,
        work: &str,
        chapter: &ChapterItem,
        _next_chapter: Option<&ChapterItem>,
        cursor: Option<&str>,
    ) -> ResultOf<(usize, Vec<(String, Option<String>)>, Option<String>)> {
        if cursor.is_some() {
            return Err(UNSUPPORTED.into());
        }
        Ok((0, self.listed_pages(work, chapter)?, None))
    }
    fn language<'a>(&self, _key: &'a str) -> &'a str {
        self.site().lang
    }
}

pub fn chapter_key(work: &str, id: &str) -> String {
    format!("{work}/chapter/{id}")
}

/// Shared readers may serve independently versioned source packages.
/// Leaving the override at zero preserves the reader's original manifest.
#[derive(Default)]
pub struct Guest<R: Reader, const VERSION: u32 = 0>(R);

const CHAPTER_BATCH: usize = 100;

impl<R: Reader, const VERSION: u32> Guest<R, VERSION> {
    fn pages(
        &self,
        work: &str,
        key: &str,
        listed: Option<&ChapterItem>,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        if self.0.chapter_work(key) != Some(work) || work.is_empty() {
            return Err(DENIED.into());
        }
        let images = match listed {
            Some(chapter) => self.0.listed_pages(work, chapter)?,
            None => self.0.illustrated_pages(work, key)?,
        };
        if images.is_empty() {
            return Err(INVALID.into());
        }
        if images.len() > 512 {
            return Err(LIMIT.into());
        }
        images
            .into_iter()
            .map(|(url, alt)| {
                if alt.as_ref().is_some_and(|s| s.len() > 4096) {
                    return Err(LIMIT.into());
                }
                Ok((self.0.site().image(&url)?, alt))
            })
            .collect()
    }
}

impl<R: Reader, const VERSION: u32> Source for Guest<R, VERSION> {
    fn manifest(&self) -> SourceManifest {
        let s = self.0.site();
        SourceManifest {
            id: s.id.into(),
            name: s.name.into(),
            lang: s.lang.into(),
            version: if VERSION == 0 { R::VERSION } else { VERSION },
            nsfw: s.nsfw,
            base_urls: s.origins.iter().map(|v| (*v).into()).collect(),
            supports_latest: s.latest,
            description: s.description.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        let mut listings = vec![Listing::popular()];
        if self.0.site().latest {
            listings.push(Listing::latest());
        }
        listings
    }

    fn filters(&self) -> Vec<FilterDef> {
        self.0.filters()
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if listing != "popular" && !(listing == "latest" && self.0.site().latest) {
            return Err(UNSUPPORTED.into());
        }
        self.0.browse(listing, "", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        if query.len() > 256 {
            return Err(LIMIT.into());
        }
        self.0.browse("search", query.trim(), page, filters)
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> {
        self.0.details(key)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        let start = page
            .unwrap_or(1)
            .checked_sub(1)
            .and_then(|i| (i as usize).checked_mul(CHAPTER_BATCH))
            .ok_or(INVALID)?;
        let all = self.0.chapters(key)?;
        let has_next_page = all.len().saturating_sub(start) > CHAPTER_BATCH;
        let chapters = all.into_iter().skip(start).take(CHAPTER_BATCH).collect();
        Ok(ChapterPage {
            chapters,
            has_next_page,
        })
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let work = self.0.chapter_work(key).ok_or(DENIED)?;
        Ok(self
            .pages(work, key, None)?
            .into_iter()
            .map(|(url, alt)| ChapterPageContent::ImageUrl { url, alt })
            .collect())
    }
}

impl<R: Reader, const VERSION: u32> ExtendedSource for Guest<R, VERSION> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut caps = vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ];
        if self.0.site().lang == "multi" {
            caps.push(Capability::optional("source.illustrated.language", 1));
        }
        caps
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        if req.cursor.is_some() || req.part_key.is_some() || req.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let site = self.0.site();
        let mut work = Work::illustrated_catalog(&req.work_key, site.kind, site.name);
        work.language = Some(self.0.language(&req.work_key).into());
        Ok(work.into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        if req.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let key = &req.work_key;
        let site = self.0.site();
        let language = Some(self.0.language(key).to_string());
        let all = self.0.chapters(key).map_err(failure)?;
        let (parts, next_cursor) = if let Some(part_key) = &req.part_key {
            let index = all
                .iter()
                .position(|chapter| chapter.key == *part_key)
                .ok_or(Failure::Permission)?;
            let chapter = &all[index];
            let (start, pages, next_cursor) = self
                .0
                .illustrated_batch(key, chapter, all.get(index + 1), req.cursor.as_deref())
                .map_err(failure)?;
            if pages.is_empty() || pages.len() > 512 {
                return Err(Failure::InvalidResponse);
            }
            let mut segments = Vec::with_capacity(pages.len());
            for (i, (url, alt)) in pages.into_iter().enumerate() {
                if alt.as_ref().is_some_and(|value| value.len() > 4096) {
                    return Err(Failure::InvalidResponse);
                }
                let n = start
                    .checked_add(i)
                    .and_then(|n| n.checked_add(1))
                    .ok_or(Failure::InvalidResponse)?;
                let url = site.image(&url).map_err(failure)?;
                segments.push(Segment {
                    key: format!("page-{n}"),
                    kind: "image".into(),
                    alt,
                    tracks: vec![Track::file(
                        &format!("image-{n}"),
                        "image",
                        &format!("Page {n}"),
                        url,
                    )],
                    ..Segment::default()
                });
            }
            (
                vec![Part {
                    key: chapter.key.clone(),
                    kind: "chapter".into(),
                    title: chapter.title.clone(),
                    number: chapter.number.map(|value| value.to_string()),
                    language: language.clone(),
                    direction: Some(site.direction.into()),
                    segments,
                    ..Part::default()
                }],
                next_cursor,
            )
        } else {
            let start = match req.cursor.as_deref() {
                Some(value) => value
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0 && *n % CHAPTER_BATCH == 0)
                    .ok_or(Failure::InvalidResponse)?,
                None => 0,
            };
            let has_next = all.len().saturating_sub(start) > CHAPTER_BATCH;
            let next_cursor = has_next.then(|| (start + CHAPTER_BATCH).to_string());
            let parts = all
                .into_iter()
                .skip(start)
                .take(CHAPTER_BATCH)
                .map(|chapter| Part {
                    key: chapter.key,
                    kind: "chapter".into(),
                    title: chapter.title,
                    number: chapter.number.map(|value| value.to_string()),
                    language: language.clone(),
                    direction: Some(site.direction.into()),
                    ..Part::default()
                })
                .collect::<Vec<_>>();
            (parts, next_cursor)
        };
        if parts.is_empty() {
            return Err(Failure::Permission);
        }
        Ok(Page {
            work: Work {
                key: key.clone(),
                title: site.name.into(),
                kind: site.kind.into(),
                language,
                parts,
                ..Work::default()
            },
            next_cursor,
        })
    }
}

pub mod links;
pub mod time;

// Next.js uses the RSC request header to negotiate a component stream.
pub fn component_stream(url: &str) -> ResultOf<String> {
    let mut request = HostHttpRequest::get(url);
    request.headers.insert("rsc".into(), "1".into());
    Ok(anonymous(request)?.body)
}

// Anonymous read-only lookup for APIs which accept a structured POST body.
pub fn json_lookup(site: &Site, path: &str, body: &str) -> ResultOf<String> {
    if !path.starts_with('/') || path.starts_with("//") || body.len() > 65536 {
        return Err(DENIED.into());
    }
    let url = site.image(path)?;
    let mut request = HostHttpRequest::post(url, body);
    request
        .headers
        .insert("Content-Type".into(), "application/json".into());
    Ok(anonymous(request)?.body)
}

// Webcomics v4 negotiates language with a small numeric lang header.
pub fn localized_lookup(site: &Site, path: &str, body: &str, lang: u8) -> ResultOf<String> {
    if !path.starts_with('/') || path.starts_with("//") || body.len() > 65536 {
        return Err(DENIED.into());
    }
    let url = site.image(path)?;
    let mut request = HostHttpRequest::post(url, body);
    request
        .headers
        .insert("Content-Type".into(), "application/json".into());
    request.headers.insert("lang".into(), lang.to_string());
    Ok(anonymous(request)?.body)
}

pub fn form_lookup(site: &Site, path: &str, body: &str) -> ResultOf<String> {
    if !path.starts_with('/') || path.starts_with("//") || body.len() > 65536 {
        return Err(DENIED.into());
    }
    let mut request = HostHttpRequest::post(site.image(path)?, body);
    request.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    Ok(anonymous(request)?.body)
}

pub fn ajax(site: &Site, path: &str) -> ResultOf<String> {
    if !path.starts_with('/') || path.starts_with("//") {
        return Err(DENIED.into());
    }
    let mut request = HostHttpRequest::get(site.image(path)?);
    request
        .headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    Ok(anonymous(request)?.body)
}

// Anonymous lookup for readers that explicitly request XMLHttpRequest JSON.
pub fn ajax_json_lookup(site: &Site, path: &str, body: &str) -> ResultOf<String> {
    if !path.starts_with('/') || path.starts_with("//") || body.len() > 65536 {
        return Err(DENIED.into());
    }
    let mut request = HostHttpRequest::post(site.image(path)?, body);
    request
        .headers
        .insert("Content-Type".into(), "application/json".into());
    request
        .headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    Ok(anonymous(request)?.body)
}
