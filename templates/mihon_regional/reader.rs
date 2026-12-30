//! Shared ABI adapter for the regional Keiyoushi ports. Apache-2.0.
//! Site modules own routes and interpretation. Only revalidated index members
//! can become requests. Response-provided image origins never become grants.
use crate::{DESCRIPTION, ID, KIND, LANGUAGE, LATEST, MATURE, NAME, ORIGINS, SITE, provider};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, DATES, Failure, Feature, ILLUSTRATED, PREFERENCES, RESOLVE,
    },
    content::{Page, Request, Track, Work},
    host::http,
    templates::media::{Edition, illustrated},
};
pub use omnira_source_sdk::{host::html::Node, protocol::*};
pub use omnira_source_sdk::{
    host::settings,
    preferences::{Choice, Field, Schema, VERSION as PREF_VERSION},
};
pub use serde_json::Value;

pub type ResultOf<T> = Result<T, String>;
pub const BAD: &str = "source.invalid_response";
pub const DENIED: &str = "source.permission";
pub const LIMIT: &str = "source.limit";
pub const UNSUPPORTED: &str = "source.unsupported";

pub fn origin(url: &str) -> ResultOf<&str> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|s| s.split_once('/'))
        .ok_or(DENIED)?;
    if host.is_empty()
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
        || url.len() > 4096
        || url.contains(['#', '\\'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
        || path.split('/').any(|p| matches!(p, "." | ".."))
    {
        return Err(DENIED.into());
    }
    Ok(&url[..8 + host.len()])
}

pub fn fetch(url: &str, json: bool) -> ResultOf<String> {
    request(url, json, false)
}

fn request(url: &str, json: bool, xhr: bool) -> ResultOf<String> {
    if !ORIGINS.contains(&origin(url)?) {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    if json {
        req.headers
            .insert("Accept".into(), "application/json".into());
    }
    if xhr {
        req.headers
            .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    }
    receive(req)
}

fn receive(req: HostHttpRequest) -> ResultOf<String> {
    response(req).map(|res| res.body)
}

fn response(req: HostHttpRequest) -> ResultOf<HostHttpResponse> {
    let url = &req.url;
    if !ORIGINS.contains(&origin(url)?) {
        return Err(DENIED.into());
    }
    let res = http::request(&req)?;
    if &res.final_url != url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() <= 2 * 1024 * 1024 => Ok(res),
        200 => Err(LIMIT.into()),
        401 | 403 => Err(DENIED.into()),
        404 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

pub fn json(url: &str) -> ResultOf<Value> {
    serde_json::from_str(&fetch(url, true)?).map_err(|_| BAD.into())
}

pub fn xhr_json(url: &str) -> ResultOf<Value> {
    serde_json::from_str(&request(url, true, true)?).map_err(|_| BAD.into())
}

pub fn document(url: &str) -> ResultOf<Node> {
    Node::parse(&fetch(url, false)?)
}

pub fn required(v: &Value) -> ResultOf<&str> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| BAD.into())
}

pub fn array(v: &Value) -> ResultOf<&[Value]> {
    v.as_array()
        .filter(|a| a.len() <= 4096)
        .map(Vec::as_slice)
        .ok_or_else(|| BAD.into())
}

pub fn decimal(s: &str) -> ResultOf<&str> {
    if s.len() > 16 || s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DENIED.into());
    }
    Ok(s)
}

pub fn image(base: &str, src: &str) -> ResultOf<String> {
    let url = if src.starts_with("https://") {
        src.to_owned()
    } else if src.starts_with("//") {
        format!("https:{src}")
    } else if src.starts_with('/') {
        format!("{}{src}", origin(&format!("{base}/"))?)
    } else if !src.is_empty() && !src.contains(':') {
        format!("{}/{src}", base.trim_end_matches('/'))
    } else {
        return Err(BAD.into());
    };
    origin(&url)?;
    Ok(url)
}

pub fn cover(src: Option<&str>) -> Option<String> {
    let url = image(SITE, src?).ok()?;
    ORIGINS.contains(&origin(&url).ok()?).then_some(url)
}

pub fn book(path: &str, title: &str, src: Option<&str>) -> ResultOf<BookItem> {
    if title.trim().is_empty() || path.is_empty() || path.len() > 512 || path.contains("/episode/")
    {
        return Err(BAD.into());
    }
    Ok(BookItem {
        key: format!("{SITE}/{path}"),
        title: title.trim().into(),
        author: None,
        cover_url: cover(src),
    })
}

pub fn chapter(path: &str, id: &str, title: &str, number: Option<f32>) -> ResultOf<ChapterItem> {
    if title.trim().is_empty() || id.is_empty() || id.len() > 512 || id.contains("/episode/") {
        return Err(BAD.into());
    }
    Ok(ChapterItem {
        key: format!("{SITE}/{path}/episode/{id}"),
        title: title.trim().into(),
        number: number.filter(|n| n.is_finite()),
        date_upload: None,
    })
}

