//! Keiyoushi src/all/plumics, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

const LANGUAGE: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("Français", "fr"), ("English", "en"), ("Español", "es")],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("Pro and Starter", ""),
        ("Pro", "pro"),
        ("Starter", "starter"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Popular", "popular"), ("Recent", "recent")],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Manga", "manga"),
        ("Comics", "comics"),
        ("Webtoon", "webtoon"),
        ("BD", "bd"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Paused", "paused"),
    ],
};
const FORMAT: Select<'static> = Select {
    id: "format",
    label: "Format",
    options: &[("All", ""), ("One-shot", "One-shot"), ("Series", "Serie")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Action", "Action"),
        ("Adventure", "Adventure"),
        ("Comedy", "Comedy"),
        ("Cyberpunk", "Cyberpunk"),
        ("Demons", "Demons"),
        ("Drama", "Drama"),
        ("Fantasy", "Fantasy"),
        ("Game", "Game"),
        ("Geek", "Geek"),
        ("Historical", "Historical"),
        ("Horror", "Horror"),
        ("Isekai", "Isekai"),
        ("Kids", "Kids"),
        ("Magic", "Magic"),
        ("Martial Arts", "Martial Arts"),
        ("Mecha", "Mecha"),
        ("Music", "Music"),
        ("Mystery", "Mystery"),
        ("Parody", "Parody"),
        ("Post-Apocalyptic", "Post-Apocalyptic"),
        ("Psychological", "Psychological"),
        ("Romance", "Romance"),
        ("Sci-fi", "Sci-fi"),
        ("School", "School"),
        ("Seinen", "Seinen"),
        ("Shojo", "Shojo"),
        ("Shonen", "Shonen"),
        ("Slice of Life", "Slice of Life"),
        ("Sport", "Sport"),
        ("Supernatural", "Supernatural"),
        ("Super Power", "Super Power"),
        ("Suspense", "Suspense"),
        ("Tragedy", "Tragedy"),
        ("Vampire", "Vampire"),
    ],
};

fn api(path: &str) -> ResultOf<Value> {
    serde_json::from_str(&get(&format!("{}/api/{path}", SITE.base()))?).map_err(|_| INVALID.into())
}

fn item(row: &Value) -> ResultOf<BookItem> {
    let lang = row["lang"].as_str().ok_or(INVALID)?;
    let kind = row["category"].as_str().ok_or(INVALID)?;
    let slug = row["slug"].as_str().ok_or(INVALID)?;
    if !matches!(lang, "fr" | "en" | "es")
        || !matches!(kind, "manga" | "comics" | "webtoon" | "bd")
        || slug.contains(['/', ':', '?'])
    {
        return Err(DENIED.into());
    }
    safe_path(slug)?;
    Ok(BookItem {
        key: format!("{lang}/{kind}/{slug}"),
        title: row["name"].as_str().ok_or(INVALID)?.into(),
        author: row["author_name"]
            .as_str()
            .or_else(|| row["author"]["name"].as_str())
            .map(String::from),
        cover_url: row["cover"]
            .as_str()
            .and_then(|v| SITE.image(&format!("/storage/{v}")).ok()),
    })
}

