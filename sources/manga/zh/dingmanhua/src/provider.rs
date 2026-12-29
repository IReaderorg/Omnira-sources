use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "category".into(),
            label: "分类".into(),
        },
        FilterDef::Text {
            id: "tag".into(),
            label: "标签".into(),
        },
    ]
}

fn comic(path: &str) -> ResultOf<&str> {
    decimal(
        path.strip_prefix("comic/")
            .and_then(|s| s.strip_suffix(".html"))
            .ok_or(DENIED)?,
    )
}

pub fn validate(path: &str) -> ResultOf<()> {
    comic(path).map(|_| ())
}

fn filtered(n: u32, filters: &[FilterValue]) -> ResultOf<String> {
    let mut route = format!("{SITE}/sort?");
    let mut menu = None;
    for key in ["category", "tag"] {
        let name = filter_text(filters, key);
        if name.is_empty() {
            continue;
        }
        if menu.is_none() {
            menu = Some(document(&format!("{SITE}/sort"))?);
        }
        let mut selected = None;
        for link in menu
            .as_ref()
            .ok_or(BAD)?
            .select(&format!("#{key}Options a"))?
        {
            let Some(target) = link.attr("href") else {
                continue;
            };
            let Some((_, args)) = target.split_once('?') else {
                continue;
            };
            let Some(value) = args
                .split('&')
                .find_map(|s| s.strip_prefix(&format!("{key}=")))
            else {
                continue;
            };
            if link.text().trim() == name || name == value {
                selected = Some(value.to_owned());
                break;
            }
        }
        route.push_str(&format!("{key}={}&", selected.ok_or(UNSUPPORTED)?));
    }
    Ok(format!("{route}page={n}"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let part = raw
            .strip_prefix("comic/")
            .or_else(|| raw.strip_prefix("chapter/"))
            .ok_or(DENIED)?;
        let id = decimal(part.split(['.', '-']).next().ok_or(BAD)?)?;
        return Ok(one_book(details(&format!("comic/{id}.html"))?));
    }
    let url = match mode {
        "popular" => format!("{SITE}/hot"),
        "latest" => format!("{SITE}/new?page={n}"),
        _ if !q.is_empty() => format!("{SITE}/search?query={}&page={n}", encode(q)),
        _ => filtered(n, filters)?,
    };
    let doc = document(&url)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    for row in
        doc.select(".manga-card, .update-item, .all-rank-winner, .all-rank-row, .rank-row")?
    {
        let path = href(&row.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            let img = row.select_first("img")?.ok_or(BAD)?;
            books.push(book(
                &path,
                &img.attr("alt").ok_or(BAD)?,
                img.attr("data-src").as_deref(),
            )?);
        }
    }
    let has_next_page = doc
        .select("a.pagination-btn[href]")?
        .iter()
        .any(|a| a.text().contains("下一页"));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    genres.extend(field(&doc, ".breadcrumb a[href*=category]")?);
    genres.extend(doc.select("#mangaTags .tag")?.iter().map(Node::text));
    Ok(BookDetails {
        key,
        title: field(&doc, "#mangaTitle")?.ok_or(BAD)?,
        author: field(&doc, "#mangaAuthor")?,
        cover_url: cover(attr(&doc, "#mangaCover", "src")?.as_deref()),
        genres,
        description: field(&doc, "#mangaDescription")?,
        status: field(&doc, ".meta-status span:not(.meta-label)")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let id = comic(path)?;
        let response = form_query(&format!("{SITE}/comic/{id}"), "")?;
        if !response["data"]["chapters"].is_null() {
            for entry in array(&response["data"]["chapters"])? {
                if entry["contentId"].as_u64().ok_or(BAD)?.to_string() != id {
                    return Err(DENIED.into());
                }
                let slug = format!("{id}-{}", entry["id"].as_u64().ok_or(BAD)?);
                chapters.push(chapter(
                    path,
                    &slug,
                    required(&entry["chapterName"])?,
                    None,
                )?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/chapter/{id}.html"))?;
    for script in doc.select("script")? {
        let raw = script.outer_html();
        let Some((_, rest)) = raw.split_once("var pasd = \"") else {
            continue;
        };
        let (base, _) = rest.split_once('"').ok_or(BAD)?;
        let (_, tail) = raw.split_once("var num").ok_or(BAD)?;
        let (total, _) = tail
            .trim_start()
            .strip_prefix("=eval(\"")
            .ok_or(BAD)?
            .split_once("\")")
            .ok_or(BAD)?;
        let count = decimal(total)?.parse::<usize>().map_err(|_| BAD)?;
        if !(1..=1024).contains(&count) || base.len() > 2048 {
            return Err(LIMIT.into());
        }
        let folder = base
            .split('/')
            .map(|part| part.split(':').map(encode).collect::<Vec<_>>().join(":"))
            .collect::<Vec<_>>()
            .join("/");
        origin(&folder)?;
        let urls = (1..=count).map(|i| format!("{folder}{i}.webp")).collect();
        return Ok(Images::Direct(urls));
    }
    Err(BAD.into())
}