pub enum Images {
    Direct(Vec<String>),
    /// Same-origin temporary URLs. Resolve again when the host selects an asset.
    Temporary(Vec<String>),
    Deferred(usize, fn(&str, &str, usize) -> ResultOf<String>),
    /// Keep only the current response's page table alive during this call.
    /// The resolver cannot be reused by a later invocation.
    Paged(usize, Box<dyn Fn(usize) -> ResultOf<String>>),
}

pub trait Profile: Default {
    /// Opt in only for opaque IDs projected by the installed reader. Other
    /// profiles still require the original absolute URL on every ABI 1 call.
    const RELATIVE_PREFIX: Option<&'static str> = None;

    fn fields() -> Vec<Field> {
        vec![]
    }

    fn language(_path: &str) -> &'static str {
        LANGUAGE
    }

    /// For split title/index APIs whose access rules live on the title.
    /// One fresh decision per lookup, even when membership needs several pages.
    fn index_title(_path: &str) -> ResultOf<Option<String>> {
        Ok(None)
    }
}

impl Profile for () {}

pub fn choices(
    key: &str,
    kind: &str,
    label: &str,
    default: Option<&str>,
    options: &[(&str, &str)],
) -> Field {
    Field {
        key: key.into(),
        kind: kind.into(),
        label: label.into(),
        choices: options
            .iter()
            .map(|&(key, label)| Choice {
                key: key.into(),
                label: label.into(),
            })
            .collect(),
        defaults: default.into_iter().map(str::to_owned).collect(),
        ..Field::default()
    }
}

#[derive(Default)]
pub struct Reader<P = ()>(std::marker::PhantomData<P>);

fn relative(key: &str) -> ResultOf<&str> {
    key.strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or_else(|| DENIED.into())
}

// Illustrated parts are opaque host keys, not URLs. Keep the work key
// verbatim. A trailing slash uses a distinct separator so that "w" and
// "w/" never accept one another's chapters. ABI 1 keeps the original URLs.
fn part_separator(path: &str) -> &'static str {
    if path.ends_with('/') { "~" } else { "/" }
}

fn edition_segment(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('.')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

// Only published edition identifiers can be projected. Never translate
// arbitrary queries, URL escapes, request parameters or fragments.
fn edition_kind(base: &str, field: &str, value: &str) -> ResultOf<&'static str> {
    match field {
        "version" if edition_segment(base) && edition_segment(value) => Ok("version"),
        "g" if base.split('/').all(edition_segment)
            && decimal(value).is_ok()
            && (value == "0" || !value.starts_with('0')) =>
        {
            Ok("group")
        }
        _ => Err(DENIED.into()),
    }
}

fn part_key<'a>(path: &str, original: &'a str) -> ResultOf<std::borrow::Cow<'a, str>> {
    let raw = relative(original)?;
    let id = raw
        .strip_prefix(path)
        .and_then(|s| s.strip_prefix("/episode/"))
        .ok_or(DENIED)?;
    let separator = part_separator(path);
    if let Some((base, query)) = id.split_once('?') {
        let (field, value) = query.split_once('=').ok_or(DENIED)?;
        let kind = edition_kind(base, field, value)?;
        return Ok(format!("{path}{separator}{kind}/{value}/{base}").into());
    }
    if path.ends_with('/') {
        return Ok(format!("{path}{separator}episode/{id}").into());
    }
    Ok(raw.into())
}

fn chapter_id<'a>(path: &str, part: &'a str) -> ResultOf<std::borrow::Cow<'a, str>> {
    let suffix = part
        .strip_prefix(path)
        .and_then(|s| s.strip_prefix(part_separator(path)))
        .ok_or(DENIED)?;
    let (kind, tail) = suffix.split_once('/').ok_or(DENIED)?;
    let field = match kind {
        "episode"
            if !tail.is_empty() && !tail.starts_with('/') && !tail.contains(['?', '#', '\\']) =>
        {
            return Ok(tail.into());
        }
        "version" => "version",
        "group" => "g",
        _ => return Err(DENIED.into()),
    };
    let (value, base) = tail.split_once('/').ok_or(DENIED)?;
    edition_kind(base, field, value)?;
    Ok(format!("{base}?{field}={value}").into())
}

fn library_path<P: Profile>(key: &str) -> ResultOf<&str> {
    let Some(prefix) = P::RELATIVE_PREFIX else {
        return relative(key);
    };
    if key.starts_with(prefix) {
        return Ok(key);
    }
    let path = relative(key)?;
    // A projected identity is not a real public path under SITE.
    if path.starts_with(prefix) {
        return Err(DENIED.into());
    }
    Ok(path)
}

/// Public metadata observed alongside this exact index response. A single
/// selection owns this value and drops it before the next request.
#[derive(Default)]
pub struct Publication {
    pub title: Option<String>,
    pub scanlators: std::collections::BTreeMap<String, String>,
    pub current_index: Option<Value>,
}

