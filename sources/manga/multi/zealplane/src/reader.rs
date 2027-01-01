//! Keiyoushi src/all/zealplane, 79b9d048914d, Apache-2.0. See NOTICE.
use super::{CLOUDINARY, SITE};
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider {
    // Projects already include their full page lists. Consume only this invocation's index.
    listed: std::cell::RefCell<Option<Series>>,
}

use serde_json::Value;

struct Series {
    projects: Vec<Value>,
    views: u64,
    newest: String,
}

fn text<'a>(row: &'a Value, field: &str) -> ResultOf<&'a str> {
    row[field]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}
fn name(row: &Value) -> ResultOf<&str> {
    Ok(text(row, "name")?
        .split(" - ")
        .next()
        .ok_or(INVALID)?
        .trim())
}
fn id(row: &Value) -> ResultOf<&str> {
    let id = text(row, "projectId")?;
    safe_path(id)?;
    if id.contains(['/', ':', '?']) {
        return Err(INVALID.into());
    }
    Ok(id)
}
fn seq(part: &str) -> Option<f32> {
    let lowered = part.to_lowercase();
    for prefix in ["chapter ", "episode ", "issue "] {
        if let Some((_, n)) = lowered.split_once(prefix) {
            return n
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse::<u32>()
                .ok()
                .map(|v| v as f32);
        }
    }
    None
}

fn series() -> ResultOf<Vec<Series>> {
    let raw = get(&format!("{}/api/projects", SITE.origins[1]))?;
    let mut data: Vec<Value> = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    let mut books = vec![];
    let mut groups = std::collections::HashMap::new();
    let mut seen = std::collections::HashSet::new();
    data.sort_by(|a, b| {
        a["createdAt"]
            .as_str()
            .cmp(&b["createdAt"].as_str())
            .then(a["projectId"].as_str().cmp(&b["projectId"].as_str()))
    });
    for row in data {
        if !seen.insert(id(&row)?.to_owned()) {
            return Err(INVALID.into());
        }
        let group = groups.entry(name(&row)?.to_lowercase()).or_insert_with(|| {
            books.push(Series {
                projects: vec![],
                views: 0,
                newest: String::new(),
            });
            books.len() - 1
        });
        let current = &mut books[*group];
        current.newest = text(&row, "createdAt")?.into();
        current.views = current
            .views
            .saturating_add(row["views"].as_u64().unwrap_or_default());
        current.projects.push(row);
    }
    Ok(books)
}

fn work(key: &str) -> ResultOf<Series> {
    series()?
        .into_iter()
        .find(|v| v.projects.iter().any(|p| p["projectId"] == key))
        .ok_or_else(|| "source.removed".into())
}

fn book(row: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: id(row)?.into(),
        title: name(row)?.into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["thumbnailImage"]
            .as_str()
            .filter(|s| !s.starts_with(CLOUDINARY))
            .and_then(|s| SITE.image(s).ok()),
    })
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, listing: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        if q.contains("://") {
            let path = q.strip_prefix(SITE.base()).ok_or(DENIED)?;
            let raw = path
                .strip_prefix("/viewer/")
                .or_else(|| path.strip_prefix("/details/"))
                .ok_or(DENIED)?;
            safe_path(raw)?;
            if raw.contains(['/', '?']) {
                return Err(DENIED.into());
            }
            let id = raw
                .split('-')
                .next()
                .filter(|s| !s.is_empty())
                .ok_or(DENIED)?;
            let matches = work(id)?;
            return Ok(BookPage {
                books: vec![book(matches.projects.first().ok_or(INVALID)?)?],
                has_next_page: false,
            });
        }
        let mut data = series()?;
        match listing {
            "popular" => data.sort_by_key(|row| std::cmp::Reverse(row.views)),
            "latest" => data.sort_by(|a, b| b.newest.cmp(&a.newest)),
            _ => {}
        }
        let mut books = vec![];
        for entry in data {
            if entry.projects.iter().any(|p| {
                p["name"]
                    .as_str()
                    .is_some_and(|s| s.to_lowercase().contains(&q.to_lowercase()))
            }) {
                books.push(book(entry.projects.first().ok_or(INVALID)?)?);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = work(key)?;
        let first = data.projects.first().ok_or(INVALID)?;
        let item = book(first)?;
        let mut seen = std::collections::HashSet::new();
        let mut genres = vec![];
        for label in ["tags", "subtags"] {
            for tag in first[label]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if label == "subtags" && seq(tag).is_some() {
                    continue;
                }
                if seen.insert(tag.to_lowercase()) {
                    genres.push(tag.to_string());
                }
            }
        }
        let mut notes = vec![];
        if let Some(desc) = first["description"].as_str() {
            notes.push(Node::parse(desc)?.text());
        }
        for row in &data.projects {
            for k in ["publisher", "license", "licenseUrl", "originalSource"] {
                if let Some(v) = row[k].as_str().filter(|s| !s.is_empty())
                    && !notes.iter().any(|n| n == v)
                {
                    notes.push(v.to_owned());
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            genres,
            status: None,
            description: (!notes.is_empty()).then(|| notes.join("\n")),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let data = work(key)?;
        let mut chapters = vec![];
        for row in &data.projects {
            let part = text(row, "name")?
                .split_once(" - ")
                .map(|p| p.1.trim())
                .unwrap_or("");
            let name = [Some(part), row["chapterTitle"].as_str()]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(": ");
            let number = row["chapterNumber"]
                .as_f64()
                .map(|v| v as f32)
                .or_else(|| seq(part))
                .or_else(|| (data.projects.len() == 1).then_some(1.0));
            chapters.push(ChapterItem {
                key: chapter_key(key, id(row)?),
                number,
                date_upload: None,
                title: if name.is_empty() {
                    "Chapter".into()
                } else {
                    name
                },
            });
        }
        chapters.sort_by(|a, b| {
            a.number
                .unwrap_or(f32::NEG_INFINITY)
                .total_cmp(&b.number.unwrap_or(f32::NEG_INFINITY))
        });
        self.listed.replace(Some(data));
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let data = work(key)?;
        pages(&data, key, part)
    }

    fn listed_pages(
        &self,
        key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = {
            let series = self.listed.take().ok_or(DENIED)?;
            pages(&series, key, &row.key)?
        };
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn pages(data: &Series, key: &str, part: &str) -> ResultOf<Vec<String>> {
    let row = data
        .projects
        .iter()
        .find(|v| id(v).is_ok_and(|n| chapter_key(key, n) == part))
        .ok_or(DENIED)?;
    let mut urls = vec![];
    let fields: &[&str] = if row["allImages"].as_array().is_some_and(|v| !v.is_empty()) {
        &["allImages"]
    } else {
        &["thumbnailImages", "comicPages"]
    };
    for field in fields {
        for v in row[*field].as_array().ok_or(INVALID)? {
            let url = SITE.image(v.as_str().ok_or(INVALID)?)?;
            if let Some(path) = url.strip_prefix(CLOUDINARY)
                && !path
                    .strip_prefix("/datgyuhmy/image/upload/")
                    .is_some_and(|p| {
                        let (version, file) = p.split_once('/').unwrap_or_default();
                        version.strip_prefix('v').is_some_and(|digits| {
                            !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                        }) && !file.is_empty()
                            && !file.contains(['?', ':'])
                            && !file.contains("//")
                    })
            {
                return Err(DENIED.into());
            }
            urls.push(url);
        }
    }
    Ok(urls)
}
