//! Shared ABI adapter for the regional Keiyoushi ports. Apache-2.0.
//! Site modules own routes and interpretation. Only revalidated index members
//! can become requests. Response-provided image origins never become grants.
use crate::{DESCRIPTION, ID, KIND, LANGUAGE, LATEST, MATURE, NAME, ORIGINS, SITE, provider};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Request, Track, Work},
    host::http,
    templates::media::{Edition, illustrated},
};
pub use omnira_source_sdk::{host::html::Node, protocol::*};
pub use serde_json::Value;

pub type ResultOf<T> = Result<T, String>;
pub const BAD: &str = "source.invalid_response";
pub const DENIED: &str = "source.permission";
pub const LIMIT: &str = "source.limit";
pub const UNSUPPORTED: &str = "source.unsupported";

pub fn origin(url: &str) -> ResultOf<&str> {
    let (host, path) = url.strip_prefix("https://").and_then(|s| s.split_once('/')).ok_or(DENIED)?;
    if host.is_empty() || !host.bytes().all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
        || url.len() > 4096 || url.contains(['#', '\\'])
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
        req.headers.insert("Accept".into(), "application/json".into());
    }
    if xhr {
        req.headers.insert("X-Requested-With".into(), "XMLHttpRequest".into());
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
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| BAD.into())
}

