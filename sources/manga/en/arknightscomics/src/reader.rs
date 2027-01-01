//! Keiyoushi src/en/arknightscomics, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::simple::encode_query_component as enc;
use serde_json::Value;

fn rows(route: &str) -> ResultOf<Vec<Value>> {
    let raw = get(&format!("{}/api/resource/comic/{route}", SITE.base()))?;
    let mut data: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    data["data"]["rows"]
        .as_array_mut()
        .map(std::mem::take)
        .ok_or_else(|| INVALID.into())
}

fn item(row: &Value) -> ResultOf<BookItem> {
    let name = row["name"].as_str().ok_or(INVALID)?;
    let image = &row["smallImage"];
    let cover = image.as_str().or_else(|| image.get(0)?.as_str());
    Ok(BookItem {
        key: enc(name),
        title: name.into(),
        author: None,
        cover_url: cover.and_then(|s| SITE.image(s).ok()),
    })
}

fn index(key: &str) -> ResultOf<String> {
    if key.is_empty()
        || key.len() > 210
        || key.contains(['?', '&', '/', '#', '\\'])
        || !key.is_ascii()
    {
        return Err(DENIED.into());
    }
    Ok(format!("details?name={key}&index=1&size=9999"))
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            for row in rows("list")? {
                let book = item(&row)?;
                if book.title.to_lowercase().contains(&q.to_lowercase()) {
                    books.push(book);
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        for row in rows("list")? {
            let book = item(&row)?;
            if book.key != key {
                continue;
            }
            return Ok(BookDetails {
                key: key.into(),
                title: book.title,
                cover_url: book.cover_url,
                author: None,
                description: row["comicDescribe"]
                    .as_str()
                    .map(Node::parse)
                    .transpose()?
                    .map(|n| n.text()),
                status: None,
                genres: vec![],
            });
        }
        Err(DENIED.into())
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut chapters = vec![];
        for row in rows(&index(key)?)? {
            if enc(row["name"].as_str().ok_or(INVALID)?) != key {
                return Err(DENIED.into());
            }
            let n = row["chapter"].as_u64().ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, &n.to_string()),
                number: Some(n as f32),
                title: row["detailsName"].as_str().ok_or(INVALID)?.into(),
                date_upload: row["publishTime"].as_i64(),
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
        read_pages(key, part)
    }

    fn listed_pages(
        &self,
        key: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(read_pages(key, &chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn read_pages(key: &str, part: &str) -> ResultOf<Vec<String>> {
    let n = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let mut images = vec![];
    for row in rows(&format!("{}&chapter={n}", index(key)?))? {
        if enc(row["name"].as_str().ok_or(INVALID)?) != key
            || row["chapter"].as_u64().ok_or(INVALID)?.to_string() != n
        {
            return Err(DENIED.into());
        }
        for page in row["detailsContent"].as_array().ok_or(INVALID)? {
            images.push(SITE.image(page.as_str().ok_or(INVALID)?)?);
        }
    }
    if images.is_empty() {
        return Err(INVALID.into());
    }
    Ok(images)
}
