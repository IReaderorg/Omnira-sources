//! Keiyoushi src/all/cinblue, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("All", "all"),
        ("English", "en"),
        ("日本語", "ja"),
        ("中文", "zh"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Popular today", "popular-today"),
        ("Popular this week", "popular-weekly"),
        ("Popular all time", "popular"),
        ("Recent", "date"),
    ],
};
fn language(lang: &str) -> ResultOf<&'static str> {
    match lang {
        "all" => Ok(""),
        "en" => Ok("english"),
        "ja" => Ok("japanese"),
        "zh" => Ok("chinese"),
        _ => Err(DENIED.into()),
    }
}
fn fetch(path: &str) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    serde_json::from_str(&get(&format!("{}/api/v6/{path}", SITE.origins[1]))?)
        .map_err(|_| INVALID.into())
}
fn title(row: &Value) -> ResultOf<String> {
    ["english", "japanese", "pretty"]
        .iter()
        .find_map(|k| row["title"][*k].as_str().filter(|s| !s.trim().is_empty()))
        .map(String::from)
        .ok_or_else(|| INVALID.into())
}
fn tags(row: &Value, kind: &str) -> Vec<String> {
    row["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["type"] == kind)
        .filter_map(|t| t["name"].as_str().map(String::from))
        .collect()
}
fn book(key: &str) -> ResultOf<Value> {
    let (code, id) = key.split_once('/').ok_or(DENIED)?;
    let name = language(code)?;
    let id = id.parse::<u64>().map_err(|_| DENIED)?;
    let row = fetch(&format!("book/{id}"))?;
    if row["id"] != id || (!name.is_empty() && !tags(&row, "language").iter().any(|s| s == name)) {
        return Err(DENIED.into());
    }
    Ok(row)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/')
            .next()
            .filter(|s| matches!(*s, "ja" | "zh" | "en"))
            .unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition(), SORT.definition()]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let lang = LANGUAGE.selected(fields)?.unwrap_or("all");
        let name = language(lang)?;
        let mut terms = q.to_string();
        if !name.is_empty() {
            if !terms.is_empty() {
                terms.push(' ');
            }
            terms.push_str(&format!("language:\"{name}\""));
        }
        if terms.is_empty() {
            terms.push('-');
        }
        if matches!(terms.as_str(), "." | "..") {
            return Err(INVALID.into());
        }
        let sort = match listing {
            "popular" => "popular-today",
            "latest" => "date",
            _ => SORT.selected(fields)?.unwrap_or("popular-today"),
        };
        let result = fetch(&format!("search/{}/{page}/{sort}", enc(&terms)))?;
        let mut books = vec![];
        for row in result["result"].as_array().ok_or(INVALID)? {
            let id = row["id"].as_u64().ok_or(INVALID)?;
            books.push(BookItem {
                key: format!("{lang}/{id}"),
                title: title(row)?,
                author: None,
                cover_url: row["cover"]["t"].as_str().and_then(|v| SITE.image(v).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) < result["num_pages"].as_u64().ok_or(INVALID)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = book(key)?;
        let mut names = tags(&row, "artist");
        if names.is_empty() {
            names = tags(&row, "group");
        }
        let mut lines = vec![];
        for field in ["parody", "character", "group", "language", "category"] {
            let values = tags(&row, field);
            if !values.is_empty() {
                lines.push(format!("{field}: {}", values.join(", ")));
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: title(&row)?,
            author: (!names.is_empty()).then(|| names.join(", ")),
            description: (!lines.is_empty()).then(|| lines.join("\n")),
            status: Some("Completed".into()),
            genres: tags(&row, "tag"),
            cover_url: row["images"]["cover"]["t"]
                .as_str()
                .and_then(|v| SITE.image(v).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = book(key)?;
        let value = &row["upload_date"];
        let date_upload = value
            .as_i64()
            .or_else(|| value.as_str()?.parse().ok())
            .and_then(|t| {
                if t < 10_000_000_000 {
                    t.checked_mul(1000)
                } else {
                    Some(t)
                }
            });
        Ok(vec![ChapterItem {
            key: chapter_key(key, "volume"),
            title: "Chapter".into(),
            number: Some(1.0),
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "volume") {
            return Err(DENIED.into());
        }
        let row = book(key)?;
        let pages = row["images"]["pages"].as_array().ok_or(INVALID)?;
        if row["num_pages"].as_u64() != Some(pages.len() as u64) {
            return Err(INVALID.into());
        }
        pages
            .iter()
            .map(|p| SITE.image(p["t"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
