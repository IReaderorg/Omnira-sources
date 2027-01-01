// SPDX-License-Identifier: Apache-2.0
// Shared transport and ABI for the Keiyoushi illustrated family adapters.
// A source includes only its own registration and family.
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, CONTENT, RESOLVE, ILLUSTRATED},
    content::{Page, Part, Request, Track, Work},
    host::{http, utilities},
    protocol::*,
    templates::media::{Edition, illustrated::review_origin, volume},
};

type Reply<T> = Result<T, String>;
type LinkHandler = fn(&str) -> Reply<BookDetails>;

type Related = fn(&str) -> Reply<Vec<BookItem>>;

fn direct_book(raw: &str) -> Reply<BookDetails> {
    let handler=family::direct().ok_or(UNSUPPORTED)?;
    let clean=raw.split(['?', '#']).next().ok_or(DENIED)?;
    path(clean)?;
    let item=handler(clean)?;
    path(&item.key)?;
    if item.title.trim().is_empty() {return Err(INVALID.into());}
    Ok(item)
}
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const LIMIT: &str = "source.limit";
const UNSUPPORTED: &str = "source.unsupported";
const WINDOW: usize = 200;

fn origin(url: &str) -> Reply<&str> {
    let (host, path) = url.strip_prefix("https://").and_then(|s| s.split_once('/')).ok_or(DENIED)?;
    if host.is_empty() || !host.contains('.') || host.contains(['@', '#', '?', ':'])
        || url.len() > 4096 || url.contains(['\\', '#'])
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
        || path.split('?').next().unwrap_or("").split('/').any(|s| {
            matches!(s, "." | "..") || s.to_ascii_lowercase().contains("%2e")
        })
    {
        return Err(DENIED.into());
    }
    Ok(&url[..8 + host.len()])
}

fn local(url: &str) -> Reply<&str> {
    if origin(url)? != SITE { return Err(DENIED.into()); }
    Ok(url)
}

fn granted(url: &str) -> Reply<&str> {
    let host = origin(url)?;
    if !ORIGINS.contains(&host) { return Err(DENIED.into()); }
    Ok(host)
}

fn path(url: &str) -> Reply<&str> {
    let key = local(url)?.get(SITE.len()+1..).ok_or(DENIED)?;
    if key.is_empty() || key.len() > 256 || key.contains([':', '?']) || key.starts_with('/') || key.contains("//") {
        return Err(DENIED.into());
    }
    Ok(key)
}

fn absolute(base: &str, value: &str) -> Reply<String> {
    let value = value.trim();
    if value.is_empty() || value.starts_with('#') { return Err(INVALID.into()); }
    let url = if value.starts_with("https://") { value.to_owned() } else { utilities::join(base, value)? };
    origin(&url)?;
    Ok(url)
}

fn link(base: &str, value: &str) -> Reply<String> {
    let url = absolute(base, value)?;
    local(&url)?;
    Ok(url)
}

fn response(res: HostHttpResponse) -> Reply<String> {
    response_from(res, SITE)
}

fn response_from(res: HostHttpResponse, approved: &str) -> Reply<String> {
    match res.status {
        401 => return Err("source.authentication".into()),
        402 => return Err("source.subscription".into()),
        403 => return Err(DENIED.into()),
        404 | 410 => return Err("source.removed".into()),
        429 => return Err("source.rate_limited".into()),
        200..=299 => (),
        _ => return Err("source.network".into()),
    }
    if origin(&res.final_url)? != approved { return Err(DENIED.into()); }
    if res.body.len() > 3 * 1024 * 1024 { return Err(LIMIT.into()); }
    if SLUG=="raindropfansub" && approved==SITE {
        let head=res.body.as_bytes();
        let prefix=String::from_utf8_lossy(&head[..head.len().min(4096)]);
        if prefix.contains("/.lsrecap/recaptcha") || prefix.contains("<title>One moment, please...</title>") {
            return Err("source.verification".into());
        }
    }
    if res.final_url.starts_with(&format!("{approved}/Account/Login")) { return Err("source.authentication".into()); }
    Ok(res.body)
}

fn get(url: &str) -> Reply<String> {
    response(http::get(local(url)?)?)
}

/// Optional parsing operations shared by the registered reader families.
pub mod reader_helpers {
    include!("reader_helpers.rs");
}

include!("chapter_row.rs");

fn chapter(key: String, title: String) -> Reply<ChapterRow> {
    local(&key)?;
    if title.trim().is_empty() { return Err(INVALID.into()); }
    Ok(ChapterRow { key, title: title.trim().into(), ..ChapterRow::default() })
}

