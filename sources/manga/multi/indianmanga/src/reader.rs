//! Keiyoushi src/all/indianmanga, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use mihon_flight::Models;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

const FILTERS: &[Select<'static>] = &[
    Select {
        id: "sort",
        label: "Sort",
        options: &[("Popular", "popular"), ("Newest", "newest")],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("All", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
        ],
    },
    Select {
        id: "language",
        label: "Language",
        options: &[
            ("All", ""),
            ("English", "en"),
            ("Hindi", "hi"),
            ("Hinglish", "hinglish"),
        ],
    },
    Select {
        id: "genre",
        label: "Genre",
        options: &[
            ("All", ""),
            ("Action", "Action"),
            ("Adventure", "Adventure"),
            ("Comedy", "Comedy"),
            ("Drama", "Drama"),
            ("Fantasy", "Fantasy"),
            ("Historical", "Historical"),
            ("Horror", "Horror"),
            ("Martial Arts", "Martial Arts"),
            ("Mystery", "Mystery"),
            ("Mythology", "Mythology"),
            ("Philosophy", "Philosophy"),
            ("Psychological", "Psychological"),
            ("Romance", "Romance"),
            ("School Life", "School Life"),
            ("Sci-Fi", "Sci-Fi"),
            ("Slice of Life", "Slice of Life"),
            ("Supernatural", "Supernatural"),
            ("Thriller", "Thriller"),
        ],
    },
];

fn api(path: &str) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    let data = get(&format!("{}/api/manga{path}", SITE.base()))?;
    serde_json::from_str(&data).map_err(|_| INVALID.into())
}
fn slug(key: &str) -> ResultOf<&str> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(lang, "en" | "hi" | "hi-Latn" | "multi") || id.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    safe_path(id)?;
    Ok(id)
}
fn item(row: &Value) -> ResultOf<BookItem> {
    let lang = match row["language"]
        .as_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "en" => "en",
        "hi" => "hi",
        "hinglish" => "hi-Latn",
        _ => "multi",
    };
    let key = format!("{lang}/{}", row["slug"].as_str().ok_or(INVALID)?);
    slug(&key)?;
    let creator = &row["creator"];
    let author = creator["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| creator["username"].as_str())
        .map(String::from);
    Ok(BookItem {
        key,
        title: row["title"].as_str().ok_or(INVALID)?.into(),
        author,
        cover_url: row["cover_image_url"]
            .as_str()
            .and_then(|s| SITE.image(s).ok()),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        FILTERS.iter().map(|s| s.definition()).collect()
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let offset = page
            .checked_sub(1)
            .and_then(|n| n.checked_mul(24))
            .ok_or(LIMIT)?;
        let mut path = format!("?limit=24&offset={offset}");
        if listing == "search" {
            if !q.is_empty() {
                path.push_str(&format!("&q={}", enc(q)));
            }
            for filter in FILTERS {
                let v = filter.selected(fields)?.unwrap_or(filter.options[0].1);
                if !v.is_empty() {
                    path.push_str(&format!("&{}={}", filter.id, enc(v)));
                }
            }
        } else {
            path.push_str(if listing == "popular" {
                "&sort=popular"
            } else {
                "&sort=newest"
            });
        }
        let result = api(&path)?;
        let books = result["items"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(item)
            .collect::<ResultOf<Vec<_>>>()?;
        let has_next_page =
            u64::from(offset) + (books.len() as u64) < result["total"].as_u64().ok_or(INVALID)?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = api(&format!("/{}", slug(key)?))?;
        let book = item(&row)?;
        if book.key != key {
            return Err(DENIED.into());
        }
        let mut genres: Vec<_> = row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
        if genres.is_empty()
            && let Some(genre) = row["genre"].as_str()
        {
            genres.push(genre.into());
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            genres,
            description: row["synopsis"].as_str().map(String::from),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let data = api(&format!("/{}/chapters?limit=500", slug(key)?))?;
        let mut chapters = vec![];
        for row in data["items"].as_array().ok_or(INVALID)? {
            if row.get("is_hidden").is_some_and(|v| v != false)
                || row.get("is_free").is_some_and(|v| v != true)
                || row.get("is_premium").is_some_and(|v| v != false)
                || !row["early_access_until"].is_null()
            {
                continue;
            }
            let n = row["chapter_number"].as_f64().ok_or(INVALID)?;
            let title = row["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or_else(|| format!("Chapter {n}"));
            chapters.push(ChapterItem {
                key: chapter_key(key, &n.to_string()),
                title,
                number: Some(n as f32),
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
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let id = slug(key)?;
        let n = part.rsplit('/').next().ok_or(INVALID)?;
        let doc = Node::parse(&get(&format!("{}/manga/{id}/chapter/{n}", SITE.base()))?)?;
        let mut data = Models::document(&doc)?.select(|v| v.get("panels").is_some())?;
        let panels = data["panels"].as_array_mut().ok_or(INVALID)?;
        panels.sort_by_key(|v| v["panel_order"].as_i64().unwrap_or(0));
        panels
            .iter()
            .map(|v| SITE.image(v["image_url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
