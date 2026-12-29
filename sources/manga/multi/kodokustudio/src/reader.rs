//! Keiyoushi src/all/kodokustudio, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;

#[derive(Default)]
pub struct Provider;

use serde_json::Value;
const SLUG: &str = "reverend-insanity";

fn data(path: &str) -> ResultOf<Value> {
    serde_json::from_str(&get(&format!("{}/api/series{path}", SITE.base()))?)
        .map_err(|_| INVALID.into())
}
fn lang(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 20 || !s.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn language(key: &str) -> ResultOf<&str> {
    let (name, code) = key.split_once('/').ok_or(DENIED)?;
    if name != SLUG {
        return Err(DENIED.into());
    }
    lang(code)
}
fn book(detail: &Value, code: &str) -> ResultOf<BookItem> {
    if detail["slug"] != SLUG {
        return Err(INVALID.into());
    }
    let title = detail["title"].as_str().ok_or(INVALID)?;
    Ok(BookItem {
        key: format!("{SLUG}/{code}"),
        title: format!("{title} [{}]", code.to_uppercase()),
        author: None,
        cover_url: detail["coverUrl"].as_str().and_then(|s| SITE.image(s).ok()),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        language(key).unwrap_or("multi")
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page != 1 {
            return Err(UNSUPPORTED.into());
        }
        let all = data("")?;
        let detail = all
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|s| s["slug"] == SLUG)
            .ok_or(INVALID)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut books = vec![];
        let index = data(&format!("/{SLUG}/chapters"))?;
        for c in index.as_array().ok_or(INVALID)? {
            let code = lang(c["languageCode"].as_str().ok_or(INVALID)?)?;
            if !seen.insert(code) {
                continue;
            }
            let item = book(detail, code)?;
            if item.title.to_lowercase().contains(&q.to_lowercase()) {
                books.push(item);
            }
        }
        books.sort_by_key(|b| {
            ["en", "ar", "tr", "ru", "vi"]
                .iter()
                .position(|s| *s == self.language(&b.key))
                .unwrap_or(5)
        });
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let code = language(key)?;
        let detail = data(&format!("/{SLUG}"))?;
        let item = book(&detail, code)?;
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: None,
            cover_url: item.cover_url,
            genres: vec![],
            status: None,
            description: detail["description"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let code = language(key)?;
        let index = data(&format!("/{SLUG}/chapters"))?;
        let mut chapters = vec![];
        for c in index.as_array().ok_or(INVALID)? {
            if c["languageCode"] != code || c["available"] != true {
                continue;
            }
            let n = c["chapterNumber"].as_str().ok_or(INVALID)?;
            safe_path(n)?;
            if n.contains(['/', ':', '?']) {
                return Err(INVALID.into());
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, n),
                title: format!("Chapter {n}"),
                number: n.parse::<f32>().ok().filter(|n| n.is_finite()),
                date_upload: None,
            });
        }
        chapters.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let code = language(key)?;
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let n = part.rsplit('/').next().ok_or(INVALID)?;
        let mut chapter = data(&format!("/{SLUG}/chapters/{n}/{code}"))?;
        let images = chapter["images"].as_array_mut().ok_or(INVALID)?;
        images.sort_by_key(|row| row["sequence"].as_u64().unwrap_or_default());
        images
            .iter()
            .map(|row| SITE.image(row["url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