/// Regular site readers use the path. Sites whose index also carries the
/// exact page route or the pages can consume that response within this call.
pub struct Selection<'a> {
    path: &'a str,
    index: Option<&'a Value>,
}

impl std::ops::Deref for Selection<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        self.path
    }
}

impl Selection<'_> {
    pub fn index(&self) -> ResultOf<&Value> {
        self.index.ok_or_else(|| DENIED.into())
    }
}

impl Publication {
    fn images(&self, path: &str, id: &str) -> ResultOf<Images> {
        let selection = Selection {
            path,
            index: self.current_index.as_ref(),
        };
        provider::images(&selection, id)
    }

    pub fn titled(title: &str) -> Self {
        Self {
            title: Some(title.trim().to_owned()),
            ..Self::default()
        }
    }

    pub fn credit(&mut self, item: &ChapterItem, label: Option<&str>) {
        if let Some(value) = label
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 256)
        {
            self.scanlators.insert(item.key.clone(), value.into());
        }
    }

    fn apply(
        &self,
        work: &mut Work,
        row: &ChapterItem,
        mut part: omnira_source_sdk::content::Part,
    ) {
        if let Some(title) = self
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty() && work.title != *s)
        {
            work.title = title.to_owned();
        }
        part.scanlator = self.scanlators.get(&row.key).cloned();
        part.number = row.number.filter(|n| n.is_finite()).map(|n| n.to_string());
        work.parts.push(part);
    }
}

pub struct Index {
    pub page: ChapterPage,
    pub publication: Publication,
}

impl From<ChapterPage> for Index {
    fn from(page: ChapterPage) -> Self {
        Self {
            page,
            publication: Publication::default(),
        }
    }
}

fn checked_index<P: Profile>(path: &str, n: u32, current: &mut Option<String>) -> ResultOf<Index> {
    provider::validate(path)?;
    if !(1..=100).contains(&n) {
        return Err(LIMIT.into());
    }
    if current.is_none() {
        *current = P::index_title(path)?;
    }
    let mut index = check_rows(path, provider::chapters(path, n)?)?;
    if index.publication.title.is_none() {
        index.publication.title.clone_from(current);
    }
    Ok(index)
}

fn check_rows(path: &str, index: impl Into<Index>) -> ResultOf<Index> {
    let index = index.into();
    let page = &index.page;
    let prefix = format!("{SITE}/{path}/episode/");
    let mut keys = std::collections::BTreeSet::new();
    for row in &page.chapters {
        let id = row.key.strip_prefix(&prefix).ok_or(DENIED)?;
        if id.is_empty() || id.contains("/episode/") || row.title.trim().is_empty() {
            return Err(BAD.into());
        }
    }
    if page.chapters.len() > 4096 || page.chapters.iter().any(|row| !keys.insert(&row.key)) {
        return Err(BAD.into());
    }
    Ok(index)
}

// Avoid accepting arbitrary chapter routes in either ABI. Paging is bounded
// independently of the site's continuation flag and of host request quotas.
const MAX_INDEX_REQUESTS: u32 = 8;

const INDEX_HINT: Feature = Feature::new("host.illustrated_index_hint", 1);

fn index_cursor(cursor: &str) -> Option<(u32, usize)> {
    let (page, offset) = match cursor.split_once('.') {
        None => (cursor, 0),
        Some((page, raw)) => {
            let offset = raw.parse::<usize>().ok()?;
            if !(256..4096).contains(&offset)
                || !offset.is_multiple_of(256)
                || raw != offset.to_string()
            {
                return None;
            }
            (page, offset)
        }
    };
    let n = page.parse::<u32>().ok()?;
    ((1..=MAX_INDEX_REQUESTS).contains(&n) && page == n.to_string()).then_some((n, offset))
}

fn selected_index() -> Option<u32> {
    if !INDEX_HINT.supported() {
        return None;
    }
    let cursor = settings::get("omnira.illustrated.index_cursor.v1")?;
    index_cursor(&cursor)
        .map(|(page, _)| page)
        .filter(|&page| page > 1)
}

// A remembered index is only a scheduling hint. Recheck the full fresh
// page even for a sub-page cursor, since rows can move within that page.
fn find_member(
    key: &str,
    hint: Option<u32>,
    mut load: impl FnMut(u32) -> ResultOf<Index>,
) -> ResultOf<(ChapterItem, Publication)> {
    let mut terminal = None;
    let first = hint.filter(|n| (2..=MAX_INDEX_REQUESTS).contains(n));
    for n in first
        .into_iter()
        .chain((1..=MAX_INDEX_REQUESTS).filter(|n| Some(*n) != first))
    {
        if terminal.is_some_and(|last| n > last) {
            break;
        }
        let Index { page, publication } = load(n)?;
        if let Some(item) = page.chapters.into_iter().find(|item| item.key == key) {
            return Ok((item, publication));
        }
        if !page.has_next_page {
            terminal = Some(n);
            if first != Some(n) {
                return Err(DENIED.into());
            }
        }
    }
    if terminal.is_some() {
        return Err(DENIED.into());
    }
    Err(LIMIT.into())
}

