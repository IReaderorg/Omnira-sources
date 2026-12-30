//! Keiyoushi src/all/mayotune, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider {
    // Keep the exact chapter number for this call. The displayed f32 can lose precision.
    numbers: std::cell::RefCell<std::collections::HashMap<String, String>>,
}

use serde_json::Value;

const AUTHOR: &str = "Masakuni Igarashi";

fn book(lang: &str) -> ResultOf<BookItem> {
    let title = match lang {
        "en" => "Tune In to the Midnight Heart",
        "ja" => "真夜中ハートチューン",
        _ => return Err(DENIED.into()),
    };
    Ok(BookItem {
        key: lang.into(),
        title: title.into(),
        author: Some(AUTHOR.into()),
        cover_url: Some(SITE.image("/img/cover.jpg")?),
    })
}

fn api(lang: &str) -> ResultOf<String> {
    let endpoint = match lang {
        "ja" => "raw",
        "en" => "",
        _ => return Err(DENIED.into()),
    };
    Ok(format!("{}/api/{endpoint}/chapters", SITE.base()))
}

fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let data: Vec<Value> = serde_json::from_str(&get(&api(key)?)?).map_err(|_| INVALID)?;
    let mut items = vec![];
    for row in data {
        let id = row["id"].as_str().ok_or(INVALID)?;
        if id.is_empty()
            || !id
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b"_-".contains(&v))
        {
            return Err(DENIED.into());
        }
        let n = row["number"].as_f64().ok_or(INVALID)?;
        let mut title = format!("Chapter {n}");
        if let Some(name) = row["title"].as_str().filter(|s| !s.trim().is_empty()) {
            title.push_str(&format!(": {name}"));
        }
        items.push((
            ChapterItem {
                key: chapter_key(key, id),
                title,
                number: Some(n as f32),
                date_upload: None,
            },
            n.to_string(),
        ));
    }
    items.sort_by(|a, b| {
        a.0.number
            .unwrap_or_default()
            .total_cmp(&b.0.number.unwrap_or_default())
    });
    Ok(items)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        let q = q.to_lowercase();
        if page == 1 {
            let editions = [book("en")?, book("ja")?];
            if editions
                .iter()
                .any(|row| row.title.to_lowercase().contains(&q))
                || AUTHOR.to_lowercase().contains(&q)
                || "mayonaka heart tune".contains(&q)
            {
                books.extend(editions);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let item = book(key)?;
        let doc = Node::parse(&get(&format!("{}/", SITE.base()))?)?;
        let status = doc
            .select("div.text-center")?
            .iter()
            .find_map(|n| n.text().split_once("Status").map(|v| v.0.trim().to_owned()));
        let tags = doc
            .select_first("span.text-sm:nth-child(2)")?
            .map(|n| n.text())
            .unwrap_or_default();
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: item.author,
            status,
            description: doc.select_first(".text-lg")?.map(|n| n.text()),
            genres: tags
                .split('•')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect(),
            cover_url: doc
                .select_first("img.object-contain")?
                .and_then(|n| links::absolute(&SITE, "", &n.attr("src")?).ok())
                .or(item.cover_url),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut map = std::collections::HashMap::new();
        let mut chapters = vec![];
        for (chapter, n) in index(key)? {
            if map.insert(chapter.key.clone(), n).is_some() {
                return Err(INVALID.into());
            }
            chapters.push(chapter);
        }
        self.numbers.replace(map);
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, n) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        pages(key, part, &n)
    }

    fn listed_pages(
        &self,
        key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = {
            let n = self.numbers.take().remove(&row.key).ok_or(DENIED)?;
            pages(key, &row.key, &n)?
        };
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn pages(key: &str, part: &str, n: &str) -> ResultOf<Vec<String>> {
    let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let data = get(&format!("{}?id={id}&number={n}", api(key)?))?;
    let row: Value = serde_json::from_str(&data).map_err(|_| INVALID)?;
    if row["id"] != id || row["number"].as_f64().ok_or(INVALID)?.to_string() != n {
        return Err(DENIED.into());
    }
    let count = row["pageCount"].as_u64().ok_or(INVALID)?;
    if count > 512 {
        return Err(LIMIT.into());
    }
    Ok((1..=count)
        .map(|i| format!("{}/api/manga/{id}/{i}", SITE.base()))
        .collect())
}
