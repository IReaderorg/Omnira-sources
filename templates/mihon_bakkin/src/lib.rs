//! BakkinReaderX and BakkinJSON, Keiyoushi 79b9d048914d, Apache-2.0.
use mihon_illustrated::*;
use omnira_source_sdk::{host::settings, simple::encode_query_component};
use serde_json::Value;
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn directory(row: &Value) -> ResultOf<&str> {
    row["dir"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 80
                && !matches!(*s, "." | "..")
                && !s.contains(['/', '\\', '#', '?', '%'])
        })
        .ok_or_else(|| INVALID.into())
}

fn name(row: &Value) -> ResultOf<String> {
    Ok(row["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(directory(row)?)
        .into())
}

fn asset(site: &Site, file: &str) -> ResultOf<String> {
    let path = file
        .split('/')
        .map(encode_query_component)
        .collect::<Vec<_>>()
        .join("/");
    if path.is_empty() || path.starts_with('/') {
        return Err(INVALID.into());
    }
    site.image(&format!("/reader/{path}"))
}

fn catalog(site: &Site) -> ResultOf<Vec<Value>> {
    let quality = match settings::get("quality").as_deref() {
        Some("?fullsize") => "?fullsize",
        _ => "",
    };
    let body = get(&format!("{}/reader/main.php{quality}", site.base()))?;
    let rows: serde_json::Map<String, Value> = serde_json::from_str(&body).map_err(|_| INVALID)?;
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

fn series(site: &Site, key: &str) -> ResultOf<Value> {
    let mut found = None;
    for row in catalog(site)? {
        if directory(&row)? == key && found.replace(row).is_some() {
            return Err(INVALID.into());
        }
    }
    found.ok_or_else(|| DENIED.into())
}

fn book(site: &Site, row: &Value) -> ResultOf<BookItem> {
    let cover = row["thumb"].as_str().unwrap_or("static/nocover.png");
    Ok(BookItem {
        key: directory(row)?.into(),
        title: name(row)?,
        author: row["author"].as_str().map(String::from),
        cover_url: asset(site, cover).ok(),
    })
}

fn entries(row: &Value) -> ResultOf<Vec<(ChapterItem, &Value)>> {
    let mut result = vec![];
    let mut seen = std::collections::HashSet::new();
    for volume in row["volumes"].as_array().ok_or(INVALID)? {
        for chapter in volume["chapters"].as_array().ok_or(INVALID)? {
            let dir = directory(chapter)?;
            let key = chapter_key(directory(row)?, &format!("{}/{dir}", directory(volume)?));
            if !seen.insert(key.clone()) {
                return Err(INVALID.into());
            }
            result.push((
                ChapterItem {
                    key,
                    title: format!("{} - {}", name(volume)?, name(chapter)?),
                    number: dir
                        .rsplit('c')
                        .next()
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|n| n.is_finite()),
                    date_upload: None,
                },
                chapter,
            ));
        }
    }
    Ok(result)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn browse(&self, _: &str, query: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        let query = query.to_lowercase();
        if page == 1 {
            for row in catalog(self.site())? {
                let item = book(self.site(), &row)?;
                if item.title.to_lowercase().contains(&query) {
                    books.push(item);
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = series(self.site(), key)?;
        let item = book(self.site(), &row)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            status: row["status"]
                .as_str()
                .filter(|s| matches!(*s, "Completed" | "Ongoing"))
                .map(String::from),
            description: None,
            genres: vec![],
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = series(self.site(), key)?;
        Ok(entries(&row)?.into_iter().map(|(item, _)| item).collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let row = series(self.site(), work)?;
        let (_, chapter) = entries(&row)?
            .into_iter()
            .find(|(item, _)| item.key == key)
            .ok_or(DENIED)?;
        chapter["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| asset(self.site(), v.as_str().ok_or(INVALID)?))
            .collect()
    }
}