fn member<P: Profile>(
    path: &str,
    id: &str,
    hint: Option<u32>,
) -> ResultOf<(ChapterItem, Publication)> {
    if id.is_empty() || id.len() > 512 || id.contains("/episode/") {
        return Err(DENIED.into());
    }
    let key = format!("{SITE}/{path}/episode/{id}");
    let mut current = None;
    find_member(&key, hint, |n| checked_index::<P>(path, n, &mut current))
}

fn browse(mode: &str, q: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if !(1..=10000).contains(&page) || q.len() > 512 {
        return Err(LIMIT.into());
    }
    let defs = provider::filters();
    for f in filters {
        if !defs.iter().any(|def| match def {
            FilterDef::Select { id, options, .. } => id == &f.id && options.contains(&f.value),
            FilterDef::Text { id, .. } => id == &f.id && f.value.len() <= 256,
            _ => false,
        }) {
            return Err(UNSUPPORTED.into());
        }
    }
    provider::catalog(mode, q, page, filters)
}

impl<P: Profile> Source for Reader<P> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: ID.into(),
            name: NAME.into(),
            lang: LANGUAGE.into(),
            version: SOURCE_VERSION,
            nsfw: MATURE,
            base_urls: ORIGINS.iter().map(|s| s.to_string()).collect(),
            supports_latest: LATEST,
            description: DESCRIPTION.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        let mut lists = vec![Listing::popular()];
        if LATEST {
            lists.push(Listing::latest());
        }
        lists
    }

    fn filters(&self) -> Vec<FilterDef> {
        provider::filters()
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if listing != "popular" && !(listing == "latest" && LATEST) {
            return Err(UNSUPPORTED.into());
        }
        browse(listing, "", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        browse("search", query.trim(), page, filters)
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> {
        let path = library_path::<P>(key)?;
        provider::validate(path)?;
        let result = provider::details(path)?;
        if result.key != key || result.title.trim().is_empty() {
            return Err(BAD.into());
        }
        Ok(result)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        let path = library_path::<P>(key)?;
        let mut page = checked_index::<P>(path, page.unwrap_or(1), &mut None)?.page;
        if P::RELATIVE_PREFIX.is_some() && path == key {
            for chapter in &mut page.chapters {
                chapter.key = relative(&chapter.key)?.to_owned();
            }
        }
        Ok(page)
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let (path, id) = library_path::<P>(key)?
            .split_once("/episode/")
            .ok_or(DENIED)?;
        let (_, publication) = member::<P>(path, id, None)?;
        let Images::Direct(urls) = publication.images(path, id)? else {
            return Err(UNSUPPORTED.into());
        };
        if !(1..=128).contains(&urls.len()) {
            return Err(LIMIT.into());
        }
        urls.into_iter()
            .map(|url| {
                if !ORIGINS.contains(&origin(&url)?) {
                    return Err(DENIED.into());
                }
                Ok(ChapterPageContent::ImageUrl { url, alt: None })
            })
            .collect()
    }
}

fn failure(s: String) -> Failure {
    match s.as_str() {
        DENIED => Failure::Permission,
        BAD => Failure::InvalidResponse,
        LIMIT | "source.unavailable" => Failure::Unavailable,
        UNSUPPORTED => Failure::Unsupported,
        "source.removed" => Failure::Removed,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        _ => Failure::Network,
    }
}

impl<P: Profile> ExtendedSource for Reader<P> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
            INDEX_HINT.optional(),
            DATES.optional(),
        ];
        if !P::fields().is_empty() {
            features.push(PREFERENCES.optional());
        }
        features
    }

    fn preferences(&self) -> Result<Schema, Failure> {
        let items = P::fields();
        if items.is_empty() {
            return Err(Failure::Unsupported);
        }
        Ok(Schema {
            version: PREF_VERSION,
            items,
        })
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        provider::validate(&req.work_key).map_err(failure)?;
        if req.part_key.is_some() || req.asset_key.is_some() || req.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let mut work = Work::illustrated_catalog(&req.work_key, KIND, NAME);
        work.language = Some(P::language(&req.work_key).to_owned());
        Ok(work.into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        let path = &req.work_key;
        provider::validate(path).map_err(failure)?;
        let mut edition = match KIND {
            "manhwa" => Edition::manhwa(),
            "manhua" => Edition::manhua(),
            _ => Edition::manga(),
        };
        edition.language = Some(P::language(path));
        let mut work = edition.work(path, NAME, vec![]);
        let Some(part) = &req.part_key else {
            if req.asset_key.is_some() {
                return Err(Failure::Permission);
            }
            let cursor = req.cursor.as_deref().unwrap_or("1");
            let (n, offset) = index_cursor(cursor).ok_or(Failure::Permission)?;
            let Index { page, publication } =
                checked_index::<P>(path, n, &mut None).map_err(failure)?;
            if offset > 0 && offset >= page.chapters.len() {
                return Err(Failure::Removed);
            }
            let end = (offset + 256).min(page.chapters.len());
            let next_cursor = if end < page.chapters.len() {
                Some(format!("{n}.{end}"))
            } else if page.has_next_page {
                if n == MAX_INDEX_REQUESTS {
                    return Err(Failure::Unavailable);
                }
                Some((n + 1).to_string())
            } else {
                None
            };
            for row in &page.chapters[offset..end] {
                let key = part_key(path, &row.key).map_err(failure)?;
                publication.apply(&mut work, row, edition.part(&key, &row.title, vec![]));
            }
            return Ok(Page { work, next_cursor });
        };
        if req.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let id = chapter_id(path, part).map_err(failure)?;
        let (row, publication) = member::<P>(path, &id, selected_index()).map_err(failure)?;
        // Bind the returned part to the exact current row, including its edition.
        if part_key(path, &row.key).map_err(failure)? != part.as_str() {
            return Err(Failure::Permission);
        }
        let mut review = None;
        let segments = match publication.images(path, &id).map_err(failure)? {
            Images::Direct(urls) => {
                if req.asset_key.is_some() {
                    return Err(Failure::Permission);
                }
                for url in &urls {
                    let site = origin(url).map_err(failure)?;
                    if !ORIGINS.contains(&site) {
                        // The SDK's origin review request is scoped to one
                        // origin. A later page must not replace an earlier one.
                        if review.as_deref().is_some_and(|previous| previous != site) {
                            return Err(Failure::Permission);
                        }
                        review.get_or_insert_with(|| site.to_owned());
                    }
                }
                edition.numbered_images(0, urls)?
            }
            list @ (Images::Deferred(..) | Images::Temporary(_) | Images::Paged(..)) => {
                let count = match &list {
                    Images::Temporary(urls) => urls.len(),
                    Images::Deferred(count, _) | Images::Paged(count, _) => *count,
                    Images::Direct(_) => return Err(Failure::InvalidResponse),
                };
                if !(1..=1024).contains(&count) {
                    return Err(Failure::InvalidResponse);
                }
                let mut pages = vec![];
                for n in 1..=count {
                    let key = format!("image-{n}");
                    let label = format!("Page {n}");
                    let track = if let Some(asset) = &req.asset_key {
                        if asset != &key {
                            continue;
                        }
                        let url = match &list {
                            Images::Temporary(urls) => urls[n - 1].clone(),
                            Images::Paged(_, resolve_page) => resolve_page(n).map_err(failure)?,
                            Images::Deferred(_, resolve_asset) => {
                                resolve_asset(path, &id, n).map_err(failure)?
                            }
                            Images::Direct(_) => return Err(Failure::InvalidResponse),
                        };
                        if !ORIGINS.contains(&origin(&url).map_err(failure)?) {
                            return Err(Failure::Permission);
                        }
                        Track::file(&key, "image", &label, url)
                    } else {
                        Track::deferred(&key, "image", &label, key.clone())
                    };
                    pages.push(edition.segment(&format!("page-{n}"), vec![track]));
                }
                if pages.is_empty() {
                    return Err(Failure::Permission);
                }
                pages
            }
        };
        publication.apply(&mut work, &row, edition.part(part, &row.title, segments));
        match review {
            Some(site) => illustrated::review_origin(req, work.into(), &site),
            None => Ok(work.into()),
        }
    }
}

