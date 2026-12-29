// SPDX-License-Identifier: Apache-2.0
// Shared transport and ABI for the Keiyoushi illustrated family adapters.
// A source includes only its own registration and family.
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, CONTENT, RESOLVE, ILLUSTRATED},
    content::{Page, Request, Work},
    host::{html::Node, http, utilities},
    protocol::*,
    simple::encode_query_component as encode,
    templates::media::{Edition, illustrated::review_origin},
};

type Reply<T> = Result<T, String>;
const INVALID: &str = "source.invalid_response";
const DENIED: &str = "source.permission";
const LIMIT: &str = "source.limit";
const UNSUPPORTED: &str = "source.unsupported";
const WINDOW: usize = 200;

fn family_origin() -> Option<&'static str> {
    match ID {
        "org.omnira.en.comizy" => Some("https://api.comizy.io"),
        "org.omnira.en.mangabuddy" => Some("https://api.mangak.io"),
        "org.omnira.en.toonilyme" => Some("https://api.toontop.io"),
        _ => None,
    }
}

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
    Ok(res.body)
}

fn get(url: &str) -> Reply<String> {
    response(http::get(local(url)?)?)
}

fn document(url: &str) -> Reply<Node> {
    Node::parse(&get(url)?)
}

fn first(node: &Node, selector: &str) -> Reply<Node> {
    node.select_first(selector)?.ok_or_else(|| INVALID.into())
}

fn label(node: &Node, selector: &str) -> Reply<Option<String>> {
    Ok(node.select_first(selector)?.map(|n| n.text().trim().to_owned()).filter(|s| !s.is_empty()))
}

fn labels(node: &Node, selector: &str) -> Reply<Vec<String>> {
    Ok(node.select(selector)?.into_iter().map(|n| n.text().trim().to_owned()).filter(|s| !s.is_empty()).collect())
}

fn attr(node: &Node, names: &[&str]) -> Option<String> {
    names.iter().filter_map(|a| node.attr(a)).find(|v| !v.trim().is_empty() && !v.starts_with("data:"))
}

fn cover(base: &str, value: Option<String>) -> Option<String> {
    value.and_then(|v| link(base, &v).ok())
}

fn images(doc: &Node, url: &str, selector: &str, attrs: &[&str]) -> Reply<Vec<String>> {
    doc.select(selector)?.iter().map(|n| absolute(url, &attr(n, attrs).ok_or(INVALID)?)).collect()
}

fn field<'a>(filters: &'a [FilterValue], id: &str) -> &'a str {
    filters.iter().find(|v| v.id == id).map(|v| v.value.trim()).unwrap_or("")
}

fn choice(id: &str, label: &str, values: &[&str]) -> FilterDef {
    FilterDef::Select {
        id: id.into(), label: label.into(), options: values.iter().map(|s| s.to_string()).collect(),
    }
}

fn input(id: &str, label: &str) -> FilterDef {
    FilterDef::Text { id: id.into(), label: label.into() }
}

fn chapter(key: String, title: String) -> Reply<ChapterItem> {
    local(&key)?;
    if title.trim().is_empty() { return Err(INVALID.into()); }
    Ok(ChapterItem { key, title: title.trim().into(), number: None, date_upload: None })
}

fn index(book: &str) -> Reply<Vec<ChapterItem>> {
    path(book)?;
    let mut rows = family::chapters(book)?;
    if rows.len() > 1600 { return Err(LIMIT.into()); }
    let mut keys = std::collections::BTreeSet::new();
    rows.retain(|c| keys.insert(c.key.clone()));
    Ok(rows)
}

fn pages(key: &str) -> Reply<Vec<String>> {
    local(key)?;
    let urls = family::pages(key)?;
    if urls.is_empty() { return Err(INVALID.into()); }
    if urls.len() > 512 { return Err(LIMIT.into()); }
    for url in &urls { origin(url)?; }
    Ok(urls)
}

