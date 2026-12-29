//! ABI 1 + online illustrated adapter for single-index Mihon readers.
//! No download rights or implicit cross-origin grants.
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
    host::http,
};
pub use omnira_source_sdk::protocol::*;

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
        let path = self.origins.iter()
            .find_map(|base| url.strip_prefix(*base)?.strip_prefix('/'))
            .ok_or(DENIED)?;
        safe_path(path)?;
        Ok(url)
    }
}

pub fn safe_path(path: &str) -> ResultOf<()> {
    if path.is_empty() || path.len() > 2048
        || path.contains(['\\', '#']) || path.chars().any(|c| c.is_control() || c.is_whitespace())
        || path.split('?').next().ok_or(DENIED)?.split('/').any(|s| {
            let s = s.to_ascii_lowercase();
            matches!(s.as_str(), "." | "..") || ["%2e", "%2f", "%5c", "%25"].iter().any(|x| s.contains(x))
        })
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn get(url: &str) -> ResultOf<String> {
    let mut request = HostHttpRequest::get(url);
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = http::request(&request)?;
    if response.final_url != url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => Ok(response.body),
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
    fn site(&self) -> &'static Site;
    fn filters(&self) -> Vec<FilterDef> { Vec::new() }
    fn browse(&self, listing: &str, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage>;
    fn details(&self, key: &str) -> ResultOf<BookDetails>;
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>>;
    // Return the current public chapter index when resolving a part. Never fetch a
    // caller-supplied arbitrary reader URL.
    fn images(&self, work: &str, chapter: &str) -> ResultOf<Vec<String>>;
    fn language<'a>(&self, _key: &'a str) -> &'a str { self.site().lang }
}

pub fn chapter_key(work: &str, id: &str) -> String {
    format!("{work}/chapter/{id}")
}

#[derive(Default)]
pub struct Guest<R: Reader>(R);

impl<R: Reader> Guest<R> {
    fn pages(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if key.split_once("/chapter/").map(|p| p.0) != Some(work) || work.is_empty() {
            return Err(DENIED.into());
        }
        let images = self.0.images(work, key)?;
        if images.is_empty() {
            return Err(INVALID.into());
        }
        if images.len() > 512 {
            return Err(LIMIT.into());
        }
        images.iter().map(|url| self.0.site().image(url)).collect()
    }
}

impl<R: Reader> Source for Guest<R> {
    fn manifest(&self) -> SourceManifest {
        let s = self.0.site();
        SourceManifest {
            id: s.id.into(), name: s.name.into(), lang: s.lang.into(), version: 1,
            nsfw: s.nsfw, base_urls: s.origins.iter().map(|v| (*v).into()).collect(),
            supports_latest: s.latest, description: s.description.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        let mut listings = vec![Listing::popular()];
        if self.0.site().latest { listings.push(Listing::latest()); }
        listings
    }

    fn filters(&self) -> Vec<FilterDef> { self.0.filters() }

    fn get_book_list(&self, listing: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        if listing != "popular" && !(listing == "latest" && self.0.site().latest) {
            return Err(UNSUPPORTED.into());
        }
        self.0.browse(listing, "", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        if query.len() > 256 { return Err(LIMIT.into()); }
        self.0.browse("search", query.trim(), page, filters)
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> { self.0.details(key) }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        let chapters = if page.unwrap_or(1) == 1 { self.0.chapters(key)? } else { vec![] };
        Ok(ChapterPage { chapters, has_next_page: false })
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let (work, _) = key.split_once("/chapter/").ok_or(DENIED)?;
        Ok(self.pages(work, key)?.into_iter()
            .map(|url| ChapterPageContent::ImageUrl { url, alt: None }).collect())
    }
}

impl<R: Reader> ExtendedSource for Guest<R> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut caps = vec![CONTENT.optional(), RESOLVE.optional(), ILLUSTRATED.optional()];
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
        if req.cursor.is_some() || req.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let key = &req.work_key;
        let site = self.0.site();
        let language = Some(self.0.language(key).to_string());
        let mut parts = Vec::new();
        for chapter in self.0.chapters(key).map_err(failure)? {
            if req.part_key.as_ref().is_some_and(|target| target != &chapter.key) {
                continue;
            }
            let mut segments = Vec::new();
            if req.part_key.is_some() {
                for (i, url) in self.pages(key, &chapter.key).map_err(failure)?.into_iter().enumerate() {
                    let n = i + 1;
                    segments.push(Segment {
                        key: format!("page-{n}"), kind: "image".into(),
                        tracks: vec![Track::file(&format!("image-{n}"), "image", &format!("Page {n}"), url)],
                        ..Segment::default()
                    });
                }
            }
            parts.push(Part {
                key: chapter.key, kind: "chapter".into(), title: chapter.title,
                number: chapter.number.map(|v| v.to_string()), language: language.clone(),
                direction: Some(site.direction.into()), segments, ..Part::default()
            });
        }
        if parts.is_empty() || (req.part_key.is_some() && parts.len() != 1) {
            return Err(Failure::Permission);
        }
        Ok(Work {
            key: key.clone(), title: site.name.into(), kind: site.kind.into(),
            language, parts, ..Work::default()
        }.into())
    }
}

pub mod links;
