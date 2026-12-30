//! NatsuId.kt, Dto.kt, Filter.kt and Kiryuu.kt (Keiyoushi, Apache-2.0).
//! Public search form and visible chapter links only. No hidden page requests.
use crate::{FIRST_PAGE_OVERRIDE, SITE, reader::*};
use omnira_source_sdk::{
    host::http, simple::encode_query_component as encode, templates::catalog::Select,
};

const AJAX: &str = "/wp-admin/admin-ajax.php";
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Popular", "popular"),
        ("Rating", "rating"),
        ("Updated", "updated"),
        ("Bookmarked", "bookmarked"),
        ("Title", "title"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("All", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Cancelled", "cancelled"),
        ("On Hiatus", "on-hiatus"),
        ("Unknown", "unknown"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), TYPE.definition(), STATUS.definition()]
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")?;
    if path.ends_with('/') {
        return Err(DENIED.into());
    }
    Ok(())
}

fn selected(filter: &Select<'_>, filters: &[FilterValue]) -> ResultOf<String> {
    Ok(match filter.selected(filters)? {
        Some(s) if !s.is_empty() => format!("[\"{s}\"]"),
        _ => "[]".into(),
    })
}

fn search_form(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<Node> {
    const BOUNDARY: &str = "OmniraSearchForm";
    if q.chars().any(char::is_control) || q.contains(BOUNDARY) {
        return Err(DENIED.into());
    }
    let order = SORT.selected(filters)?.unwrap_or(if mode == "latest" {
        "updated"
    } else {
        "popular"
    });
    let kind = selected(&TYPE, filters)?;
    let status = selected(&STATUS, filters)?;
    // Keep the public nonce local to this one submission. Never log or retain it.
    let form = xhr_document(&format!("{SITE}{AJAX}?type=search_form&action=get_nonce"))?;
    let value = attr(&form, "input[name=search_nonce]", "value")?
        .filter(|v| {
            v.len() <= 128
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or(DENIED)?;
    let page = n.to_string();
    let mut body = String::new();
    for (key, text) in [
        ("nonce", value.as_str()),
        ("inclusion", "OR"),
        ("exclusion", "OR"),
        ("page", &page),
        ("genre", "[]"),
        ("genre_exclude", "[]"),
        ("author", "[]"),
        ("artist", "[]"),
        ("project", "0"),
        ("type", &kind),
        ("status", &status),
        ("order", "desc"),
        ("orderby", order),
        ("query", q),
    ] {
        body.push_str(&format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{text}\r\n"
        ));
    }
    body.push_str(&format!("--{BOUNDARY}--\r\n"));
    let mut req = HostHttpRequest::post(format!("{SITE}{AJAX}?action=advanced_search"), body);
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers.insert(
        "Content-Type".into(),
        format!("multipart/form-data; boundary={BOUNDARY}"),
    );
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    let res = http::request(&req)?;
    if res.final_url != req.url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() > 2 * 1024 * 1024 => Err(LIMIT.into()),
        200 if matches!(res.body.trim(), "-1" | "0" | "") => Err(DENIED.into()),
        200 => Node::parse(&res.body),
        401 | 403 => Err(DENIED.into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn terms<'a>(row: &'a Value, taxonomy: &str) -> ResultOf<Vec<&'a str>> {
    let mut names = vec![];
    for group in array(&row["_embedded"]["wp:term"])? {
        for term in array(group)? {
            if term["taxonomy"] == taxonomy {
                names.push(required(&term["name"])?)
            }
        }
    }
    Ok(names)
}

fn allowed(row: &Value) -> ResultOf<bool> {
    Ok(!terms(row, "type")?.contains(&"Novel")
        && row["content"]["protected"] != true
        && row.get("status").is_none_or(|s| s == "publish"))
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("manga/{}", required(&row["slug"])?);
    validate(&path)?;
    let title = required(&row["title"]["rendered"])?;
    let cover = row["_embedded"]["wp:featuredmedia"][0]["source_url"]
        .as_str()
        .or_else(|| row["yoast_head_json"]["og_image"][0]["url"].as_str());
    let mut item = book(&path, &Node::parse(title)?.text(), cover)?;
    let authors = terms(row, "series-author")?;
    if !authors.is_empty() {
        item.author = Some(authors.join(", "))
    }
    Ok(item)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        let path = path.trim_end_matches('/');
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let doc = search_form(mode, q, n, filters)?;
    let mut slugs = vec![];
    let mut params = vec![];
    for link in doc.select("div > a[href*='/manga/']")? {
        if link.select_first("a > img")?.is_none() {
            continue;
        }
        let raw = href(&link)?;
        let path = raw.trim_end_matches('/');
        validate(path)?;
        let slug = path.strip_prefix("manga/").ok_or(BAD)?;
        if slugs.iter().any(|v| v == slug) {
            continue;
        }
        if slugs.len() >= 99 {
            return Err(LIMIT.into());
        }
        params.push(format!("slug%5B%5D={}", encode(slug)));
        slugs.push(slug.to_owned());
    }
    let mut books = vec![];
    if !slugs.is_empty() {
        let query = params.join("&");
        let data = xhr_json(&format!(
            "{SITE}/wp-json/wp/v2/manga?{query}&per_page={}&_embed",
            slugs.len() + 1
        ))?;
        let mut rows = std::collections::BTreeMap::new();
        for row in array(&data)? {
            let slug = required(&row["slug"])?;
            if rows.insert(slug, row).is_some() {
                return Err(BAD.into());
            }
        }
        for slug in slugs {
            if let Some(row) = rows.get(slug.as_str())
                && allowed(row)?
            {
                books.push(card(row)?)
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: !params.is_empty() && doc.select_first("button svg")?.is_some(),
    })
}

fn lookup(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    let mut result = xhr_json(&format!(
        "{SITE}/wp-json/wp/v2/manga?slug%5B%5D={}&_embed",
        encode(slug)
    ))?;
    let [row] = array(&result)? else {
        return Err(DENIED.into());
    };
    if row["slug"] != slug {
        return Err(DENIED.into());
    }
    if !allowed(row)? {
        return Err(UNSUPPORTED.into());
    }
    Ok(result[0].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = lookup(path)?;
    let item = card(&row)?;
    let description = row["content"]["rendered"]
        .as_str()
        .filter(|v| !v.is_empty())
        .map(|s| Node::parse(s).map(|doc| doc.text().trim().to_owned()))
        .transpose()?;
    let genres = terms(&row, "genre")?
        .into_iter()
        .chain(terms(&row, "type")?)
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        genres,
        status: terms(&row, "status")?.first().map(|v| (*v).to_owned()),
        description,
    })
}

// Kiryuu explicitly publishes page one. For its siblings only follow the
// first page actually advertised on the public series, never a guessed offset.
fn chapter_url(path: &str, row: &Value) -> ResultOf<String> {
    let manga_id = row["id"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or(BAD)?
        .to_string();
    if FIRST_PAGE_OVERRIDE {
        return Ok(format!(
            "{SITE}{AJAX}?manga_id={manga_id}&page=1&action=chapter_list"
        ));
    }
    let doc = document(&format!("{SITE}/{path}/"))?;
    check_access(&doc)?;
    let raw = attr(&doc, "#gallery-list", "hx-get")?.ok_or(UNSUPPORTED)?;
    let relative = raw.strip_prefix(SITE).unwrap_or(&raw);
    let params = relative
        .strip_prefix(AJAX)
        .and_then(|v| v.strip_prefix('?'))
        .ok_or(DENIED)?;
    let (mut id, mut action, mut page) = (false, false, false);
    for pair in params.split('&') {
        match pair.split_once('=') {
            Some(("manga_id", v)) if !id && v == manga_id => id = true,
            Some(("action", "chapter_list")) if !action => action = true,
            Some(("page", "1")) if !page => page = true,
            _ => return Err(DENIED.into()),
        }
    }
    if !id || !action {
        return Err(DENIED.into());
    }
    Ok(format!("{SITE}{relative}"))
}

fn check_access(doc: &Node) -> ResultOf<()> {
    if doc
        .select_first(
            "form[action*='wp-login'], .post-password-form, .content-warning, #interstitial",
        )?
        .is_some()
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut publication = Publication::default();
    if n == 1 {
        let row = lookup(path)?;
        publication.title = Some(card(&row)?.title);
        let doc = xhr_document(&chapter_url(path, &row)?)?;
        check_access(&doc)?;
        let hidden = doc
            .select("[hidden] a, .locked a, .hidden a, [aria-hidden=true] a")?
            .into_iter()
            .filter_map(|a| a.attr("href"))
            .collect::<std::collections::BTreeSet<_>>();
        for link in doc.select(
            "div a[href]:not([hidden]):not(.locked):not(.hidden):not([aria-disabled=true])",
        )? {
            if link.attr("href").is_some_and(|v| hidden.contains(&v)) {
                continue;
            }
            let Some(time) = link.select_first("time")? else {
                continue;
            };
            let id = href(&link)?;
            if link.attr("href").is_some_and(|v| v.contains('?')) {
                return Err(DENIED.into());
            }
            let title = field(&link, "span")?.ok_or(BAD)?;
            dates.push(time.attr("datetime").unwrap_or_default());
            chapters.push(chapter(path, &id, &title, None)?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    if local_path(id)? != id {
        return Err(DENIED.into());
    }
    let url = format!("{SITE}/{id}");
    let (directory, _) = url.rsplit_once('/').ok_or(BAD)?;
    let doc = document(&url)?;
    check_access(&doc)?;
    let restricted = concat!(
        ".locked section[data-image-data], .hidden section[data-image-data], ",
        "[hidden] section[data-image-data], section[data-image-data].locked, ",
        "section[data-image-data].hidden"
    );
    if doc.select_first(restricted)?.is_some() {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for img in doc.select(
        "section[data-image-data]:not([hidden]):not(.locked) img:not([hidden]):not(.hidden)",
    )? {
        let src = img.attr("src").ok_or(BAD)?;
        urls.push(image(directory, &src)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
