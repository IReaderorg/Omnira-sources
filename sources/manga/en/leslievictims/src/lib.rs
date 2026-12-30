//! Library index reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::http, simple::encode_query_component as enc};
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.leslievictims",
    name: "Leslie&Victims",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    origins: &["https://leslie-victims.pages.dev"],
    nsfw: false,
    latest: false,
    description: "Series and chapters from the published library index.",
};
#[derive(Default)]
struct Provider;

fn library() -> ResultOf<Vec<Value>> {
    serde_json::from_str(&get(&format!("{}/manga.json", SITE.base()))?).map_err(|_| INVALID.into())
}
fn item(row: &Value) -> ResultOf<BookItem> {
    let key = enc(row["id"].as_str().ok_or(INVALID)?);
    let title = row["title"].as_str().ok_or(INVALID)?.into();
    let cover_url = row["cover"]
        .as_str()
        .and_then(|v| links::absolute(&SITE, "", v).ok());
    Ok(BookItem {
        key,
        title,
        cover_url,
        author: None,
    })
}
fn entry(key: &str) -> ResultOf<Value> {
    safe_path(key)?;
    library()?
        .into_iter()
        .find(|v| v["id"].as_str().is_some_and(|s| enc(s) == key))
        .ok_or_else(|| DENIED.into())
}
fn chapter(key: &str, id: &str) -> ChapterItem {
    let number = id
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|n| n.is_finite());
    ChapterItem {
        key: chapter_key(key, &enc(id)),
        title: format!("Chapter {id}"),
        number,
        date_upload: None,
    }
}
fn legacy(key: &str, id: &str) -> ResultOf<Vec<String>> {
    let mut pages = vec![];
    for i in 1..=150 {
        let url = SITE.image(&format!("/content/{key}/{}/{i:02}.webp", enc(id)))?;
        let mut request = HostHttpRequest::get(&url);
        request.method = "HEAD".into();
        request.allow_redirects = false;
        request.use_cookies = false;
        let result = http::request(&request)?;
        if result.final_url != url {
            return Err(DENIED.into());
        }
        match result.status {
            404 | 410 => break,
            401 | 403 => return Err(DENIED.into()),
            429 => return Err("source.rate_limited".into()),
            200..=299 => {}
            _ => return Err("source.unavailable".into()),
        }
        if !result
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("content-type") && v.starts_with("image/"))
        {
            return Err(INVALID.into());
        }
        pages.push(url);
    }
    Ok(pages)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page != 1 {
            return Err(UNSUPPORTED.into());
        }
        let query = q.to_lowercase();
        let mut books = vec![];
        for row in library()? {
            let book = item(&row)?;
            if book.title.to_lowercase().contains(&query) {
                books.push(book);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let book = item(&entry(key)?)?;
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            author: None,
            description: None,
            genres: vec![],
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        entry(key)?["chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| Ok(chapter(key, v.as_str().ok_or(INVALID)?)))
            .collect()
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let row = entry(key)?;
        let id = row["chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(Value::as_str)
            .find(|s| chapter(key, s).key == part)
            .ok_or(DENIED)?;
        let Some(root) = row["chapter_roots"].get(id) else {
            return legacy(key, id);
        };
        let prefix = root["url"].as_str().ok_or(INVALID)?.trim_end_matches('/');
        let file = |name: &str| SITE.image(&format!("{prefix}/{name}"));
        match root["mode"].as_str() {
            Some("list") => root["data"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| file(v.as_str().ok_or(INVALID)?))
                .collect(),
            Some("count") => {
                let count = root["data"].as_u64().filter(|n| *n <= 512).ok_or(LIMIT)?;
                (1..=count).map(|i| file(&format!("{i:02}.webp"))).collect()
            }
            _ => Err(UNSUPPORTED.into()),
        }
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
