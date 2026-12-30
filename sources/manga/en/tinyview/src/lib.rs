//! Tinyview, adapted from the public ComicDto flow. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.tinyview",
    name: "Tinyview",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    origins: &["https://tinyview.com", "https://cdn.tinyview.com"],
    nsfw: true,
    latest: false,
    description: "Tinyview series and released public panels.",
};
#[derive(Default)]
struct Provider;

fn readable(row: &Value) -> bool {
    row["show-to"] != "subscribers-only" && row["inAppProducts"].is_null()
}
fn path(value: &Value) -> Option<&str> {
    let raw = value["action"].as_str()?.strip_prefix('/')?;
    let path = raw.strip_suffix("/index.json")?;
    if path.starts_with('/')
        || path.contains(['?', ':'])
        || path.contains("/chapter/")
        || safe_path(path).is_err()
    {
        return None;
    }
    Some(path)
}
fn panels(comic: &Value) -> ResultOf<&Vec<Value>> {
    comic["panels"].as_array().ok_or_else(|| INVALID.into())
}
fn load(key: &str) -> ResultOf<(Value, Option<i64>)> {
    if !SITE.nsfw || key.starts_with('/') || key.contains(['?', ':']) {
        return Err(DENIED.into());
    }
    safe_path(key)?;
    let res = response(&format!("{}/{key}/index.json", SITE.origins[1]))?;
    let mut data: Value = serde_json::from_str(&res.body).map_err(|_| INVALID)?;
    let comic = data["comics"].take();
    if !readable(&comic) {
        return Err(DENIED.into());
    }
    Ok((comic, time::origin_date(&res).ok()))
}
fn image(path: &str, url: &str) -> ResultOf<String> {
    let cdn = Site {
        origins: &SITE.origins[1..],
        ..SITE
    };
    links::absolute(&cdn, &format!("{path}/index.json"), url)
}
fn series(key: &str) -> ResultOf<(Value, Option<i64>)> {
    if key.contains('/') {
        return Err(DENIED.into());
    }
    load(key)
}
fn art(panel: &Value) -> Option<&str> {
    if !panel["action"].is_null() || panel["template"] == "bonus" || !readable(panel) {
        return None;
    }
    panel["image"].as_str()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page != 1 {
            return Err(UNSUPPORTED.into());
        }
        let (directory, _) = load("tinyview/comic-series-directory")?;
        let query = q.to_lowercase();
        let mut books = vec![];
        for entry in panels(&directory)? {
            let Some(key) = path(entry).filter(|s| !s.contains('/')) else {
                continue;
            };
            if !readable(entry) {
                continue;
            }
            let Some(title) = entry["title"].as_str() else {
                continue;
            };
            if !title.to_lowercase().contains(&query)
                && !entry["description"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            let cover_url = entry["image"].as_str().and_then(|s| image("", s).ok());
            books.push(BookItem {
                key: key.into(),
                title: title.into(),
                author: None,
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (comic, _) = series(key)?;
        let title = comic["title"].as_str().ok_or(INVALID)?.into();
        let description = comic["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|n| n.text());
        let cover_url = panels(&comic)?
            .iter()
            .find_map(art)
            .and_then(|s| image(key, s).ok());
        Ok(BookDetails {
            key: key.into(),
            title,
            description,
            cover_url,
            author: None,
            genres: vec![],
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (comic, date) = series(key)?;
        let now = date.ok_or(UNSUPPORTED)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut chapters = vec![];
        for row in panels(&comic)? {
            if !readable(row) || !row["actionType"].as_str().unwrap_or("").is_empty() {
                continue;
            }
            let Some(path) = path(row).filter(|s| s.starts_with(&format!("{key}/"))) else {
                continue;
            };
            let Some(date) = row["datetime"]
                .as_str()
                .and_then(time::timestamp)
                .filter(|d| *d <= now)
            else {
                continue;
            };
            if !seen.insert(path) {
                continue;
            }
            let title = row["title"].as_str().ok_or(INVALID)?.trim().to_string();
            chapters.push(ChapterItem {
                key: chapter_key(key, path),
                title,
                number: None,
                date_upload: Some(date),
            });
        }
        chapters.sort_by_key(|c| c.date_upload);
        for (i, c) in chapters.iter_mut().enumerate() {
            c.number = Some((i + 1) as f32);
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let path = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let (comic, _) = load(path)?;
        panels(&comic)?
            .iter()
            .filter_map(art)
            .map(|s| image(path, s))
            .collect()
    }
}

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
