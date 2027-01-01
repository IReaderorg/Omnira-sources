//! Keiyoushi src/en/mlbblore, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use std::cell::RefCell;

#[derive(Default)]
pub struct Provider {
    listed_album: RefCell<Option<(String, Value)>>,
}

use omnira_source_sdk::host::http;
use serde_json::Value;

fn post(path: &str, form: &str) -> ResultOf<Value> {
    let url = format!("{}/lore/album/{path}", SITE.origins[1]);
    let mut req = HostHttpRequest::get(&url);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.method = "POST".into();
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    req.body = Some(format!("{form}&lang=en&token="));
    let response = http::request(&req)?;
    if response.final_url != url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => {
            let mut data: Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
            if data["data"].is_null() {
                return Err("source.removed".into());
            }
            Ok(data["data"].take())
        }
        200 => Err(LIMIT.into()),
        401 | 403 => Err(DENIED.into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn album(key: &str) -> ResultOf<Value> {
    let id = key.parse::<u32>().map_err(|_| DENIED)?;
    let data = post("detail", &format!("id={id}"))?;
    if data["id"] != id || data["comic_content"].as_array().is_none_or(Vec::is_empty) {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn item(data: &Value) -> ResultOf<BookItem> {
    let id = data["id"].as_u64().ok_or(INVALID)?;
    Ok(BookItem {
        key: id.to_string(),
        title: data["title"].as_str().ok_or(INVALID)?.into(),
        author: data["hero_name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from),
        cover_url: data["thumb"]
            .as_str()
            .and_then(|s| links::absolute(&SITE, "", s).ok()),
    })
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, listing: &str, _: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let sort = if listing == "latest" { 1 } else { 3 };
        let data = post(
            "list",
            &format!("type=3&sort={sort}&page={page}&page_size=5"),
        )?;
        let rows = data.as_array().ok_or(INVALID)?;
        let books = rows
            .iter()
            .filter(|v| v["type"] == 3)
            .map(item)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: rows.len() >= 5,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = album(key)?;
        let work = item(&data)?;
        Ok(BookDetails {
            key: work.key,
            title: work.title,
            author: work.author,
            cover_url: work.cover_url,
            description: data["share_content"].as_str().map(String::from),
            status: Some("Completed".into()),
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut listed = self.listed_album.borrow_mut();
        *listed = None;
        *listed = Some((key.into(), album(key)?));
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter 1".into(),
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if chapter_key(key, "1") != part {
            return Err(DENIED.into());
        }
        image_refs(&album(key)?)
    }

    fn listed_pages(
        &self,
        key: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let (_, data) = self
            .listed_album
            .borrow_mut()
            .take()
            .filter(|(work, _)| work == key && chapter.key == chapter_key(key, "1"))
            .ok_or(DENIED)?;
        Ok(image_refs(&data)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn image_refs(data: &Value) -> ResultOf<Vec<String>> {
    data["comic_content"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|src| links::absolute(&SITE, "", src.as_str().ok_or(INVALID)?))
        .collect()
}