/// Helpers for visible HTML readers. Never use a returned link as an
/// authority, header or new permission.
pub fn local_path(raw: &str) -> ResultOf<String> {
    let url = image(SITE, raw)?;
    let path = url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    let path = path.split('?').next().ok_or(DENIED)?;
    if path.len() > 500
        || path.trim_end_matches('/').split('/').any(|part| {
            part.is_empty()
                || part.starts_with('.')
                || !part
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_-.%".contains(c))
        })
        || ["%2e", "%2f", "%5c", "%25"]
            .iter()
            .any(|token| path.to_ascii_lowercase().contains(token))
    {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

/// Decode one form parameter before handing it back to the provider's
/// normal query encoder. Never decode a complete route or an authority.
pub fn decode_query_value(value: &str) -> ResultOf<std::borrow::Cow<'_, str>> {
    if value.len() > 512 || value.chars().any(char::is_control) {
        return Err(DENIED.into());
    }
    if !value.contains(['%', '+']) {
        return Ok(value.into());
    }
    let mut decoded = vec![];
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        decoded.push(match byte {
            b'+' => b' ',
            b'%' => {
                let hi = char::from(bytes.next().ok_or(BAD)?)
                    .to_digit(16)
                    .ok_or(BAD)?;
                let lo = char::from(bytes.next().ok_or(BAD)?)
                    .to_digit(16)
                    .ok_or(BAD)?;
                (hi * 16 + lo) as u8
            }
            b => b,
        });
    }
    let text = String::from_utf8(decoded).map_err(|_| BAD)?;
    if text.chars().any(char::is_control) {
        return Err(DENIED.into());
    }
    Ok(text.into())
}

