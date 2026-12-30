// SPDX-License-Identifier: Apache-2.0
//! Nicovideo Seiga's public rankings and free, unencrypted delivery service.
//! No mobile-client identity, login probe, paid CDN or image rewriting.
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

const API: &str = "https://api.nicomanga.jp/api/v1/app/manga";
const FREE: &str = "https://deliver.cdn.nicomanga.jp";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn id(v: &Value) -> ResultOf<String> {
    v["id"]
        .as_u64()
        .filter(|n| *n > 0 && *n <= i32::MAX as u64)
        .map(|n| n.to_string())
        .ok_or_else(|| BAD.into())
}

fn comic(path: &str) -> ResultOf<&str> {
    let n = decimal(path.strip_prefix("comic/").ok_or(DENIED)?)?;
    if n.starts_with('0') || n.parse::<i32>().is_err() {
        return Err(DENIED.into());
    }
    Ok(n)
}

pub fn validate(path: &str) -> ResultOf<()> {
    comic(path).map(|_| ())
}

fn result(data: &Value) -> ResultOf<&[Value]> {
    let rows = &data["data"]["result"];
    if rows.is_object() {
        Ok(std::slice::from_ref(rows))
    } else {
        array(rows)
    }
}

fn more(data: &Value) -> bool {
    data["data"]["extra"]["has_next"] == true
}

fn entry(row: &Value, ranking: bool) -> ResultOf<BookItem> {
    let (info, image_field, author_field) = if ranking {
        (row, "thumbnail_url", "author")
    } else {
        (&row["meta"], "square_image_url", "display_author_name")
    };
    let mut entry = book(
        &format!("comic/{}", id(row)?),
        required(&info["title"])?,
        info[image_field].as_str(),
    )?;
    entry.author = info[author_field]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Ok(entry)
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "popular" {
        if n > 5 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let value = json(&format!(
            "{SITE}/manga/ajax/ranking?span=total&category=all&page={n}"
        ))?;
        return Ok(BookPage {
            books: array(&value)?
                .iter()
                .map(|row| entry(row, true))
                .collect::<ResultOf<_>>()?,
            has_next_page: n < 5,
        });
    }
    let value = json(&format!(
        "{API}/contents?mode=keyword&sort=score&q={}&limit=20&offset={}",
        encode(q),
        (n - 1) * 20
    ))?;
    Ok(BookPage {
        books: result(&value)?
            .iter()
            .map(|row| entry(row, false))
            .collect::<ResultOf<_>>()?,
        has_next_page: more(&value),
    })
}

fn lookup(path: &str) -> ResultOf<Value> {
    let selected = comic(path)?;
    let value = json(&format!("{API}/contents/{selected}"))?;
    let [row] = result(&value)? else {
        return Err(BAD.into());
    };
    if id(row)? != selected {
        return Err(BAD.into());
    }
    Ok(row.clone())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = lookup(path)?;
    let item = entry(&row, false)?;
    let meta = &row["meta"];
    let description = meta["description"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| Node::parse(s).map(|n| n.text().trim().to_owned()))
        .transpose()?;
    let status = match meta["serial_status"].as_str() {
        Some("serial") => Some("Ongoing".into()),
        Some("concluded") => Some("Completed".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        description,
        status,
        genres: vec![],
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let title = lookup(path)?;
    let name = required(&title["meta"]["title"])?;
    let data = json(&format!("{API}/contents/{}/episodes", comic(path)?))?;
    if more(&data) {
        return Err(LIMIT.into());
    }
    let mut rows = vec![];
    for row in result(&data)? {
        let sale = required(&row["own_status"]["sell_status"])?;
        if matches!(sale, "publication_finished" | "selling" | "pre_selling") {
            continue;
        }
        let meta = &row["meta"];
        let n = i32::try_from(meta["number"].as_i64().ok_or(BAD)?).map_err(|_| BAD)?;
        let mut item = chapter(path, &id(row)?, required(&meta["title"])?, Some(n as f32))?;
        if let Some(s) = meta["created_at"].as_i64().filter(|s| *s > 0) {
            item.date_upload = Some(s.checked_mul(1000).ok_or(BAD)?);
        }
        rows.push((n, item));
    }
    if rows.is_empty() {
        return Err(DENIED.into());
    }
    rows.sort_by_key(|(n, _)| *n);
    page.chapters = rows.into_iter().map(|(_, item)| item).collect();
    Ok(Index {
        page,
        publication: Publication::titled(name),
    })
}

pub fn images(_: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let data = json(&format!(
        "{API}/episodes/{}/frames?enable_webp=true",
        decimal(id)?
    ))?;
    let frames = result(&data)?;
    if more(&data) || frames.len() > 1024 {
        return Err(LIMIT.into());
    }
    if frames.is_empty() {
        return Err(DENIED.into());
    }
    let mut urls = Vec::with_capacity(frames.len());
    for frame in frames {
        let url = required(&frame["meta"]["source_url"])?;
        // The publisher's delivery CDN is the decisive free-page check.
        // A protected frame invalidates the whole response, even after a free one.
        if origin(url)? != FREE {
            return Err(DENIED.into());
        }
        urls.push(url.to_owned());
    }
    Ok(Images::Direct(urls))
}
