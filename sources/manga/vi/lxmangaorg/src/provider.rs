//! Keiyoushi LxMangaOrg.kt. The same-site chapter form is submitted once
//! using its public page value, without session state or redirects.
use crate::{SITE, reader::*};
use omnira_source_sdk::{
    host::http, simple::encode_query_component as encode, templates::catalog::Select,
};

const CLASS: Select<'static> = Select {
    id: "class",
    label: "Danh mục",
    options: &[
        ("Mới cập nhật", "moi-cap-nhat"),
        ("Truyện tranh hot", "truyen-tranh-hot"),
        ("Đã hoàn thành", "da-hoan-thanh"),
    ],
};
pub fn filters() -> Vec<FilterDef> {
    vec![CLASS.definition()]
}
fn slug(path: &str) -> ResultOf<&str> {
    work_path(path, "")?;
    path.strip_suffix(".html")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DENIED.into())
}
pub fn validate(path: &str) -> ResultOf<()> {
    slug(path).map(|_| ())
}

fn public(route: &str) -> ResultOf<Node> {
    let doc = document(&format!("{SITE}/{route}"))?;
    if doc.select_first("form[action*='wp-login'], .post-password-form, .content-warning, .age-gate, .access-denied")?.is_some(){return Err(DENIED.into())}
    Ok(doc)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let raw = local_path(q)?;
        let path = if let Some((series, part)) = raw.split_once('/') {
            slug(part)?;
            format!("{series}.html")
        } else {
            raw
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut route = if q.is_empty() {
        CLASS
            .selected(filters)?
            .unwrap_or(if mode == "popular" {
                "truyen-tranh-hot"
            } else {
                "moi-cap-nhat"
            })
            .to_owned()
    } else {
        String::new()
    };
    if n > 1 {
        route = format!("{route}/page/{n}").trim_start_matches('/').into()
    }
    if !q.is_empty() {
        route.push_str(&format!("?s={}", encode(q)))
    }
    let doc = public(&route)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut covers = std::collections::BTreeMap::new();
    for card in doc.select("div.card")? {
        if let Some(link) = card.select_first("a.comic-link[href$='.html']")?
            && let Some(img) = card.select_first("a.comic-tmb img.card-img-top")?
        {
            covers.insert(
                href(&link)?,
                img.attr("data-src")
                    .filter(|s| !s.is_empty())
                    .or_else(|| img.attr("src")),
            );
        }
    }
    for link in doc.select("a.comic-link[href$='.html']")? {
        let path = href(&link)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(
                &path,
                &link.text(),
                covers.remove(&path).flatten().as_deref(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(&format!("a.page-link[data-page='{}']", n + 1))?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = public(path)?;
    let mut genres = vec![];
    let mut authors = vec![];
    for row in doc.select("div.comic-details__item")? {
        let label = field(&row, ".comic-details__label")?;
        for link in row.select(".comic-details__item_links a")? {
            let name = link.text();
            match label.as_deref() {
                Some("Tác giả") => authors.push(name),
                Some("Danh mục" | "Thể loại" | "Quốc gia") if !genres.contains(&name) => {
                    genres.push(name)
                }
                _ => {}
            }
        }
    }
    let labels = doc
        .select("h5")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let status = if labels.contains("đã hoàn thành") {
        Some("Completed".into())
    } else if labels.contains("đang tiến hành") {
        Some("Ongoing".into())
    } else {
        None
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1.comic-title")?.ok_or(BAD)?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(attr(&doc, "img.img-thumbnail[alt]", "src")?.as_deref()),
        genres,
        status,
        description: None,
    })
}

fn post_id(doc: &Node) -> ResultOf<String> {
    if let Some(value) = attr(doc, "meta[name=post-id]", "content")? {
        return Ok(decimal(&value)?.to_owned());
    }
    for script in doc.select("script")? {
        let body = script.outer_html();
        let Some((_, tail)) = body.split_once("post_id") else {
            continue;
        };
        let Some(value) = tail
            .trim_start_matches(['\'', '"'])
            .trim_start()
            .strip_prefix(':')
        else {
            continue;
        };
        let value = value.trim_start();
        if let Some(quote @ ('\'' | '"')) = value.chars().next()
            && let Some((number, _)) = value[1..].split_once(quote)
        {
            return Ok(decimal(number)?.to_owned());
        }
    }
    Err(BAD.into())
}

fn index(path: &str, doc: &Node) -> ResultOf<Value> {
    let nonce = attr(doc, "#chapters_list_nonce", "value")?
        .filter(|v| {
            v.len() <= 128
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or(DENIED)?;
    let id = post_id(doc)?;
    let mut req = HostHttpRequest::post(
        format!("{SITE}/wp-admin/admin-ajax.php"),
        format!(
            "action=baka_ajax&type=get_chapters_list&id={id}&chap=0&chapters_list_nonce={nonce}"
        ),
    );
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Referer".into(), format!("{SITE}/{path}"));
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let res = http::request(&req)?;
    if res.final_url != req.url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() > 2 * 1024 * 1024 => Err(LIMIT.into()),
        200 => serde_json::from_str(&res.body).map_err(|_| BAD.into()),
        401 | 403 => Err(DENIED.into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut publication = Publication::default();
    if n == 1 {
        let doc = public(path)?;
        publication.title = Some(field(&doc, "h1.comic-title")?.ok_or(BAD)?);
        let data = index(path, &doc)?;
        if data["success"] == false {
            return Err(DENIED.into());
        }
        for item in array(&data["data"]["chapters"])? {
            let raw = required(&item["link"])?;
            if raw.contains('?') {
                return Err(DENIED.into());
            }
            let id = local_path(raw)?;
            let (parent, file) = id.split_once('/').ok_or(DENIED)?;
            if parent != slug(path)? {
                return Err(DENIED.into());
            }
            slug(file)?;
            chapters.push(chapter(path, &id, required(&item["title"])?, None)?);
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = public(id)?;
    let mut urls = vec![];
    let base = format!("{SITE}/{}", slug(path)?);
    for img in doc.select("img[alt^='Trang truyện']")? {
        urls.push(image(&base, &img.attr("src").ok_or(BAD)?)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
