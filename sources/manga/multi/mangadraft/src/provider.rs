//! Public catalog and single-hop reader from MangaDraft.kt. See NOTICE.
pub use crate::filters::filters;
use crate::{SITE, reader::*};
use omnira_source_sdk::{host::http, templates::embedded};
use std::collections::BTreeSet;

const ENDPOINT: &str = "api/catalog/projects";
const SEARCH_PAGE_SIZE: usize = 20;
const SEARCH_PAGE_BUDGET: u32 = 32;

fn accessible(row: &Value) -> bool {
    [
        "locked",
        "is_locked",
        "premium",
        "private",
        "protected",
        "requires_login",
    ]
    .iter()
    .all(|key| matches!(row.get(*key), None | Some(Value::Null | Value::Bool(false))))
}

fn path(raw: &str) -> ResultOf<String> {
    if raw.contains(['?', '#', '\\']) || raw.starts_with("//") {
        return Err(DENIED.into());
    }
    let path = local_path(raw)?;
    if path
        .split('/')
        .any(|s| matches!(s, "login" | "logout" | "account" | "api"))
        || path.contains("/episode/")
        || path.len() > 220
    {
        return Err(DENIED.into());
    }
    Ok(path)
}

pub fn validate(key: &str) -> ResultOf<()> {
    if path(&format!("/{key}"))? != key {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, query: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let params = match mode {
        "popular" => "order=popular&type=all".to_owned(),
        "latest" => "order=news&type=all".to_owned(),
        "search" => crate::filters::query(filters)?,
        _ => return Err(UNSUPPORTED.into()),
    };
    // Upstream exposes the public filters but not free-form title search.
    // Search the filtered catalog pages within the host's existing request
    // budget so an empty first page does not hide later matches.
    let paged_search = mode == "search" && !query.trim().is_empty();
    let offset = if paged_search {
        usize::try_from(n.saturating_sub(1))
            .ok()
            .and_then(|page| page.checked_mul(SEARCH_PAGE_SIZE))
            .ok_or(LIMIT)?
    } else {
        0
    };
    let mut page = if paged_search { 1 } else { n };
    let mut requests = 0;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    let needle = query.trim().to_lowercase();
    let mut matched = 0usize;
    let has_next_page;
    loop {
        if requests >= SEARCH_PAGE_BUDGET {
            return Err(LIMIT.into());
        }
        let data = xhr_json(&format!(
            "{SITE}/{ENDPOINT}?{params}&page={page}&number={SEARCH_PAGE_SIZE}"
        ))?;
        let rows = array(&data["data"])?;
        if rows.len() > SEARCH_PAGE_SIZE {
            return Err(LIMIT.into());
        }
        requests += 1;
        let has_provider_next = rows.len() == SEARCH_PAGE_SIZE;
        let mut page_seen = BTreeSet::new();
        let mut exact_match = false;
        for row in rows {
            if !accessible(row) {
                continue;
            }
            let key = path(required(&row["url"])?)?;
            let title = required(&row["name"])?;
            if !page_seen.insert(key.clone()) {
                return Err(BAD.into());
            }
            if !seen.insert(key.clone()) {
                continue;
            }
            if title.to_lowercase().contains(&needle) {
                exact_match |= title.trim().eq_ignore_ascii_case(query.trim());
                if !paged_search || (matched >= offset && books.len() < SEARCH_PAGE_SIZE) {
                    books.push(book(&key, title, row["avatar"].as_str())?);
                }
                matched += 1;
            }
        }
        if !has_provider_next || !paged_search {
            has_next_page = has_provider_next;
            break;
        }
        if books.len() >= SEARCH_PAGE_SIZE || (n == 1 && exact_match) {
            has_next_page = true;
            break;
        }
        if requests == SEARCH_PAGE_BUDGET {
            if books.is_empty() {
                return Err(LIMIT.into());
            }
            has_next_page = true;
            break;
        }
        page = page.checked_add(1).ok_or(LIMIT)?;
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn project_data(doc: &Node, work: &str) -> ResultOf<Option<Value>> {
    let mut project = None;
    for node in doc.select("script:not([src])")? {
        let script = node.text();
        // The public page places the project JSON on a separate line
        // alongside other bindings. Decode exactly one named assignment.
        let mut lines = script.lines().map(str::trim).filter(|line| {
            line.strip_prefix("window.project")
                .is_some_and(|s| s.trim_start().starts_with('='))
        });
        let Some(line) = lines.next() else {
            continue;
        };
        if project.is_some() || lines.next().is_some() {
            return Err(BAD.into());
        }
        let assignment = if script.trim().starts_with("window.project") && !line.ends_with(';') {
            script.trim()
        } else if script.contains('`') || script.contains("/*") {
            return Err(BAD.into());
        } else {
            line
        };
        project = Some(embedded::assigned(assignment, "window.project").map_err(|_| BAD)?);
    }
    let Some(data) = project else {
        return Ok(None);
    };
    if !accessible(&data) {
        return Err(DENIED.into());
    }
    if let Some(public) = data.get("url")
        && path(public.as_str().ok_or(DENIED)?)? != work
    {
        return Err(DENIED.into());
    }
    Ok(Some(data))
}

pub fn details(work: &str) -> ResultOf<BookDetails> {
    validate(work)?;
    let url = format!("{SITE}/{work}");
    let doc = document(&url)?;
    let data = project_data(&doc, work)?.ok_or(BAD)?;
    let mut genres = vec![];
    if let Some(rows) = data.get("genres") {
        for row in array(rows)? {
            genres.push(required(&row["name"])?.to_owned());
        }
    }
    let mut creators = vec![];
    for selector in ["[title=Auteur]", "[title=créateur]"] {
        if let Some(value) = field(&doc, selector)?
            && !creators.contains(&value)
        {
            creators.push(value);
        }
    }
    Ok(BookDetails {
        key: url,
        title: required(&data["name"])?.into(),
        author: (!creators.is_empty()).then(|| creators.join(", ")),
        cover_url: cover(data.get("avatar").and_then(Value::as_str)),
        description: data["description"].as_str().map(str::to_owned),
        genres,
        status: match data["project_status_id"].as_u64() {
            Some(0) => Some("Ongoing".into()),
            Some(1) => Some("Completed".into()),
            Some(2) => Some("Hiatus".into()),
            _ => None,
        },
    })
}

fn page_number(route: &str) -> ResultOf<u64> {
    // A chapter ID is not a page ID. Never guess by removing arbitrary text.
    let end = route
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .ok_or(DENIED)?;
    let raw = end.strip_prefix("p.").unwrap_or(end);
    decimal(raw)?
        .parse()
        .ok()
        .filter(|&id| id > 0)
        .ok_or_else(|| DENIED.into())
}

fn chapter_route(route: &str) -> bool {
    route
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .is_some_and(|s| s.starts_with("c."))
}

pub fn chapters(work: &str, n: u32) -> ResultOf<ChapterPage> {
    validate(work)?;
    let doc = document(&format!("{SITE}/{work}"))?;
    // Some panels have only template rows. If a project binding is
    // supplied, check the same identity and restrictions as details.
    project_data(&doc, work)?;
    let mut chapters = vec![];
    let mut unique = BTreeSet::new();
    // HTML templates own a separate document fragment. A selector starting
    // outside that fragment cannot see its descendants. Enter only templates
    // from the chapter panel, preserving their position among regular rows.
    let mut links = vec![];
    for row in doc.select("div.mt-7 div a[href]:not(:has(img)), div.mt-7 template")? {
        if row.attr("href").is_some() {
            links.push(row);
        } else {
            links.extend(row.select("a[href*='/reader/']:not(:has(img))")?);
        }
        if links.len() > 1024 {
            return Err(LIMIT.into());
        }
    }
    for node in links {
        let id = path(&node.attr("href").ok_or(BAD)?)?;
        if !id.starts_with("reader/") {
            return Err(DENIED.into());
        }
        if !unique.insert(id.clone()) {
            return Err(BAD.into());
        }
        let serial = chapter_route(&id);
        if serial {
            let tail = id.trim_end_matches('/').rsplit('/').next().ok_or(DENIED)?;
            decimal(tail.strip_prefix("c.").ok_or(DENIED)?)?;
        } else {
            if !chapters.is_empty() {
                return Err(BAD.into());
            }
            page_number(&id)?;
        }
        let date = field(&node, "div > span")?;
        let mut label = field(&node, r".group-hover\:text-secondary")?
            .unwrap_or_else(|| node.text().trim().to_owned());
        if let Some(date) = date {
            label = label
                .split(&date)
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
        }
        let i = chapters.len();
        if label.is_empty() {
            label = (i + 1).to_string();
        }
        chapters.push(chapter(work, &id, &label, Some(i as f32))?);
        if !serial {
            break;
        }
    }
    if chapters.is_empty() {
        return Err(BAD.into());
    }
    if chapters.len() > 1024 || !(1..=4).contains(&n) {
        return Err(LIMIT.into());
    }
    let start = (n - 1) as usize * 256;
    Ok(ChapterPage {
        has_next_page: chapters.len() > start + 256,
        chapters: chapters.into_iter().skip(start).take(256).collect(),
    })
}

fn first_page(route: &str) -> ResultOf<u64> {
    if !chapter_route(route) {
        return page_number(route);
    }
    let mut request = HostHttpRequest::get(format!("{SITE}/{route}"));
    request.use_cookies = false;
    request.allow_redirects = false;
    let response = http::request(&request)?;
    if response.final_url != request.url {
        return Err(DENIED.into());
    }
    match response.status {
        301 | 302 | 303 | 307 | 308 => {}
        401 | 403 => return Err(DENIED.into()),
        404 | 410 => return Err("source.removed".into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err(BAD.into()),
    }
    let mut locations = response
        .headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case("Location"));
    let raw = locations.next().ok_or(BAD)?.1.as_str();
    if locations.next().is_some() {
        return Err(DENIED.into());
    }
    let parent = route.rsplit_once('/').map_or("", |v| v.0);
    let location = if raw.starts_with('/') || raw.starts_with("https://") {
        path(raw)?
    } else {
        if raw.contains(':') || raw.starts_with('.') {
            return Err(DENIED.into());
        }
        path(&format!("/{parent}/{raw}"))?
    };
    if chapter_route(&location) || location.rsplit_once('/').map_or("", |v| v.0) != parent {
        return Err(DENIED.into());
    }
    page_number(&location)
}

pub fn images(_work: &str, chapter: &str) -> ResultOf<Images> {
    // The shared reader revalidated this chapter against the selected work.
    validate(chapter)?;
    let id = first_page(chapter)?;
    let result = xhr_json(&format!(
        "{SITE}/api/reader/listPages?first_page={id}&grouped_by_category=true"
    ))?;
    let groups = result.as_object().ok_or(BAD)?;
    if groups.len() > 512 {
        return Err(LIMIT.into());
    }
    let mut selected = None;
    for group in groups.values() {
        let pages = array(group)?;
        if pages.iter().any(|row| row["id"].as_u64() == Some(id))
            && selected.replace(pages).is_some()
        {
            return Err(BAD.into());
        }
    }
    let mut seen = BTreeSet::new();
    let mut images = vec![];
    for row in selected.ok_or(DENIED)? {
        if !accessible(row) {
            return Err(DENIED.into());
        }
        let page = row["id"].as_u64().ok_or(BAD)?;
        if page == 0 || !seen.insert(page) {
            return Err(BAD.into());
        }
        let raw = required(&row["url"])?;
        if raw.contains(['?', '#']) {
            return Err(DENIED.into());
        }
        // The public source requests the full-size variant. Unknown media
        // origins need explicit review. Never grant a host from the response.
        let route = local_path(raw)?;
        images.push(format!("{SITE}/{route}?size=full"));
    }
    Ok(Images::Direct(images))
}