fn project(key: &str) -> ResultOf<Value> {
    let id = key
        .rsplit_once('_')
        .ok_or(DENIED)?
        .1
        .parse::<u64>()
        .map_err(|_| DENIED)?;
    let mut data = api(&format!("project/{id}"))?;
    let row = data["project"].take();
    if row["id"] != id || item(&row)?.key != key {
        return Err(DENIED.into());
    }
    Ok(row)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        [LANGUAGE, TYPE, SORT, CATEGORY, GENRE, STATUS, FORMAT]
            .iter()
            .map(|s| s.definition())
            .collect()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or(SITE.lang)
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(fields)?.unwrap_or("fr");
        let order = match listing {
            "popular" => "popular",
            "latest" => "recent",
            _ => SORT.selected(fields)?.unwrap_or("popular"),
        };
        let mut routes = vec![];
        if !q.is_empty() {
            routes.push(format!("search?q={}&c=project&page={page}", enc(q)));
        } else {
            let selected = if listing == "search" {
                TYPE.selected(fields)?.unwrap_or("")
            } else {
                ""
            };
            for ty in ["pro", "starter"] {
                if !selected.is_empty() && ty != selected {
                    continue;
                }
                let mut route = format!("project/{ty}?{order}=1&lang={lang}&page={page}");
                if listing == "search" {
                    for filter in [CATEGORY, GENRE, STATUS, FORMAT] {
                        if let Some(v) = filter.selected(fields)?.filter(|v| !v.is_empty()) {
                            route.push_str(&format!("&{}={}", filter.id, enc(v)));
                        }
                    }
                }
                routes.push(route);
            }
        }
        let mut data = vec![];
        let mut has_next_page = false;
        for path in routes {
            let result = api(&path)?;
            has_next_page |= result["next_page_url"].is_string();
            for v in result["data"].as_array().ok_or(INVALID)? {
                if v["lang"] == lang && v["category"] != "novel" {
                    data.push((
                        v["updated_at"].as_str().unwrap_or_default().to_owned(),
                        item(v)?,
                    ));
                }
            }
        }
        if order == "recent" && q.is_empty() {
            data.sort_by(|a, b| b.0.cmp(&a.0));
        }
        Ok(BookPage {
            books: data.into_iter().map(|v| v.1).collect(),
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = project(key)?;
        let book = item(&row)?;
        Ok(BookDetails {
            key: key.into(),
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            description: row["description"].as_str().map(String::from),
            status: row["status"].as_str().map(String::from),
            genres: row["genre"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(String::from)
                .collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = project(key)?;
        let id = row["id"].as_u64().ok_or(INVALID)?;
        if !row["chapter_mode"].as_bool().ok_or(INVALID)? {
            return Ok(vec![ChapterItem {
                key: chapter_key(key, &format!("p-{id}")),
                title: "Chapter".into(),
                number: Some(1.0),
                date_upload: None,
            }]);
        }
        let mut items = vec![];
        for page in 1..=8u64 {
            let result = api(&format!("project/{id}/chapters?page={page}"))?;
            let count = result["per_page"]
                .as_u64()
                .filter(|n| *n > 0)
                .ok_or(INVALID)?;
            let total = result["total"].as_u64().ok_or(INVALID)?;
            for c in result["data"].as_array().ok_or(INVALID)? {
                if c.get("coins")
                    .is_some_and(|price| price.as_u64() != Some(0))
                {
                    continue;
                }
                let chapter = c["id"].as_u64().ok_or(INVALID)?;
                let n = c["number"].as_f64().ok_or(INVALID)?;
                let mut title = format!("Chapter {n}");
                if let Some(label) = c["title"].as_str().filter(|s| !s.trim().is_empty()) {
                    title.push_str(&format!(": {label}"));
                }
                items.push(ChapterItem {
                    key: chapter_key(key, &format!("c-{chapter}")),
                    title,
                    number: Some(n as f32),
                    date_upload: None,
                });
            }
            if page >= total.div_ceil(count) {
                return Ok(items);
            }
        }
        Err(LIMIT.into())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let (kind, id) = part
            .split_once("/chapter/")
            .and_then(|v| v.1.split_once('-'))
            .ok_or(DENIED)?;
        let owner = match kind {
            "p" => "project",
            "c" => "chapter",
            _ => return Err(DENIED.into()),
        };
        let result = api(&format!("{owner}/{id}/pages"))?;
        result["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|page| {
                let id = page["id"].as_u64().ok_or(INVALID)?;
                Ok(format!("{}/api/page/{id}", SITE.base()))
            })
            .collect()
    }
}
