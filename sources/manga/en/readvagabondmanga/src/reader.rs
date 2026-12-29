//! Keiyoushi src/en/readvagabondmanga, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::simple::encode_query_component as enc;
use serde_json::Value;

fn api(suffix: &str) -> ResultOf<Value> {
    let body = get(&format!("{}/api/mihon/mangas{suffix}", SITE.base()))?;
    serde_json::from_str(&body).map_err(|_| INVALID.into())
}

fn work(key: &str) -> ResultOf<u64> {
    key.strip_prefix("manga/")
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| DENIED.into())
}

fn item(row: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: format!("manga/{}", row["id"].as_u64().ok_or(INVALID)?),
        title: row["title"].as_str().ok_or(INVALID)?.into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["cover"].as_str().and_then(|src| SITE.image(src).ok()),
    })
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, listing: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let path = if listing == "search" {
                format!("?q={}&page={page}", enc(q))
            } else {
                String::new()
            };
            for row in api(&path)?.as_array().ok_or(INVALID)? {
                books.push(item(row)?);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = api(&format!("/{}", work(key)?))?;
        let book = item(&data)?;
        if book.key != key {
            return Err(DENIED.into());
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            status: Some(data["status"].as_str().unwrap_or("ongoing").into()),
            description: data["description"].as_str().map(String::from),
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let id = work(key)?;
        let mut chapters = vec![];
        let mut seen = std::collections::HashSet::new();
        for c in api(&format!("/{id}/chapters"))?.as_array().ok_or(INVALID)? {
            if c["mangaId"] != id {
                return Err(DENIED.into());
            }
            let n = c["number"].as_u64().ok_or(INVALID)?;
            if !seen.insert(n) {
                return Err(INVALID.into());
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, &n.to_string()),
                title: c["title"].as_str().ok_or(INVALID)?.into(),
                number: Some(n as f32),
                date_upload: None,
            });
        }
        chapters.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let id = work(key)?;
        let n = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let c = api(&format!("/{id}/chapters/{n}"))?;
        if c["mangaId"] != id || c["number"].as_u64().ok_or(INVALID)?.to_string() != n {
            return Err(DENIED.into());
        }
        let count = c["pageCount"].as_u64().ok_or(INVALID)?;
        if count > 512 {
            return Err(LIMIT.into());
        }
        Ok((1..=count)
            .map(|i| format!("{}/chapter-{n}/page-{i}.png", SITE.origins[1]))
            .collect())
    }
}