pub fn work_path(path: &str, prefix: &str) -> ResultOf<()> {
    let slug = path
        .strip_prefix(prefix)
        .ok_or(DENIED)?
        .trim_end_matches('/');
    if slug.contains('/') || local_path(&format!("/{path}"))? != path {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn field(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .map(|el| el.text().trim().to_string())
        .filter(|s| !s.is_empty()))
}

pub fn attr(node: &Node, selector: &str, key: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .and_then(|el| el.attr(key))
        .filter(|s| !s.is_empty()))
}

pub fn href(node: &Node) -> ResultOf<String> {
    local_path(&node.attr("href").ok_or(BAD)?)
}

pub fn linked_images(
    id: &str,
    selector: &str,
    fields: &[&str],
    distinct: bool,
) -> ResultOf<Images> {
    if local_path(&format!("/{id}"))? != id {
        return Err(DENIED.into());
    }
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for img in doc.select(selector)? {
        let src = fields
            .iter()
            .find_map(|key| img.attr(key).filter(|s| !s.trim().is_empty()))
            .ok_or(BAD)?;
        let url = image(SITE, src.trim())?;
        if !distinct || seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    Ok(Images::Direct(urls))
}

/// Read-only JSON queries on the declared site. Site modules supply a fixed
/// API path, never a response-supplied address or client credentials.
pub fn post_json(path: &str, payload: Value) -> ResultOf<Value> {
    post_query(path, payload, None)
}

pub fn post_query(path: &str, payload: Value, from: Option<&str>) -> ResultOf<Value> {
    let url = format!("{SITE}/{path}");
    if origin(&url)? != SITE || !ORIGINS.contains(&SITE) {
        return Err(DENIED.into());
    }
    api_query(&url, payload, from)
}

/// Public read queries at a fixed, explicitly declared API address.
pub fn api_query(url: &str, payload: Value, from: Option<&str>) -> ResultOf<Value> {
    if !ORIGINS.contains(&origin(url)?) || (from.is_some() && origin(url)? != SITE) {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::post(url, payload.to_string());
    req.allow_redirects = false;
    req.use_cookies = false;
    if let Some(source) = from {
        if origin(source)? != SITE {
            return Err(DENIED.into());
        }
        req.headers
            .insert("X-Requested-With".into(), "XMLHttpRequest".into());
        req.headers.insert("Referer".into(), source.to_string());
    }
    req.headers
        .insert("Content-Type".into(), "application/json".into());
    req.headers
        .insert("Accept".into(), "application/json".into());
    serde_json::from_str(&receive(req)?).map_err(|_| BAD.into())
}

pub fn filter_text<'a>(filters: &'a [FilterValue], id: &str) -> &'a str {
    filters
        .iter()
        .find(|f| f.id == id)
        .map_or("", |f| f.value.trim())
}

pub fn one_book(row: BookDetails) -> BookPage {
    BookPage {
        books: vec![BookItem {
            key: row.key,
            title: row.title,
            author: row.author,
            cover_url: row.cover_url,
        }],
        has_next_page: false,
    }
}

pub fn document_header(url: &str, name: &str) -> ResultOf<(Node, Option<String>)> {
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    let res = response(req)?;
    let header = res
        .headers
        .into_iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value);
    Ok((Node::parse(&res.body)?, header))
}

/// Read public list results from a site's form handler without session state.
pub fn form_query(url: &str, args: &str) -> ResultOf<Value> {
    serde_json::from_str(&form_response(url, args, true)?).map_err(|_| BAD.into())
}

pub fn form_document(url: &str, args: &str) -> ResultOf<Node> {
    Node::parse(&form_response(url, args, false)?)
}

