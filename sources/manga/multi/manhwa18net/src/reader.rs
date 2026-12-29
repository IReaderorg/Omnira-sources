//! Keiyoushi src/all/manhwa18net, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Latest updates", "update"),
        ("Most viewed", "top"),
        ("Most liked", "like"),
        ("Newest", "new"),
    ],
};
const STATES: &[(&str, &str)] = &[
    ("Ongoing", "Ongoing"),
    ("Onhold", "On Hold"),
    ("completed", "Completed"),
];

fn props(route: &str) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&get(&format!("{}/{route}", SITE.base()))?)?;
    let data = doc
        .select_first("#app")?
        .and_then(|a| a.attr("data-page"))
        .ok_or(INVALID)?;
    let mut value: Value = serde_json::from_str(&data).map_err(|_| INVALID)?;
    if !value["props"].is_object() {
        return Err(INVALID.into());
    }
    Ok(value["props"].take())
}
fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn series(key: &str) -> ResultOf<Value> {
    let data = props(&format!("manga/{}", slug(key)?))?;
    if data["manga"]["slug"] != key {
        return Err(DENIED.into());
    }
    Ok(data)
}
fn book(row: &Value) -> ResultOf<BookItem> {
    let key = slug(row["slug"].as_str().ok_or(INVALID)?)?.into();
    let title = row["name"].as_str().ok_or(INVALID)?.into();
    let cover_url = row["cover_url"]
        .as_str()
        .or_else(|| row["thumb_url"].as_str())
        .and_then(|v| links::absolute(&SITE, "", v).ok());
    Ok(BookItem {
        key,
        title,
        cover_url,
        author: None,
    })
}
fn names(rows: &Value) -> Vec<String> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(String::from))
        .collect()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, _: &'a str) -> &'a str {
        "en"
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut filters = vec![SORT.definition()];
        for (id, label) in STATES {
            filters.push(FilterDef::Toggle {
                id: (*id).into(),
                label: (*label).into(),
                default: false,
            });
        }
        filters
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
        let url = if listing == "search" {
            let mut route = if q.is_empty() {
                "manga-list?".into()
            } else {
                format!("tim-kiem?q={}&", enc(q))
            };
            let sort = SORT.selected(fields)?.unwrap_or("update");
            route.push_str(&format!("page={page}&sort={sort}"));
            for (id, _) in STATES {
                if fields.iter().any(|f| f.id == *id && f.value == "true") {
                    route.push_str(&format!("&{id}=1"));
                }
            }
            route
        } else {
            let sort = if listing == "popular" {
                "top"
            } else {
                "update"
            };
            format!("manga-list?sort={sort}&page={page}")
        };
        let data = props(&url)?;
        let list = ["paginate", "popularManga", "mangas", "latestManhwaMain"]
            .iter()
            .find_map(|s| data.get(*s).filter(|v| v.is_object()))
            .ok_or(INVALID)?;
        let books = list["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(book)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: list["next_page_url"].is_string(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = series(key)?;
        let row = &data["manga"];
        let book = book(row)?;
        let authors = names(&row["artists"]);
        let description = row["pilot"]
            .as_str()
            .or_else(|| row["description"].as_str())
            .map(Node::parse)
            .transpose()?
            .map(|v| v.text());
        let status = match row["status_id"].as_u64() {
            Some(0) => Some("Ongoing".into()),
            Some(1 | 2) => Some("Completed".into()),
            _ => None,
        };
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            status,
            description,
            genres: names(&row["genres"]),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        series(key)?["chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .rev()
            .map(|c| {
                let id = slug(c["slug"].as_str().ok_or(INVALID)?)?;
                Ok(ChapterItem {
                    key: chapter_key(key, id),
                    title: c["name"].as_str().ok_or(INVALID)?.into(),
                    number: None,
                    date_upload: None,
                })
            })
            .collect()
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let chapter = part.rsplit('/').next().ok_or(DENIED)?;
        let data = props(&format!("manga/{key}/{chapter}"))?;
        let doc = Node::parse(data["chapterContent"].as_str().ok_or(INVALID)?)?;
        let mut urls = vec![];
        for img in doc.select("img")? {
            if let Some(value) = ["src", "data-src", "data-lazy-src"]
                .iter()
                .find_map(|k| img.attr(k).filter(|s| !s.trim().is_empty()))
            {
                urls.push(links::absolute(&SITE, "", &value)?);
            }
        }
        Ok(urls)
    }
}
