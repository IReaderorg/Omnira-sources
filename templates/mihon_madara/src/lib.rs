//! Illustrated source adapter. Port of Keiyoushi extensions-source@79b9d048914d,
//! lib-multisrc/madara (Apache-2.0). Only public, static reader pages.
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Request, Work},
    templates::media::{Edition, illustrated::review_origin},
};
pub use omnira_source_sdk::{
    host::{html::Node, http, utilities},
    protocol::*,
    simple::encode_query_component as encode,
    templates::catalog::Select,
};
use std::marker::PhantomData;

mod catalog;
mod discovery;
mod taxonomy;
pub use taxonomy::GenreMenu;
mod dates;
mod edition;
pub use edition::EditionInfo;
mod html;
mod metadata;
mod other;
mod preferences;
mod routes;
mod wordpress;
pub use html::*;
pub use wordpress::{ChapterMode, Madara};
#[cfg(test)]
mod tests;

pub const DENIED: &str = "source.permission";
pub const INVALID: &str = "source.invalid_response";
pub const LIMIT: &str = "source.limit";
pub const UNSUPPORTED: &str = "source.unsupported";
pub type ResultOf<T> = Result<T, String>;

const COVER_ORIGINS: omnira_source_sdk::capabilities::Feature =
    omnira_source_sdk::capabilities::Feature::new("host.cover_origins", 1);

pub struct Site {
    pub id: &'static str,
    pub name: &'static str,
    pub language: &'static str,
    pub origin: &'static str,
    pub base: &'static str,
    pub nsfw: bool,
    pub latest: bool,
}

pub trait Profile {
    const VERSION: u32 = 4;
    type Family: Reader;
    const SITE: Site;
    fn reader() -> Self::Family;
}

pub type RelatedHandler = fn(&Site, &str) -> ResultOf<Vec<BookItem>>;

pub trait Reader {
    fn recommendations(&self) -> Option<RelatedHandler> {
        None
    }
    fn direct_directory(&self) -> Option<&'static str> {
        None
    }
    fn madara_discovery(&self) -> Option<&Madara> {
        None
    }
    fn filters(&self, site: &Site) -> Vec<FilterDef>;
    fn browse(
        &self,
        site: &Site,
        listing: &str,
        page: u32,
        query: &str,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage>;
    fn details(&self, site: &Site, key: &str) -> ResultOf<BookDetails>;
    fn chapters(&self, site: &Site, key: &str) -> ResultOf<Vec<ChapterItem>>;
    fn illustrated_index(
        &self,
        site: &Site,
        key: &str,
        _info: &mut EditionInfo,
    ) -> ResultOf<Vec<ChapterItem>> {
        self.chapters(site, key)
    }
    fn images(&self, site: &Site, key: &str) -> ResultOf<Vec<String>>;
    fn trailing_slash(&self) -> bool {
        true
    }
}

pub struct Guest<P>(PhantomData<P>);
impl<P> Default for Guest<P> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

fn valid_path(path: &str) -> bool {
    if path.is_empty()
        || path.len() > 768
        || path.contains(['\\', '?', '#', ':', '@'])
        || path.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    !["%2e", "%2f", "%5c", "%25", "%00", "%3f", "%23"]
        .iter()
        .any(|s| lower.contains(s))
        && path
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

pub fn path_key<'a>(origin: &str, url: &'a str) -> ResultOf<&'a str> {
    let path = url
        .strip_prefix(origin)
        .and_then(|v| v.strip_prefix('/'))
        .ok_or(DENIED)?;
    let path = path.strip_suffix('/').unwrap_or(path);
    valid_path(path)
        .then_some(path)
        .ok_or_else(|| DENIED.into())
}