fn index(book: &str) -> Reply<Vec<ChapterRow>> {
    path(book)?;
    let mut rows = family::chapters(book)?;
    if rows.len() > 1600 { return Err(LIMIT.into()); }
    let mut keys = std::collections::BTreeSet::new();
    rows.retain(|c| keys.insert(c.key.clone()));
    for row in &mut rows { row.fill_numbers(); }
    Ok(rows)
}

fn pages(key: &str) -> Reply<Vec<String>> {
    local(key)?;
    checked_urls(family::pages(key)?)
}

fn selected_pages(row:&ChapterRow) -> Reply<Vec<String>> {
    local(&row.key)?;
    match &row.reader {
        Some(reader) => checked_urls((reader.pages)(&row.key,&reader.id)?),
        None => pages(&row.key),
    }
}

fn checked_urls(urls:Vec<String>) -> Reply<Vec<String>> {
    if urls.is_empty() { return Err(INVALID.into()); }
    if urls.len() > 512 { return Err(LIMIT.into()); }
    for url in &urls { granted(url)?; }
    Ok(urls)
}

fn browse(listing: &str, query: &str, page: u32, filters: &[FilterValue]) -> Reply<BookPage> {
    if !(1..=100).contains(&page) || query.len() > 256 || filters.len() > 64
        || filters.iter().any(|f| f.value.len() > 256) { return Err(LIMIT.into()); }
    let mut defaults=vec![];
    let filters=if let Some(selected)=preferred_language()
        && !filters.iter().any(|v|v.id==selected.id && !v.value.is_empty()) {
        defaults.push(selected);
        defaults.extend_from_slice(filters);
        defaults.as_slice()
    } else {filters};
    let mut result = family::browse(listing, query.trim(), page, filters)?;
    let mut keys = std::collections::BTreeSet::new();
    result.books.retain(|b| !b.title.trim().is_empty() && path(&b.key).is_ok() && keys.insert(b.key.clone()));
    if result.books.is_empty() { result.has_next_page = false; }
    Ok(result)
}

#[derive(Default)]
struct Reader;
omnira_source_sdk::export_extended_source!(Reader);