fn form_response(url: &str, args: &str, json: bool) -> ResultOf<String> {
    if args.len() > 4096 || !ORIGINS.contains(&origin(url)?) {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::post(url, args);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    if json {
        req.headers
            .insert("Accept".into(), "application/json".into());
    }
    receive(req)
}

/// Inertia's public navigation protocol only. Never copy arbitrary headers
/// from the page. A stale asset version is left for the next navigation.
pub fn inertia(url: &str, version: &str) -> ResultOf<Value> {
    if origin(url)? != SITE
        || version.is_empty()
        || version.len() > 128
        || !version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("X-Inertia".into(), "true".into());
    req.headers
        .insert("X-Inertia-Version".into(), version.into());
    req.headers
        .insert("Accept".into(), "application/json".into());
    let mut data: Value = serde_json::from_str(&receive(req)?).map_err(|_| BAD)?;
    if !data["props"].is_object() {
        return Err(BAD.into());
    }
    Ok(data["props"].take())
}

/// Backlinks on registered aliases map to the configured site. A submitted
/// URL never selects the host for a request.
pub fn linked_series(
    q: &str,
    aliases: &[&str],
    prefix: &str,
    selector: &str,
) -> ResultOf<Option<BookPage>> {
    let Some(raw) = aliases
        .iter()
        .find_map(|alias| q.strip_prefix(*alias).and_then(|s| s.strip_prefix('/')))
    else {
        return Ok(None);
    };
    let mut path = local_path(raw)?;
    if path.starts_with("chapter/") {
        work_path(&path, "chapter/")?;
        let doc = document(&format!("{SITE}/{path}"))?;
        path = href(&doc.select_first(selector)?.ok_or(BAD)?)?;
    }
    work_path(&path, prefix)?;
    provider::validate(&path)?;
    Ok(Some(one_book(provider::details(&path)?)))
}

/// WordPress exposes pagination separately from its post array.
pub fn wordpress_posts(url: &str) -> ResultOf<(Value, u32)> {
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    let res = response(req)?;
    let pages = res
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("x-wp-totalpages"))
        .and_then(|(_, value)| value.parse().ok())
        .unwrap_or(1);
    let data = serde_json::from_str(&res.body).map_err(|_| BAD)?;
    Ok((data, pages))
}