impl Site {
    pub fn path<'a>(&self, url: &'a str) -> ResultOf<&'a str> {
        if self.single_series() && url == format!("{}/", self.base) {
            return Ok("root");
        }
        path_key(self.base, url)?;
        path_key(self.origin, url)
    }

    pub fn url(&self, key: &str, slash: bool) -> ResultOf<String> {
        if self.single_series() && key == "root" {
            return Ok(format!("{}/", self.base));
        }
        if !valid_path(key) {
            return Err(DENIED.into());
        }
        let url = format!("{}/{key}{}", self.origin, if slash { "/" } else { "" });
        self.path(&url)?;
        Ok(url)
    }

    pub fn request(&self, mut req: HostHttpRequest) -> ResultOf<HostHttpResponse> {
        let suffix = req.url.strip_prefix(self.base).ok_or(DENIED)?;
        if !suffix.is_empty() && !suffix.starts_with('/') && !suffix.starts_with('?') {
            return Err(DENIED.into());
        }
        req.use_cookies = false;
        req.allow_redirects = false;
        let response = http::request(&req)?;
        if self.provider() == "nhentaiyaoi"
            && matches!(response.status, 301 | 302 | 303 | 307 | 308)
            && response.headers.iter().any(|(k, v)| {
                k.eq_ignore_ascii_case("location") && (v == "/" || v == &format!("{}/", self.base))
            })
        {
            // Missing lists and removed series point home. Do not follow the redirect.
            return Err("source.removed".into());
        }
        status(&response)?;
        if response.final_url != req.url
            && !(req.url == self.base && response.final_url == format!("{}/", self.base))
        {
            return Err(DENIED.into());
        }
        Ok(response)
    }

    pub fn get(&self, url: &str) -> ResultOf<Node> {
        document(&self.request(HostHttpRequest::get(url))?.body)
    }
}

fn status(r: &HostHttpResponse) -> ResultOf<()> {
    if r.headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
    {
        return Err(Failure::Verification.into());
    }
    match r.status {
        200 if r.body.len() <= 4 * 1024 * 1024 => Ok(()),
        200 => Err(LIMIT.into()),
        401 => Err(Failure::Authentication.into()),
        402 => Err(Failure::Subscription.into()),
        403 | 300..=399 => Err(DENIED.into()),
        404 | 410 => Err(Failure::Removed.into()),
        429 => Err(Failure::RateLimited.into()),
        _ => Err(Failure::Unavailable.into()),
    }
}

fn failure(message: String) -> Failure {
    match message.as_str() {
        DENIED => Failure::Permission,
        UNSUPPORTED => Failure::Unsupported,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.subscription" => Failure::Subscription,
        "source.removed" => Failure::Removed,
        "source.stale" => Failure::Stale,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        "source.network" => Failure::Network,
        _ => Failure::InvalidResponse,
    }
}

fn offset(page: u32) -> ResultOf<usize> {
    if !(1..=100).contains(&page) {
        return Err(LIMIT.into());
    }
    Ok((page as usize - 1) * 100)
}

impl<P: Profile> Guest<P> {
    fn browse(&self, listing: &str, page: u32, q: &str, f: &[FilterValue]) -> ResultOf<BookPage> {
        if !(1..=10000).contains(&page)
            || q.len() > 256
            || f.len() > 64
            || f.iter().any(|v| v.value.len() > 256)
        {
            return Err(LIMIT.into());
        }
        if f.iter()
            .enumerate()
            .any(|(i, field)| f[..i].iter().any(|prior| prior.id == field.id))
        {
            return Err(INVALID.into());
        }
        let reader = P::reader();
        if listing.is_empty()
            && q.trim().starts_with("https://")
            && reader.direct_directory().is_some()
        {
            let mut books = vec![];
            if page == 1 {
                books.push(discovery::direct(&reader, &P::SITE, q.trim())?);
            }
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let mut result = reader.browse(&P::SITE, listing, page, q.trim(), f)?;
        if P::SITE.indonesian_zmanga() {
            // The same permalink can occur with both trailing slash forms.
            // Keep the first card and the server's pagination marker.
            let mut seen = std::collections::BTreeSet::new();
            result
                .books
                .retain(|book| seen.insert(book.key.trim_end_matches('/').to_owned()));
        }
        Ok(result)
    }
}

impl<P: Profile> Source for Guest<P> {
    fn manifest(&self) -> SourceManifest {
        let s = P::SITE;
        SourceManifest {
            id: s.id.into(),
            name: s.name.into(),
            lang: s.language.into(),
            version: P::VERSION,
            nsfw: s.nsfw,
            base_urls: vec![s.origin.into()],
            supports_latest: s.latest,
            description: format!("Illustrated series from {}.", s.name),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        let mut list = vec![Listing::popular()];
        if P::SITE.latest {
            list.push(Listing::latest());
        }
        list
    }

    fn filters(&self) -> Vec<FilterDef> {
        P::reader().filters(&P::SITE)
    }

    fn get_book_list(&self, id: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if id != "popular" && !(id == "latest" && P::SITE.latest) {
            return Err(UNSUPPORTED.into());
        }
        self.browse(id, page, "", f)
    }

    fn search(&self, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        self.browse("", page, q, f)
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> {
        P::SITE.path(key)?;
        P::reader().details(&P::SITE, key)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        P::SITE.path(key)?;
        let start = offset(page.unwrap_or(1))?;
        let rows = P::reader().chapters(&P::SITE, key)?;
        if rows.len() > 10000 {
            return Err(LIMIT.into());
        }
        Ok(ChapterPage {
            has_next_page: rows.len() > start + 100,
            chapters: rows.into_iter().skip(start).take(100).collect(),
        })
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        P::SITE.path(key)?;
        let urls = reader_images(&P::reader(), &P::SITE, key)?;
        if urls.len() > 128 {
            return Err(LIMIT.into());
        }
        urls.into_iter()
            .map(|url| {
                if origin(&url)? != P::SITE.origin {
                    return Err(DENIED.into());
                }
                Ok(ChapterPageContent::ImageUrl { url, alt: None })
            })
            .collect()
    }
}

impl<P: Profile> ExtendedSource for Guest<P> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ];
        if P::SITE.review_covers() {
            features.push(COVER_ORIGINS.optional());
        }
        let reader = P::reader();
        if reader.direct_directory().is_some()
            || reader
                .madara_discovery()
                .is_some_and(|c| discovery::available(c, &P::SITE))
        {
            features.push(omnira_source_sdk::capabilities::DISCOVERY.optional());
        }
        if preferences::schema(&P::SITE).is_some() {
            features.push(omnira_source_sdk::capabilities::PREFERENCES.optional());
        }
        features
    }

