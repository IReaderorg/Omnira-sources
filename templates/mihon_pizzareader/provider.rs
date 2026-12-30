//! Keiyoushi PizzaReader.kt & PizzaReaderDto.kt (Apache-2.0).
use crate::{FORCE_HTTPS, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 512
        || path.split('/').any(|p| {
            p.is_empty()
                || matches!(p, "." | "..")
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn route(row: &Value) -> ResultOf<&str> {
    let path = required(&row["url"])?.strip_prefix('/').ok_or(DENIED)?;
    validate(path)?;
    Ok(path)
}

fn asset(url: &str) -> ResultOf<String> {
    let url = url.trim();
    if FORCE_HTTPS && let Some(rest) = url.strip_prefix("http://") {
        return image(SITE, &format!("https://{rest}"));
    }
    if url.starts_with("./") || url.starts_with("../") {
        let resolved = omnira_source_sdk::host::utilities::join(&format!("{SITE}/"), url)?;
        if origin(&resolved)? != SITE {
            return Err(DENIED.into());
        }
        return Ok(resolved);
    }
    image(SITE, url)
}

fn card(path: &str, row: &Value) -> ResultOf<BookItem> {
    let thumb = row["thumbnail"].as_str().and_then(|s| asset(s).ok());
    book(path, required(&row["title"])?, thumb.as_deref())
}

pub fn catalog(mode: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if page == 1 {
        let path = if mode == "search" && !q.is_empty() {
            format!("search/{}", encode_query_component(q))
        } else {
            "comics".into()
        };
        let result = json(&format!("{SITE}/api/{path}"))?;
        let mut comics = array(&result["comics"])?.iter().collect::<Vec<_>>();
        if mode == "latest" {
            comics.retain(|row| !row["last_chapter"].is_null());
            comics.sort_by(|a, b| {
                b["last_chapter"]["published_on"]
                    .as_str()
                    .cmp(&a["last_chapter"]["published_on"].as_str())
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        for row in comics {
            let path = route(row)?;
            if !seen.insert(path) {
                continue;
            }
            books.push(card(path, row)?);
            if mode == "latest" && books.len() == 10 {
                break;
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn comic(path: &str) -> ResultOf<Value> {
    // Only fetch a work route that the catalog actually published.
    let list = json(&format!("{SITE}/api/comics"))?;
    if !array(&list["comics"])?
        .iter()
        .any(|c| route(c).ok() == Some(path))
    {
        return Err(DENIED.into());
    }
    let mut data = json(&format!("{SITE}/api/{path}"))?;
    if route(&data["comic"])? != path {
        return Err(DENIED.into());
    }
    Ok(data["comic"].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = comic(path)?;
    let item = card(path, &row)?;
    let genres = row["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["name"].as_str().map(str::to_owned))
        .collect();
    let status = row["status"].as_str().and_then(|s| match s.get(..7)? {
        "In cors" | "On goin" => Some("Ongoing".into()),
        "Complet" | "Conclus" | "Conclud" => Some("Completed".into()),
        "Licenzi" | "License" => Some("Licensed".into()),
        _ => None,
    });
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: row["author"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        status,
        genres,
    })
}

pub fn chapters(path: &str, page: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut publication = Publication::default();
    if page == 1 {
        let series = comic(path)?;
        // The same response supplies the work and its chapter list. Retain
        // the title and team names on both the index and a selected chapter.
        publication.title = series["title"]
            .as_str()
            .map(str::trim)
            .filter(|title| !title.is_empty() && title.len() <= 512)
            .map(str::to_owned);
        for row in array(&series["chapters"])? {
            let num = row["chapter"].as_u64().map(|v| {
                let sub = row["subchapter"].as_u64().unwrap_or(0);
                v as f32 + format!("0.{sub}").parse::<f32>().unwrap_or_default()
            });
            let teams = row["teams"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t["name"].as_str().map(str::trim))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            let mut title = required(&row["full_title"])?.to_owned();
            if !teams.is_empty() {
                title.push_str(&format!(" [{teams}]"));
            }
            dates.push(row["published_on"].as_str().unwrap_or_default().to_owned());
            let item = chapter(path, route(row)?, &title, num)?;
            publication.credit(&item, Some(&teams));
            chapters.push(item);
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
    validate(id)?;
    let result = json(&format!("{SITE}/api/{id}"))?;
    let row = &result["chapter"];
    if row["url"].as_str().is_some_and(|u| !u.is_empty()) && route(row)? != id {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&row["pages"])? {
        urls.push(asset(required(page)?)?);
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}