/// Public server-component data on the configured origin only.
pub fn component_data(url: &str) -> ResultOf<String> {
    if origin(url)? != SITE {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("RSC".into(), "1".into());
    receive(req)
}

/// Same-site navigation to the chapter's published image list.
pub fn chapter_json(url: &str, chapter: &str) -> ResultOf<Value> {
    if origin(url)? != SITE || origin(chapter)? != SITE {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    req.headers.insert("Referer".into(), chapter.into());
    req.headers
        .insert("Accept".into(), "application/json".into());
    serde_json::from_str(&receive(req)?).map_err(|_| BAD.into())
}

/// Read a declared structured metadata block without running scripts.
pub fn linked_data(doc: &Node) -> ResultOf<Value> {
    let raw = doc
        .select_first("script[type='application/ld+json']")?
        .ok_or(BAD)?
        .outer_html();
    let body = raw
        .split_once('>')
        .ok_or(BAD)?
        .1
        .rsplit_once("</script>")
        .ok_or(BAD)?
        .0;
    serde_json::from_str(body).map_err(|_| BAD.into())
}

/// Public HTML archives that require the XHR marker but do not return JSON.
pub fn xhr_document(url: &str) -> ResultOf<Node> {
    Node::parse(&request(url, false, true)?)
}

/// Qwik's public list continuation protocol. The function is a fixed route
/// name from the registration. Never forward user input as a header.
pub fn qwik_more(url: &str, function: &'static str, page: u32) -> ResultOf<Value> {
    if origin(url)? != SITE || !function.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(DENIED.into());
    }
    let payload = serde_json::json!({
        "_entry":"2", "_objs":[format!("\u{2}_#s_{function}"), page, ["0","1"]]
    });
    let mut req = HostHttpRequest::post(format!("{url}?qfunc={function}"), payload.to_string());
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("X-QRL".into(), function.into());
    req.headers
        .insert("Content-Type".into(), "application/qwik-json".into());
    req.headers.insert("Referer".into(), url.into());
    serde_json::from_str(&receive(req)?).map_err(|_| BAD.into())
}

/// Normalize an explicitly day-first numeric date before the host parser
/// applies its default month-first rule for ambiguous calendar dates.
pub fn day_first(label: &str) -> Option<String> {
    let mut fields = label.trim().split('.');
    let (day, month, year) = (fields.next()?, fields.next()?, fields.next()?);
    if fields.next().is_some()
        || day.len() != 2
        || month.len() != 2
        || year.len() != 4
        || ![day, month, year]
            .iter()
            .all(|v| v.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some(format!("{year}-{month}-{day}"))
}

/// Enrich an index without making date parsing a prerequisite for reading.
/// Host utility batches avoid a host call per episode. Empty slots preserve
/// the correspondence between the chapter keys and their source rows.
pub fn upload_dates(items: &mut [ChapterItem], texts: &[String]) {
    if items.len() != texts.len() {
        return;
    }
    for (chunk, labels) in items.chunks_mut(64).zip(texts.chunks(64)) {
        let values = labels
            .iter()
            .map(|s| {
                let trimmed = s.trim();
                if trimmed.len() <= 80 { trimmed } else { "" }
            })
            .collect::<Vec<_>>();
        if values.iter().all(|s| s.is_empty()) {
            continue;
        }
        if let Ok(parsed) = omnira_source_sdk::host::utilities::dates(&values, None)
            && parsed.len() == chunk.len()
        {
            for (item, date) in chunk.iter_mut().zip(parsed) {
                if let Some(ms) = date.filter(|ms| *ms > 0) {
                    item.date_upload = Some(ms);
                }
            }
        }
    }
}

include!("../source_version.rs");

#[cfg(test)]
mod index_selection {
    use super::*;

    #[test]
    fn illustrated_keys_round_trip_without_changing_library_keys() -> ResultOf<()> {
        for (path, id, projected) in [
            ("manga/7", "1-start", "manga/7/episode/1-start"),
            ("manga/7/", "1-start", "manga/7/~episode/1-start"),
            ("manga/7/", "read/1/", "manga/7/~episode/read/1/"),
            (
                "manga/7",
                "1-start?version=second",
                "manga/7/version/second/1-start",
            ),
            ("manga/7", "read/5.5?g=2", "manga/7/group/2/read/5.5"),
            (
                "manga/7/",
                "1-start?version=blue",
                "manga/7/~version/blue/1-start",
            ),
        ] {
            let row = chapter(path, id, "Snow", None)?;
            let key = part_key(path, &row.key)?;
            assert_eq!(key, projected);
            assert_eq!(chapter_id(path, &key)?, id);
            assert_eq!(row.key, format!("{SITE}/{path}/episode/{id}"));
        }
        Ok(())
    }

    #[test]
    fn reject_foreign_noncanonical_and_unreviewed_parts() -> ResultOf<()> {
        for key in [
            "manga/70/episode/1",
            "manga/7/~episode/1",
            "manga/7//episode/1",
            "manga/7/episode/1?version=red",
            "manga/7/version/red/1/extra",
            "manga/7/version/%72ed/1",
            "manga/7/version/../1",
            "manga/7/group/01/read/1",
            "manga/7/group/1/../1",
            "manga/7/version/red/1#page",
            "manga/7/version//1",
        ] {
            assert!(chapter_id("manga/7", key).is_err(), "{key}");
        }
        assert!(chapter_id("manga/7/", "manga/7/episode/1").is_err());
        for id in [
            "1?x=red",
            "1?version=red&g=1",
            "1?g=01",
            "1?version=",
            "1?version=red%2Fblue",
        ] {
            let row = chapter("manga/7", id, "Snow", None)?;
            assert!(part_key("manga/7", &row.key).is_err());
        }
        Ok(())
    }

    fn index(n: u32, selected: u32, more: bool) -> ResultOf<Index> {
        let chapters = if n == selected {
            vec![chapter("series", "winter", "Snow", None)?]
        } else {
            vec![chapter("series", "spring", "Rain", None)?]
        };
        Ok(ChapterPage {
            chapters,
            has_next_page: more,
        }
        .into())
    }

    #[test]
    fn absent_hint_scans_from_first_page() -> ResultOf<()> {
        let mut seen = vec![];
        let key = format!("{SITE}/series/episode/winter");
        let (row, _) = find_member(&key, None, |n| {
            seen.push(n);
            index(n, 3, n < 3)
        })?;
        assert_eq!(row.key, key);
        assert_eq!(seen, [1, 2, 3]);
        Ok(())
    }

    #[test]
    fn shifted_member_skips_already_fetched_page() -> ResultOf<()> {
        let mut seen = vec![];
        let key = format!("{SITE}/series/episode/winter");
        let (page, _) = index_cursor("3.256").ok_or(BAD)?;
        let (row, _) = find_member(&key, Some(page), |n| {
            seen.push(n);
            index(n, 4, n < 5)
        })?;
        assert_eq!(row.key, key);
        assert_eq!(seen, [3, 1, 2, 4]);
        Ok(())
    }

    #[test]
    fn last_page_can_shift_back_without_repeating_requests() -> ResultOf<()> {
        let mut seen = vec![];
        let key = format!("{SITE}/series/episode/winter");
        find_member(&key, Some(4), |n| {
            seen.push(n);
            index(n, 2, n < 4)
        })?;
        assert_eq!(seen, [4, 1, 2]);
        Ok(())
    }

    #[test]
    fn cursor_is_canonical_and_bounded() {
        for value in [
            "", "+3", "03", "3.0", "1.257", "2.0256", "3.4096", "2.256.0", "9",
        ] {
            assert_eq!(index_cursor(value), None);
        }
        assert_eq!(index_cursor("8.3840"), Some((8, 3840)));
    }

    #[test]
    fn fresh_denial_and_missing_rows_do_not_authorize_images() {
        let mut seen = vec![];
        let key = format!("{SITE}/series/episode/winter");
        let denied = find_member(&key, Some(4), |n| {
            seen.push(n);
            Err(DENIED.into())
        });
        assert_eq!(seen, [4]);
        assert_eq!(denied.err().as_deref(), Some(DENIED));
        seen.clear();
        let absent = find_member(&key, Some(8), |n| {
            seen.push(n);
            index(n, 0, n < 8)
        });
        assert_eq!(seen, [8, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(absent.err().as_deref(), Some(DENIED));
    }
}