    fn discovery(
        &self,
        r: &omnira_source_sdk::discovery::Request,
    ) -> Result<omnira_source_sdk::discovery::Response, Failure> {
        let reader = P::reader();
        discovery::dispatch(&reader, &P::SITE, r)
    }

    fn preferences(&self) -> Result<omnira_source_sdk::preferences::Schema, Failure> {
        preferences::schema(&P::SITE).ok_or(Failure::Unsupported)
    }

    fn content(&self, r: &Request) -> Result<Page, Failure> {
        P::SITE
            .url(&r.work_key, P::reader().trailing_slash())
            .map_err(failure)?;
        if r.cursor.is_some() || r.part_key.is_some() || r.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Work::illustrated_catalog(&r.work_key, "manga", P::SITE.name).into())
    }

    fn resolve(&self, r: &Request) -> Result<Page, Failure> {
        let reader = P::reader();
        let site = P::SITE;
        let key = site
            .url(&r.work_key, reader.trailing_slash())
            .map_err(failure)?;
        if r.asset_key.is_some() || (r.part_key.is_some() && r.cursor.is_some()) {
            return Err(Failure::Unsupported);
        }
        let mut edition = Edition::manga();
        edition.language = (site.language != "multi").then_some(site.language);
        // A list-style reader supplies a continuous strip. Do not infer a country from the translation.
        edition.direction = Some("vertical");
        let page = r
            .cursor
            .as_deref()
            .unwrap_or("1")
            .parse::<u32>()
            .map_err(|_| Failure::InvalidResponse)?;
        let start = offset(page).map_err(failure)?;
        let mut info = EditionInfo::default();
        let chapters = reader
            .illustrated_index(&site, &key, &mut info)
            .map_err(failure)?;
        if chapters.len() > 10000 {
            return Err(Failure::InvalidResponse);
        }
        if let Some(part) = &r.part_key {
            // Rebind the selection to this work, language and current public chapter list.
            let row = chapters
                .iter()
                .find(|row| site.path(&row.key).ok() == Some(part.as_str()))
                .ok_or(Failure::Permission)?;
            let urls = reader_images(&reader, &site, &row.key).map_err(failure)?;
            let host = origin(urls.first().ok_or(Failure::InvalidResponse)?)
                .map_err(failure)?
                .to_owned();
            if urls.iter().any(|u| origin(u).ok() != Some(host.as_str())) {
                return Err(Failure::Permission);
            }
            let images = edition.numbered_images(0, urls)?;
            let mut chapter = edition.part(part, &row.title, images);
            chapter.number = row.number.map(|n| n.to_string());
            let reply = Page::from(info.work(&site, &edition, &r.work_key, vec![chapter]));
            if host != site.origin {
                return review_origin(r, reply, &host);
            }
            return Ok(reply);
        }
        let more = chapters.len() > start + 100;
        let mut parts = Vec::new();
        for row in chapters.into_iter().skip(start).take(100) {
            let mut part = edition.part(site.path(&row.key).map_err(failure)?, &row.title, vec![]);
            part.number = row.number.map(|n| n.to_string());
            parts.push(part);
        }
        let mut reply = Page::from(info.work(&site, &edition, &r.work_key, parts));
        reply.next_cursor = more.then(|| (page + 1).to_string());
        Ok(reply)
    }
}
