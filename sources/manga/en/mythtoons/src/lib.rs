//! Myth Toons anonymous illustrated catalog. See NOTICE.
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, templates::catalog::Select};
use serde_json::Value;
use std::collections::BTreeMap;

static SITE: Site = Site {
    id: "org.omnira.en.mythtoons",
    name: "Myth Toons",
    lang: "en",
    origins: &["https://mythtoons.org"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Myth Toons illustrated series and public chapters.",
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
    ],
};
#[derive(Default)]
struct Provider;
fn slug(id: &str) -> ResultOf<&str> {
    safe_path(id)?;
    if id.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn model(path: &str, name: &str) -> ResultOf<Value> {
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    let mut data = Models::document(&doc)?.select(|v| v.get(name).is_some())?;
    Ok(data[name].take())
}
fn details(key: &str) -> ResultOf<Value> {
    let row = model(&format!("manga/{}", slug(key)?), "dataDetails")?;
    if row["id"] != key || row["contentKind"] == "novel" {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn catalog(endpoint: &str) -> ResultOf<Vec<Value>> {
    serde_json::from_str(&get(&format!("{}/api/{endpoint}", SITE.base()))?)
        .map_err(|_| INVALID.into())
}
fn item(row: &Value) -> ResultOf<BookItem> {
    let key = slug(row["id"].as_str().ok_or(INVALID)?)?.into();
    let cover_url = row["cover"]
        .as_str()
        .and_then(|v| links::absolute(&SITE, "", v).ok());
    let author = row["author"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && *s != "N/A")
        .map(String::from);
    Ok(BookItem {
        key,
        title: row["title"].as_str().ok_or(INVALID)?.trim().into(),
        author,
        cover_url,
    })
}
fn genres(v: &Value) -> impl Iterator<Item = &str> {
    v["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}
fn open(v: &Value) -> bool {
    v.get("isLocked").is_none_or(|v| v.as_bool() == Some(false))
}
fn date(raw: &str) -> Option<i64> {
    if let Some(ms) = time::timestamp(raw) {
        return Some(ms);
    }
    let (calendar, clock) = raw.split_once(", ")?;
    let mut date = calendar.split('-');
    let (day, month, year) = (date.next()?, date.next()?, date.next()?);
    let (clock, half) = clock.split_once(' ')?;
    let (hour, min) = clock.split_once(':')?;
    let hour = hour.parse::<u8>().ok()?;
    if !(1..=12).contains(&hour) {
        return None;
    }
    let hh = hour % 12
        + match half.to_ascii_lowercase().as_str() {
            "pm" => 12,
            "am" => 0,
            _ => return None,
        };
    time::timestamp(&format!("{year}-{month}-{day}T{hh:02}:{min}:00Z"))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            STATUS.definition(),
            FilterDef::Text {
                id: "genre".into(),
                label: "Genre".into(),
            },
        ]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let offset = (page.checked_sub(1).ok_or(INVALID)? as usize)
            .checked_mul(50)
            .ok_or(LIMIT)?;
        let mut list = if listing == "latest" {
            catalog(&format!("manga-list?limit=51&offset={offset}"))?
        } else {
            catalog("manga-list")?
        };
        let more = list.len() > 50;
        if listing == "latest" {
            list.truncate(50);
        }
        list.retain(|v| v["contentKind"] != "novel");
        if listing == "popular" {
            let mut views = BTreeMap::new();
            for v in catalog("manga-views?limit=1000&orderBy=view_count")? {
                views.insert(
                    v["id"].as_str().ok_or(INVALID)?.to_string(),
                    v["viewCount"].as_u64().ok_or(INVALID)?,
                );
            }
            list.sort_by_key(|v| {
                std::cmp::Reverse(
                    views
                        .get(v["id"].as_str().unwrap_or(""))
                        .copied()
                        .unwrap_or(0),
                )
            });
        }
        if listing == "search" {
            let status = STATUS.selected(fields)?.unwrap_or("");
            let genre = fields
                .iter()
                .find(|v| v.id == "genre")
                .map(|v| v.value.trim())
                .unwrap_or("");
            let needle = q.to_lowercase();
            list.retain(|v| {
                v["title"]
                    .as_str()
                    .is_some_and(|t| t.to_lowercase().contains(&needle))
                    && (status.is_empty()
                        || v["status"]
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(status)))
                    && (genre.is_empty() || genres(v).any(|s| s.eq_ignore_ascii_case(genre)))
            });
        }
        let start = if listing == "latest" { 0 } else { offset };
        let has_next_page = if listing == "latest" {
            more
        } else {
            list.len().saturating_sub(start) > 50
        };
        let books = list
            .iter()
            .skip(start)
            .take(50)
            .map(item)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = details(key)?;
        let b = item(&row)?;
        let description = ["description", "alternativeTitle"]
            .into_iter()
            .filter_map(|k| row[k].as_str())
            .collect::<Vec<_>>()
            .join("\n\n");
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: b.author,
            cover_url: b.cover_url,
            description: Some(description),
            status: row["status"].as_str().map(String::from),
            genres: genres(&row).map(String::from).collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = details(key)?;
        let mut out = vec![];
        for v in row["chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter(|v| open(v))
        {
            let id = slug(v["id"].as_str().ok_or(INVALID)?)?;
            out.push(ChapterItem {
                key: chapter_key(key, id),
                title: v["title"].as_str().ok_or(INVALID)?.into(),
                number: v["number"].as_f64().map(|v| v as f32),
                date_upload: v["addedAt"].as_str().and_then(date),
            });
        }
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let data = model(&format!("read/{id}"), "dataRead")?;
        if data["mangaId"] != key || !open(&data) {
            return Err(DENIED.into());
        }
        data["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| links::absolute(&SITE, "", p.as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