impl Source for Reader {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: ID.into(), name: NAME.into(), lang: LANG.into(), version: SOURCE_VERSION,
            base_urls: ORIGINS.iter().map(|s|s.to_string()).collect(), nsfw: MATURE, supports_latest: LATEST,
            description: DESCRIPTION.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        let mut rows = vec![Listing::popular()];
        if LATEST { rows.push(Listing::latest()); }
        rows
    }

    fn filters(&self) -> Vec<FilterDef> {
        let mut fields=family::filters();
        if let Some(preferred)=preferred_language() {
            for field in &mut fields {
                if let FilterDef::Select {id,options,..}=field && *id==preferred.id
                    && let Some(index)=options.iter().position(|s|s==&preferred.value) {
                    options[..=index].rotate_right(1);
                }
            }
        }
        fields
    }

    fn get_book_list(&self, id: &str, page: u32, filters: &[FilterValue]) -> Reply<BookPage> {
        if id != "popular" && !(LATEST && id == "latest") { return Err(UNSUPPORTED.into()); }
        browse(id, "", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Reply<BookPage> {
        if query.trim().starts_with("https://") {
            if page!=1 {return Err(LIMIT.into());}
            let book=direct_book(query.trim())?;
            return Ok(BookPage {
                books: vec![BookItem {key:book.key, title:book.title, author:book.author, cover_url:book.cover_url}],
                has_next_page:false,
            });
        }
        browse("search", query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> Reply<BookDetails> {
        path(key)?;
        let row = family::details(key)?;
        if row.title.trim().is_empty() || row.key != key { return Err(INVALID.into()); }
        Ok(row)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> Reply<ChapterPage> {
        let n = page.unwrap_or(1);
        if !(1..=8).contains(&n) { return Err(LIMIT.into()); }
        let rows = index(key)?;
        let end = n as usize * WINDOW;
        Ok(ChapterPage {
            has_next_page: rows.len() > end,
            chapters: rows.into_iter().skip(end-WINDOW).take(WINDOW).map(ChapterItem::from).collect(),
        })
    }

    fn get_chapter_content(&self, key: &str) -> Reply<Vec<ChapterPageContent>> {
        // Public product keys carry their parent for ABI 1. The extended
        // resolver has already checked the selected row against the index.
        if let Some((_,work)) = key.split_once("?work=") {
            let book=format!("{SITE}/{work}");
            if !index(&book)?.iter().any(|row|row.key==key) {return Err(DENIED.into());}
        }
        let urls = pages(key)?;
        if urls.len() > 128 { return Err(LIMIT.into()); }
        urls.into_iter().map(|url| {
            granted(&url)?;
            Ok(ChapterPageContent::ImageUrl { url, alt: None })
        }).collect()
    }
}

fn failure(code: String) -> Failure {
    [Failure::Permission, Failure::Authentication, Failure::Verification, Failure::Network,
     Failure::Removed, Failure::Subscription, Failure::RateLimited, Failure::Unsupported,
     Failure::Unavailable, Failure::Region, Failure::Expired, Failure::Stale]
        .into_iter().find(|f| f.code() == code).unwrap_or(Failure::InvalidResponse)
}

fn work(req: &Request) -> Result<String, Failure> {
    let key = format!("{SITE}/{}", req.work_key);
    path(&key).map_err(failure)?;
    if req.asset_key.is_some() && req.part_key.is_none() { return Err(Failure::Unsupported); }
    Ok(key)
}

include!("source_preferences.rs");

const COVER_HOSTS: omnira_source_sdk::capabilities::Feature =
    omnira_source_sdk::capabilities::Feature::new("host.cover_origins", 1);

impl ExtendedSource for Reader {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = vec![CONTENT.optional(), RESOLVE.optional(), ILLUSTRATED.optional(), COVER_HOSTS.optional()];
        if family::direct().is_some() || family::RELATED.is_some() {
            features.push(omnira_source_sdk::capabilities::DISCOVERY.optional());
        }
        if preference_schema().is_some() {
            features.push(omnira_source_sdk::capabilities::PREFERENCES.optional());
        }
        features
    }

    fn discovery(&self, request: &omnira_source_sdk::discovery::Request)
        -> Result<omnira_source_sdk::discovery::Response, Failure> {
        use omnira_source_sdk::discovery as d;
        let direct=family::direct().is_some();
        let related=family::RELATED;
        if !direct && related.is_none() {return Err(Failure::Unsupported);}
        match request {
            d::Request::Schema => {
                let mut sections=vec![];
                if direct {sections.push(d::Choice::new("series", "directLink", "Open series link"));}
                if related.is_some() {sections.push(d::Choice::new("related", "related", "Related titles"));}
                Ok(d::Response::Schema(d::Schema {sections,..d::Schema::default()}))
            }
            d::Request::Query(query) => {
                if query.cursor.is_some() {return Err(Failure::Unsupported);}
                let books=match query.section.as_str() {
                    "series" if direct && query.book_url.is_none()=>{
                        let book=direct_book(query.query.as_deref().ok_or(Failure::Permission)?).map_err(failure)?;
                        vec![BookItem {key:book.key,title:book.title,author:book.author,cover_url:book.cover_url}]
                    }
                    "related"=>{
                        let key=query.book_url.as_deref().ok_or(Failure::Permission)?;
                        path(key).map_err(failure)?;
                        related.ok_or(Failure::Unsupported)?(key).map_err(failure)?
                    }
                    _=>return Err(Failure::Unsupported),
                };
                let mut seen=std::collections::BTreeSet::new();
                let mut items=vec![];
                let cover_hosts = COVER_HOSTS.supported();
                for book in books {
                    let key=path(&book.key).map_err(failure)?.to_owned();
                    if query.book_url.as_ref()==Some(&book.key) || book.title.trim().is_empty() || !seen.insert(key.clone()) {continue;}
                    items.push(d::Item {
                        key, kind:KIND.into(), title:book.title, author:book.author,
                        book_url:book.key, cover_url:book.cover_url.filter(|s|cover_hosts || path(s).is_ok()),
                        ..d::Item::default()
                    });
                    if items.len()==128 {break;}
                }
                Ok(d::Response::Page(d::Page {items, ..d::Page::default()}))
            }
        }
    }

    fn preferences(&self) -> Result<omnira_source_sdk::preferences::Schema, Failure> {
        preference_schema().ok_or(Failure::Unsupported)
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        work(req)?;
        if req.cursor.is_some() || req.part_key.is_some() || req.asset_key.is_some() { return Err(Failure::Unsupported); }
        Ok(Work::illustrated_catalog(&req.work_key, KIND, NAME).into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        let key = work(req)?;
        let mut edition = if KIND == "manhwa" { Edition::manhwa() } else { Edition::manga() };
        edition.language = match (LANG, SLUG) {
            ("multi", "mangaclub" | "mangamulti") => req.work_key.split('/').next().map(|s|match s {
                "pt"|"pt-br"=>"pt-BR", _=>s,
            }),
            ("multi", _) => None,
            _ => Some(LANG),
        };
        let rows = index(&key).map_err(failure)?;
        let part_key = |c: &ChapterRow| c.key[SITE.len()+1..].split("?work=").next().unwrap_or_default().to_owned();
        if let Some(wanted) = &req.part_key {
            if req.cursor.is_some() { return Err(Failure::Unsupported); }
            // Recheck public chapter membership before requesting any image plan.
            let row = rows.iter().find(|r| part_key(r) == *wanted).ok_or(Failure::Permission)?;
            if let Some(plan) = &row.deferred && plan.count > 8 {
                return deferred_gallery(req,&edition,row,plan);
            }
            if req.asset_key.is_some() { return Err(Failure::Unsupported); }
            let urls = selected_pages(row).map_err(failure)?;
            return selected_images(req,&edition,row,urls);
        }
        let n = match req.cursor.as_deref() {
            None => 0,
            Some(s) => s.parse::<usize>().ok().filter(|n| (1..8).contains(n)).ok_or(Failure::Permission)?,
        };
        let mut catalog = edition.work(&req.work_key, NAME, vec![]);
        for row in rows.iter().skip(n*WINDOW).take(WINDOW) {
            let mut part = edition.part(&part_key(row), &row.title, vec![]);
            row.describe(&mut catalog, &mut part);
            catalog.parts.push(part);
        }
        Ok(Page {
            work: catalog,
            next_cursor: (rows.len() > (n+1)*WINDOW).then(|| (n+1).to_string()),
        })
    }
}

// Large page-at-a-time galleries cannot be expanded in a single invocation.
// The chapter and its current page count have already been re-read. Only
// explicitly granted origins may be used at the individual asset stage.
fn deferred_gallery(req:&Request, edition:&Edition<'_>, row:&ChapterRow,
    plan:&DeferredGallery) -> Result<Page,Failure> {
    let part_key=req.part_key.as_deref().ok_or(Failure::Permission)?;
    if !(1..=512).contains(&plan.count) {return Err(Failure::InvalidResponse);}
    let mut work=edition.work(&req.work_key,NAME,vec![]);
    let mut part=edition.part(part_key,&row.title,vec![]);
    row.describe(&mut work,&mut part);
    for n in 1..=plan.count {
        let key=format!("image-{n}");
        let label=format!("Page {n}");
        let track=if let Some(wanted)=&req.asset_key {
            if &key!=wanted {continue;}
            let url=(plan.image)(&row.key,n).map_err(failure)?;
            if !ORIGINS.contains(&origin(&url).map_err(failure)?) {return Err(Failure::Permission);}
            Track::file(&key,"image",&label,url)
        } else {
            Track::deferred(&key,"image",&label,key.clone())
        };
        part.segments.push(edition.segment(&format!("page-{n}"),vec![track]));
    }
    if part.segments.is_empty() {return Err(Failure::Permission);}
    work.parts.push(part);
    Ok(work.into())
}

// Called only after the selector has matched a current public chapter row.
fn selected_images(req:&Request, edition:&Edition<'_>, row:&ChapterRow, urls:Vec<String>) -> Result<Page, Failure> {
    let wanted=req.part_key.as_deref().ok_or(Failure::Permission)?;
    let mut review = None;
    for url in &urls {
        let host = origin(url).map_err(failure)?;
        if host != SITE && *review.get_or_insert(host) != host {
            return Err(Failure::Permission);
        }
    }
    let review = review.map(str::to_owned);
    let images = edition.numbered_images(0, urls)?;
    let mut selected = edition.work(&req.work_key, NAME, vec![]);
    let mut part = edition.part(wanted, &row.title, vec![]);
    row.describe(&mut selected, &mut part);
    let Some(host) = review else {
        part.segments = images;
        selected.parts.push(part);
        return Ok(selected.into());
    };

    // SDK review accepts only the candidate host. Keep granted segments
    // apart, then restore the original page order and positional keys.
    let mut local_pages = Vec::new();
    for (position, segment) in images.into_iter().enumerate() {
        let url = segment.tracks.first().and_then(|t| t.url.as_deref()).ok_or(Failure::InvalidResponse)?;
        if origin(url).map_err(failure)? == SITE {
            local_pages.push((position, segment));
        } else {
            part.segments.push(segment);
        }
    }
    selected.parts.push(part);
    let mut result = review_origin(req, selected.into(), &host)?;
    let part = result.work.parts.first_mut().ok_or(Failure::InvalidResponse)?;
    for (position, segment) in local_pages {
        if position > part.segments.len() { return Err(Failure::InvalidResponse); }
        part.segments.insert(position, segment);
    }
    Ok(result)
}

include!("../source_version.rs");
