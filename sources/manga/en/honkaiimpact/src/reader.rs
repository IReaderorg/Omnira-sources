//! Keiyoushi src/en/honkaiimpact, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use serde_json::Value;

#[derive(Default)]
pub struct Provider;

fn book_id(key: &str) -> ResultOf<u32> {
    key.strip_prefix("book/")
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| DENIED.into())
}

// The official chapter feed has used both JSON numbers and digit strings.
fn record_id(value: &Value) -> Option<u32> {
    if let Some(text) = value.as_str() {
        return text
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| text.parse().ok())
            .flatten();
    }
    let n = value.as_f64()?;
    ((0.0..=f64::from(u32::MAX)).contains(&n) && n.fract() == 0.0).then_some(n as u32)
}

fn cover(doc: &Node, key: &str, selector: &str) -> Option<String> {
    let image = doc.select_first(selector).ok()??;
    links::absolute(&SITE, key, &image.attr("src")?).ok()
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let doc = Node::parse(&get(&format!("{}/book", SITE.base()))?)?;
            for a in doc.select("a[href*='book']")? {
                let Some(title) = a.select_first(".container-title")?.map(|n| n.text()) else {
                    continue;
                };
                if !title.to_lowercase().contains(&q.to_lowercase()) {
                    continue;
                }
                let path = links::path(&SITE, "book", &a.attr("href").ok_or(INVALID)?)?;
                let key = path.trim_end_matches('/').to_owned();
                book_id(&key)?;
                books.push(BookItem {
                    key,
                    title,
                    author: None,
                    cover_url: cover(&a, "book", ".container-cover img"),
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        book_id(key)?;
        let doc = Node::parse(&get(&format!("{}/{key}", SITE.base()))?)?;
        Ok(BookDetails {
            key: key.into(),
            title: doc.select_first("div.title")?.ok_or(INVALID)?.text(),
            description: doc.select_first("div.detail_info1")?.map(|n| n.text()),
            cover_url: cover(&doc, key, "img.cover"),
            author: None,
            genres: vec![],
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let book = book_id(key)?;
        let data = get(&format!("{}/{key}/get_chapter", SITE.base()))?;
        let rows: Vec<Value> = serde_json::from_str(&data).map_err(|_| INVALID)?;
        let mut chapters = vec![];
        let mut seen = std::collections::HashSet::new();
        for row in rows {
            if record_id(&row["bookid"]) != Some(book) {
                return Err(DENIED.into());
            }
            let n = record_id(&row["chapterid"]).ok_or(INVALID)?;
            if !seen.insert(n) {
                return Err(INVALID.into());
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, &n.to_string()),
                title: row["title"].as_str().ok_or(INVALID)?.into(),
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
        let path = format!("{key}/{}", part.split_once("/chapter/").ok_or(DENIED)?.1);
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        doc.select("img.lazy.comic_img")?
            .iter()
            .map(|img| links::absolute(&SITE, &path, &img.attr("data-original").ok_or(INVALID)?))
            .collect()
    }
}
