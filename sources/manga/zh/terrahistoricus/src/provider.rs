use crate::{SITE, reader::*};

const TOPICS: [&str; 2] = ["terra-historicus", "talos-ii-historicus"];

pub fn filters() -> Vec<FilterDef> {
    Vec::new()
}

fn cid(id: &str) -> ResultOf<&str> {
    if id.is_empty()
        || id.len() > 96
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    cid(path.strip_prefix("comic/").ok_or(DENIED)?)?;
    Ok(())
}

fn authors(row: &Value) -> Option<String> {
    let names = row["authors"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    (!names.is_empty()).then(|| names.join("、"))
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(topic) = TOPICS.get(n as usize - 1) {
        let (route, id, src) = if mode == "latest" {
            ("recentUpdate", "comicCid", "coverUrl")
        } else {
            ("comic", "cid", "cover")
        };
        let response = xhr_json(&format!("{SITE}/api/{route}?topicKey={topic}"))?;
        for row in array(&response["data"])? {
            let title = required(&row["title"])?;
            if title.contains(q) {
                let path = format!("comic/{}", cid(required(&row[id])?)?);
                let mut item = book(&path, title, row[src].as_str())?;
                item.author = authors(row);
                books.push(item);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: n == 1,
    })
}

fn comic(path: &str) -> ResultOf<Value> {
    let mut result = xhr_json(&format!("{SITE}/api/{path}"))?;
    if format!("comic/{}", required(&result["data"]["cid"])?) != path {
        return Err(DENIED.into());
    }
    Ok(result["data"].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = comic(path)?;
    let mut genres = match row["type"].as_i64() {
        Some(2) => vec!["相簿".into()],
        Some(3) => vec!["四格".into()],
        _ => Vec::new(),
    };
    if let Some(words) = row["keywords"].as_array() {
        genres.extend(
            words
                .iter()
                .filter_map(Value::as_str)
                .flat_map(|w| w.split('，'))
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_owned),
        );
    }
    let subtitle = row["subtitle"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| format!("「{s}」\n"))
        .unwrap_or_default();
    let text = format!(
        "{subtitle}{}",
        row["introduction"].as_str().unwrap_or_default()
    );
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: authors(&row),
        cover_url: cover(row["cover"].as_str()),
        description: (!text.is_empty()).then_some(text),
        status: None,
        genres,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let row = comic(path)?;
        publication = Publication::titled(required(&row["title"])?);
        for ep in array(&row["episodes"])? {
            let prefix = match ep["type"].as_u64() {
                Some(1) => ep["shortTitle"].as_str().unwrap_or_default(),
                Some(2) => "番外",
                Some(3) => "贺图",
                Some(4) => "公告",
                _ => "",
            };
            let title = format!("{prefix} {}", required(&ep["title"])?);
            let mut entry = chapter(path, cid(required(&ep["cid"])?)?, &title, None)?;
            if chapters.is_empty() {
                entry.date_upload = row["updateTime"]
                    .as_i64()
                    .filter(|&t| t > 0)
                    .and_then(|t| t.checked_mul(1000));
            }
            chapters.push(entry);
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
    let ep = xhr_json(&format!("{SITE}/api/{path}/episode/{}", cid(id)?))?;
    let parent = path.strip_prefix("comic/").ok_or(DENIED)?;
    if ep["data"]
        .get("cid")
        .is_some_and(|actual| !actual.is_null() && actual != id)
        || ep["data"]
            .get("comicCid")
            .is_some_and(|actual| actual != parent)
    {
        return Err(DENIED.into());
    }
    Ok(Images::Deferred(
        array(&ep["data"]["pageInfos"])?.len(),
        asset,
    ))
}

fn asset(path: &str, id: &str, n: usize) -> ResultOf<String> {
    let row = xhr_json(&format!("{SITE}/api/{path}/episode/{id}/page?pageNum={n}"))?;
    if row["data"]
        .get("pageNum")
        .is_some_and(|v| v.as_u64() != Some(n as u64))
    {
        return Err(DENIED.into());
    }
    Ok(required(&row["data"]["url"])?.into())
}
