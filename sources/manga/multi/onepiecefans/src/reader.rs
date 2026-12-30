//! Keiyoushi src/all/onepiecefans, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;

#[derive(Default)]
pub struct Provider;

use serde_json::Value;

fn component(value: &str) -> ResultOf<&str> {
    safe_path(value)?;
    if value.contains([':', '/', '?', '&', '=']) || value.len() > 120 {
        return Err(DENIED.into());
    }
    Ok(value)
}

fn catalog() -> ResultOf<Vec<BookItem>> {
    let data: Value = serde_json::from_str(&get(&format!("{}/fansubs-config.json", SITE.base()))?)
        .map_err(|_| INVALID)?;
    let mut books = vec![];
    for lang in ["es", "en"] {
        for row in data[lang].as_array().into_iter().flatten() {
            let path = component(row["path"].as_str().ok_or(INVALID)?)?;
            let title = row["title"].as_str().ok_or(INVALID)?;
            books.push(BookItem {
                key: format!("{lang}/{path}"),
                title: format!("One Piece ({title})"),
                author: None,
                cover_url: Some(SITE.image("/images/luffy.png")?),
            });
        }
    }
    Ok(books)
}

fn endpoint(key: &str) -> ResultOf<String> {
    let (lang, folder) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(lang, "en" | "es") {
        return Err(DENIED.into());
    }
    Ok(format!(
        "{}/server.php?lang={lang}&folderName={}",
        SITE.base(),
        component(folder)?
    ))
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or(SITE.lang)
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let books = if page == 1 {
            catalog()?
                .into_iter()
                .filter(|v| v.title.to_lowercase().contains(&q.to_lowercase()))
                .collect()
        } else {
            vec![]
        };
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let item = catalog()?
            .into_iter()
            .find(|b| b.key == key)
            .ok_or(DENIED)?;
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            cover_url: item.cover_url,
            author: None,
            description: None,
            genres: vec![],
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        let numbers: Vec<String> =
            serde_json::from_str(&get(&endpoint(key)?)?).map_err(|_| INVALID)?;
        let mut items = vec![];
        for n in numbers {
            items.push(ChapterItem {
                key: chapter_key(key, component(&n)?),
                title: format!("Chapter {n}"),
                number: n.parse::<f32>().ok().filter(|n| n.is_finite()),
                date_upload: None,
            });
        }
        items.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
        Ok(items)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        pages(key, part)
    }

    fn listed_pages(
        &self,
        key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = pages(key, &row.key)?;
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn pages(key: &str, part: &str) -> ResultOf<Vec<String>> {
    let n = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let body = get(&format!("{}&chapter={n}", endpoint(key)?))?;
    let files: Vec<String> = serde_json::from_str(&body).map_err(|_| INVALID)?;
    files
        .into_iter()
        .map(|v| {
            if v.starts_with("https://") {
                SITE.image(&v)
            } else {
                SITE.image(&format!("/mangafiles/{key}/{n}/{}", component(&v)?))
            }
        })
        .collect()
}