pub fn array(v: &Value) -> ResultOf<&[Value]> {
    v.as_array().filter(|a| a.len() <= 4096).map(Vec::as_slice).ok_or_else(|| BAD.into())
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
    if title.trim().is_empty() || path.is_empty() || path.len() > 512 || path.contains("/episode/") {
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
}

#[derive(Default)]
pub struct Reader;

fn relative(key: &str) -> ResultOf<&str> {
    key.strip_prefix(SITE).and_then(|s| s.strip_prefix('/')).ok_or_else(|| DENIED.into())
}

fn checked_index(path: &str, n: u32) -> ResultOf<ChapterPage> {
    provider::validate(path)?;
    if !(1..=100).contains(&n) {
        return Err(LIMIT.into());
    }
    let page = provider::chapters(path, n)?;
    let mut keys = std::collections::BTreeSet::new();
    if page.chapters.len() > 4096 || page.chapters.iter().any(|row| !keys.insert(&row.key)) {
        return Err(BAD.into());
    }
    Ok(page)
}

// Avoid accepting arbitrary chapter routes in either ABI. Paging is bounded
// independently of the site's continuation flag and of host request quotas.
const MAX_INDEX_REQUESTS: u32 = 8;

fn member(path: &str, id: &str) -> ResultOf<ChapterItem> {
    let key = format!("{SITE}/{path}/episode/{id}");
    for n in 1..=MAX_INDEX_REQUESTS {
        let page = checked_index(path, n)?;
        if let Some(item) = page.chapters.into_iter().find(|item| item.key == key) {
            return Ok(item);
        }
        if !page.has_next_page {
            return Err(DENIED.into());
        }
    }
    // Never turn a bounded, incomplete lookup into an authorization decision.
    Err(LIMIT.into())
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

impl Source for Reader {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: ID.into(), name: NAME.into(), lang: LANGUAGE.into(), version: 1,
            nsfw: MATURE, base_urls: ORIGINS.iter().map(|s| s.to_string()).collect(),
            supports_latest: LATEST, description: DESCRIPTION.into(),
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

    fn get_book_list(&self, listing: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        if listing != "popular" && !(listing == "latest" && LATEST) {
            return Err(UNSUPPORTED.into());
        }
        browse(listing, "", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        browse("search", query.trim(), page, filters)
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> {
        let path = relative(key)?;
        provider::validate(path)?;
        let result = provider::details(path)?;
        if result.key != key || result.title.trim().is_empty() {
            return Err(BAD.into());
        }
        Ok(result)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        checked_index(relative(key)?, page.unwrap_or(1))
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let (path, id) = relative(key)?.split_once("/episode/").ok_or(DENIED)?;
        member(path, id)?;
        let Images::Direct(urls) = provider::images(path, id)? else {
            return Err(UNSUPPORTED.into());
        };
        if !(1..=128).contains(&urls.len()) {
            return Err(LIMIT.into());
        }
        urls.into_iter().map(|url| {
            if !ORIGINS.contains(&origin(&url)?) {
                return Err(DENIED.into());
            }
            Ok(ChapterPageContent::ImageUrl { url, alt: None })
        }).collect()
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

impl ExtendedSource for Reader {
    fn capabilities(&self) -> Vec<Capability> {
        vec![CONTENT.optional(), RESOLVE.optional(), ILLUSTRATED.optional()]
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        provider::validate(&req.work_key).map_err(failure)?;
        if req.part_key.is_some() || req.asset_key.is_some() || req.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Work::illustrated_catalog(&req.work_key, KIND, NAME).into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        let path = &req.work_key;
        provider::validate(path).map_err(failure)?;
        let mut edition = match KIND {
            "manhwa" => Edition::manhwa(),
            "manhua" => Edition::manhua(),
            _ => Edition::manga(),
        };
        edition.language = Some(LANGUAGE);
        let mut work = edition.work(path, NAME, vec![]);
        let Some(part) = &req.part_key else {
            if req.asset_key.is_some() {
                return Err(Failure::Permission);
            }
            let cursor = req.cursor.as_deref().unwrap_or("1");
            let (page_number, offset) = cursor.split_once('.').unwrap_or((cursor, "0"));
            let n = page_number.parse::<u32>().map_err(|_| Failure::Permission)?;
            let offset = offset.parse::<usize>().map_err(|_| Failure::Permission)?;
            if !(1..=MAX_INDEX_REQUESTS).contains(&n) || offset >= 4096 || !offset.is_multiple_of(256) {
                return Err(Failure::Permission);
            }
            let page = checked_index(path, n).map_err(failure)?;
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
                let key = relative(&row.key).map_err(failure)?;
                work.parts.push(edition.part(key, &row.title, vec![]));
            }
            return Ok(Page { work, next_cursor });
        };
        if req.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let (parent, id) = part.split_once("/episode/").ok_or(Failure::Permission)?;
        if parent != path {
            return Err(Failure::Permission);
        }
        let row = member(path, id).map_err(failure)?;
        let mut review = None;
        let segments = match provider::images(path, id).map_err(failure)? {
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
            list @ (Images::Deferred(..) | Images::Temporary(_)) => {
                let count = match &list {
                    Images::Temporary(urls) => urls.len(),
                    Images::Deferred(count, _) => *count,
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
                            Images::Deferred(_, resolve_asset) => resolve_asset(path, id, n).map_err(failure)?,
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
        work.parts.push(edition.part(part, &row.title, segments));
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
    let path = url.strip_prefix(SITE).and_then(|s| s.strip_prefix('/')).ok_or(DENIED)?;
    let path = path.split('?').next().ok_or(DENIED)?;
    if path.len() > 500 || path.trim_end_matches('/').split('/').any(|part| {
        part.is_empty() || part.starts_with('.') || !part.chars().all(|c| c.is_alphanumeric() || "_-.%".contains(c))
    }) || ["%2e", "%2f", "%5c", "%25"].iter().any(|token| path.to_ascii_lowercase().contains(token)) {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

pub fn work_path(path: &str, prefix: &str) -> ResultOf<()> {
    let slug = path.strip_prefix(prefix).ok_or(DENIED)?.trim_end_matches('/');
    if slug.contains('/') || local_path(&format!("/{path}"))? != path {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn field(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(node.select_first(selector)?.map(|el| el.text().trim().to_string()).filter(|s| !s.is_empty()))
}

pub fn attr(node: &Node, selector: &str, key: &str) -> ResultOf<Option<String>> {
    Ok(node.select_first(selector)?.and_then(|el| el.attr(key)).filter(|s| !s.is_empty()))
}

pub fn href(node: &Node) -> ResultOf<String> {
    local_path(&node.attr("href").ok_or(BAD)?)
}

pub fn linked_images(id: &str, selector: &str, fields: &[&str], distinct: bool) -> ResultOf<Images> {
    if local_path(&format!("/{id}"))? != id {
        return Err(DENIED.into());
    }
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for img in doc.select(selector)? {
        let src = fields.iter().find_map(|key| img.attr(key).filter(|s| !s.trim().is_empty())).ok_or(BAD)?;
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
        if origin(source)? != SITE { return Err(DENIED.into()); }
        req.headers.insert("X-Requested-With".into(), "XMLHttpRequest".into());
        req.headers.insert("Referer".into(), source.to_string());
    }
    req.headers.insert("Content-Type".into(), "application/json".into());
    req.headers.insert("Accept".into(), "application/json".into());
    serde_json::from_str(&receive(req)?).map_err(|_| BAD.into())
}

pub fn filter_text<'a>(filters: &'a [FilterValue], id: &str) -> &'a str {
    filters.iter().find(|f| f.id == id).map_or("", |f| f.value.trim())
}

pub fn one_book(row: BookDetails) -> BookPage {
    BookPage {
        books: vec![BookItem { key: row.key, title: row.title, author: row.author, cover_url: row.cover_url }],
        has_next_page: false,
    }
}

pub fn document_header(url: &str, name: &str) -> ResultOf<(Node, Option<String>)> {
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    let res = response(req)?;
    let header = res.headers.into_iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value);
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
    req.headers.insert("Content-Type".into(), "application/x-www-form-urlencoded".into());
    if json {
        req.headers.insert("Accept".into(), "application/json".into());
    }
    receive(req)
}

/// Inertia's public navigation protocol only. Never copy arbitrary headers
/// from the page. A stale asset version is left for the next navigation.
pub fn inertia(url: &str, version: &str) -> ResultOf<Value> {
    if origin(url)? != SITE || version.is_empty() || version.len() > 128
        || !version.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("X-Inertia".into(), "true".into());
    req.headers.insert("X-Inertia-Version".into(), version.into());
    req.headers.insert("Accept".into(), "application/json".into());
    let mut data: Value = serde_json::from_str(&receive(req)?).map_err(|_| BAD)?;
    if !data["props"].is_object() {
        return Err(BAD.into());
    }
    Ok(data["props"].take())
}

/// Backlinks on registered aliases map to the configured site. A submitted
/// URL never selects the host for a request.
pub fn linked_series(q: &str, aliases: &[&str], prefix: &str, selector: &str) -> ResultOf<Option<BookPage>> {
    let Some(raw) = aliases.iter().find_map(|alias| q.strip_prefix(*alias).and_then(|s| s.strip_prefix('/'))) else {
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
    req.headers.insert("Accept".into(), "application/json".into());
    let res = response(req)?;
    let pages = res.headers.iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("x-wp-totalpages"))
        .and_then(|(_, value)| value.parse().ok()).unwrap_or(1);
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
    req.headers.insert("X-Requested-With".into(), "XMLHttpRequest".into());
    req.headers.insert("Referer".into(), chapter.into());
    req.headers.insert("Accept".into(), "application/json".into());
    serde_json::from_str(&receive(req)?).map_err(|_| BAD.into())
}

/// Read a declared structured metadata block without running scripts.
pub fn linked_data(doc: &Node) -> ResultOf<Value> {
    let raw = doc.select_first("script[type='application/ld+json']")?.ok_or(BAD)?.outer_html();
    let body = raw.split_once('>').ok_or(BAD)?.1.rsplit_once("</script>").ok_or(BAD)?.0;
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
    req.headers.insert("Content-Type".into(), "application/qwik-json".into());
    req.headers.insert("Referer".into(), url.into());
    serde_json::from_str(&receive(req)?).map_err(|_| BAD.into())
}

/// Enrich an index without making date parsing a prerequisite for reading.
/// Host utility batches avoid a host call per episode. Empty slots preserve
/// the correspondence between the chapter keys and their source rows.
pub fn upload_dates(items: &mut [ChapterItem], texts: &[String]) {
    if items.len() != texts.len() { return; }
    for (chunk, labels) in items.chunks_mut(64).zip(texts.chunks(64)) {
        let values = labels.iter().map(|s| {
            let trimmed = s.trim();
            if trimmed.len() <= 80 { trimmed } else { "" }
        }).collect::<Vec<_>>();
        if values.iter().all(|s| s.is_empty()) { continue; }
        if let Ok(parsed) = omnira_source_sdk::host::utilities::dates(&values, None)
            && parsed.len() == chunk.len()
        {
            for (item, date) in chunk.iter_mut().zip(parsed) {
                if let Some(ms) = date.filter(|ms| *ms > 0) { item.date_upload = Some(ms); }
            }
        }
    }
}
