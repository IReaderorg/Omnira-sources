//! Webcomics anonymous reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::templates::catalog::Select;
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
mod lists;

const WEBSITE_API: &str = "https://official-website-api.webcomicsapp.com";

static SITE: Site = Site {
    id: "org.omnira.multi.webcomics",
    name: "Webcomics",
    lang: "multi",
    kind: "manga",
    direction: "vertical",
    nsfw: false,
    latest: true,
    origins: &[
        "https://webcomicsapp.com",
        WEBSITE_API,
        "https://imgg.mangaina.com",
    ],
    description: "Webcomics localized discovery and free episodes.",
};
#[derive(Default)]
struct Provider {
    // Guest::resolve invokes listed_pages with an item in this invocation's fresh index.
    listed: RefCell<HashMap<String, i64>>,
}
fn id(value: &str) -> ResultOf<&str> {
    if value.len() != 24
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}
fn identity(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, book) = key.split_once('/').ok_or(DENIED)?;
    lists::locale(lang)?;
    Ok((lang, id(book)?))
}
fn api(lang: &str, endpoint: &str, body: Value) -> ResultOf<Value> {
    let site = Site {
        origins: &[WEBSITE_API],
        ..SITE
    };
    let path = format!("/api/web/v4/book/{endpoint}");
    let raw = localized_lookup(&site, &path, &body.to_string(), lists::locale(lang)?.code)?;
    let mut v: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    match v["code"].as_i64() {
        Some(1000) => Ok(v["data"].take()),
        Some(1208) => Err("source.subscription".into()),
        _ => Err(DENIED.into()),
    }
}
fn media(s: &str) -> ResultOf<String> {
    let url = SITE.image(s)?;
    if url
        .strip_prefix(WEBSITE_API)
        .is_some_and(|path| path.starts_with('/'))
    {
        return Err(DENIED.into());
    }
    Ok(url)
}
fn index(key: &str) -> ResultOf<Vec<(ChapterItem, i64)>> {
    let (lang, book) = identity(key)?;
    let result = api(
        lang,
        "chapter/list",
        json!({"book_id":book,"page":1,"size":9999,"sort":"desc"}),
    )?;
    let mut chapters = vec![];
    for v in result["list"].as_array().ok_or(INVALID)?.iter().rev() {
        if v["is_pay"].as_bool() != Some(false) {
            continue;
        }
        let episode = v["chapter_id"].as_str().ok_or(INVALID)?;
        safe_path(episode)?;
        if episode.contains(['/', ':', '?']) {
            return Err(DENIED.into());
        }
        let n = v["index"].as_i64().ok_or(INVALID)?;
        let ch = ChapterItem {
            key: chapter_key(key, episode),
            title: v["name"].as_str().ok_or(INVALID)?.into(),
            number: Some(n as f32),
            date_upload: v["update_time"].as_i64(),
        };
        chapters.push((ch, n));
    }
    Ok(chapters)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        identity(key).map(|v| v.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        lists::filters()
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let lang = lists::LANG.selected(fields)?.unwrap_or("en");
        let mut books = vec![];
        if let Some(url) = q.strip_prefix(&format!("{}/{lang}/", SITE.base())) {
            let parts = url.trim_end_matches('/').split('/').collect::<Vec<_>>();
            if !(parts.len() == 3 || (parts.len() == 4 && parts[2].parse::<u32>().is_ok())) {
                return Err(DENIED.into());
            }
            let b = self.details(&format!("{lang}/{}", id(parts.last().ok_or(DENIED)?)?))?;
            books.push(BookItem {
                key: b.key,
                title: b.title,
                author: b.author,
                cover_url: b.cover_url,
            });
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let data = if q.is_empty() {
            lists::list(lang, listing, page, fields)?
        } else {
            api(lang, "search", json!({"word":q,"page":page,"size":20}))?
        };
        for v in data["list"].as_array().ok_or(INVALID)? {
            let book = id(v["book_id"].as_str().ok_or(INVALID)?)?;
            books.push(BookItem {
                key: format!("{lang}/{book}"),
                title: v["name"].as_str().ok_or(INVALID)?.into(),
                author: None,
                cover_url: v["cover"].as_str().and_then(|v| media(v).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: data["pagination"]["next"].as_bool().ok_or(INVALID)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, book) = identity(key)?;
        let row = api(lang, "info", json!({"book_id":book}))?;
        let status = if row["status"] == lists::locale(lang)?.states[1] {
            "Ongoing"
        } else {
            "Completed"
        };
        Ok(BookDetails {
            key: key.into(),
            title: row["name"].as_str().ok_or(INVALID)?.into(),
            status: Some(status.into()),
            genres: row["category"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
            description: row["description"].as_str().map(String::from),
            author: row["author"].as_str().map(String::from),
            cover_url: row["cover"].as_str().and_then(|s| media(s).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut listed = self.listed.borrow_mut();
        listed.clear();
        Ok(index(key)?
            .into_iter()
            .map(|(item, number)| {
                listed.insert(item.key.clone(), number);
                item
            })
            .collect())
    }

    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, number) = index(key)?
            .into_iter()
            .find(|(item, _)| item.key == part)
            .ok_or(DENIED)?;
        read_images(key, part, number)
    }

    fn listed_pages(
        &self,
        key: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let number = self
            .listed
            .borrow_mut()
            .remove(&chapter.key)
            .ok_or(DENIED)?;
        Ok(read_images(key, &chapter.key, number)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn read_images(key: &str, part: &str, number: i64) -> ResultOf<Vec<String>> {
    let (lang, book) = identity(key)?;
    let chapter = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let row = api(
        lang,
        "chapter/detail",
        json!({"book_id":book,"chapter_id":chapter,"index":number}),
    )?;
    let base = row["base_url"].as_str().ok_or(INVALID)?;
    row["images"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|v| media(&format!("{base}{}", v["url"].as_str().ok_or(INVALID)?)))
        .collect()
}

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