fn browse(listing: &str, query: &str, page: u32, filters: &[FilterValue]) -> Reply<BookPage> {
    if !(1..=100).contains(&page) || query.len() > 256 || filters.len() > 64
        || filters.iter().any(|f| f.value.len() > 256) { return Err(LIMIT.into()); }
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
        let mut manifest = SourceManifest {
            id: ID.into(), name: NAME.into(), lang: LANG.into(), version: 1,
            base_urls: vec![SITE.into()], nsfw: MATURE, supports_latest: LATEST,
            description: DESCRIPTION.into(),
        };
        if let Some(api) = family_origin() { manifest.base_urls.push(api.into()); }
        manifest
    }

    fn listings(&self) -> Vec<Listing> {
        let mut rows = vec![Listing::popular()];
        if LATEST { rows.push(Listing::latest()); }
        rows
    }

    fn filters(&self) -> Vec<FilterDef> { family::filters() }

    fn get_book_list(&self, id: &str, page: u32, filters: &[FilterValue]) -> Reply<BookPage> {
        if id != "popular" && !(LATEST && id == "latest") { return Err(UNSUPPORTED.into()); }
        browse(id, "", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Reply<BookPage> {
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
            chapters: rows.into_iter().skip(end-WINDOW).take(WINDOW).collect(),
        })
    }

    fn get_chapter_content(&self, key: &str) -> Reply<Vec<ChapterPageContent>> {
        let urls = pages(key)?;
        if urls.len() > 128 { return Err(LIMIT.into()); }
        urls.into_iter().map(|url| {
            local(&url)?;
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
    if req.asset_key.is_some() { return Err(Failure::Unsupported); }
    Ok(key)
}

impl ExtendedSource for Reader {
    fn capabilities(&self) -> Vec<Capability> {
        vec![CONTENT.optional(), RESOLVE.optional(), ILLUSTRATED.optional()]
    }

    fn content(&self, req: &Request) -> Result<Page, Failure> {
        work(req)?;
        if req.cursor.is_some() || req.part_key.is_some() { return Err(Failure::Unsupported); }
        Ok(Work::illustrated_catalog(&req.work_key, KIND, NAME).into())
    }

    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        let key = work(req)?;
        let mut edition = if KIND == "manhwa" { Edition::manhwa() } else { Edition::manga() };
        edition.language = match (LANG, SLUG) {
            ("multi", "mangaclub" | "mangamulti") => req.work_key.split('/').next(),
            ("multi", _) => None,
            _ => Some(LANG),
        };
        let rows = index(&key).map_err(failure)?;
        let part_key = |c: &ChapterItem| c.key[SITE.len()+1..].split("?work=").next().unwrap_or_default().to_owned();
        if let Some(wanted) = &req.part_key {
            if req.cursor.is_some() { return Err(Failure::Unsupported); }
            // Recheck public chapter membership before requesting any image plan.
            let row = rows.iter().find(|r| part_key(r) == *wanted).ok_or(Failure::Permission)?;
            let urls = pages(&row.key).map_err(failure)?;
            let host = origin(&urls[0]).map_err(failure)?.to_owned();
            if urls.iter().any(|url| origin(url).ok() != Some(host.as_str())) {
                return Err(Failure::Permission);
            }
            let part = edition.part(wanted, &row.title, edition.numbered_images(0, urls)?);
            let result = edition.work(&req.work_key, NAME, vec![part]).into();
            return if host == SITE { Ok(result) } else { review_origin(req, result, &host) };
        }
        let n = match req.cursor.as_deref() {
            None => 0,
            Some(s) => s.parse::<usize>().ok().filter(|n| (1..8).contains(n)).ok_or(Failure::Permission)?,
        };
        let parts = rows.iter().skip(n*WINDOW).take(WINDOW).map(|row| {
            let mut part = edition.part(&part_key(row), &row.title, vec![]);
            part.number = row.number.map(|v| v.to_string());
            part
        }).collect();
        Ok(Page {
            work: edition.work(&req.work_key, NAME, parts),
            next_cursor: (rows.len() > (n+1)*WINDOW).then(|| (n+1).to_string()),
        })
    }
}
