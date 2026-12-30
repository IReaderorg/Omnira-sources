//! Cyrisia public comics only. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.cyrisia",
    name: "Cyrisia",
    lang: "en",
    origins: &["https://cyrisia.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Cyrisia public comic shelf and chapter pages.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Popularity", "rank"),
        ("Views this week", "week"),
        ("Views", "views"),
        ("Bookmarks", "favorites"),
        ("Last update", "updated"),
        ("Chapters", "count"),
        ("Title", "title"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Any", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};
#[derive(Default)]
struct Provider;
fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}
fn api(path: &str) -> ResultOf<Value> {
    json(&get(&format!("{}/api/{path}", SITE.base()))?)
}
fn title(name: &str) -> &str {
    name.strip_suffix(" (Comic)")
        .or_else(|| name.strip_suffix(" (Manga)"))
        .unwrap_or(name)
}
fn genres(meta: &Value) -> impl Iterator<Item = &str> {
    meta["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}
fn status(meta: &Value) -> Option<&str> {
    meta["status"]
        .as_str()
        .or_else(|| meta["publication_status"].as_str())
}
fn available(meta: &Value) -> bool {
    meta.is_object()
        && meta
            .get("genres")
            .is_none_or(|v| v.as_array().is_some_and(|v| v.iter().all(Value::is_string)))
        && !genres(meta).any(|s| {
            s.trim_start().to_lowercase().starts_with("loli")
                || s.trim_start().to_lowercase().starts_with("shota")
        })
}
fn segment(raw: &str) -> ResultOf<String> {
    if raw.trim().is_empty()
        || raw.len() > 240
        || raw.contains(['\\', '/', '#'])
        || matches!(raw, "." | "..")
    {
        return Err(DENIED.into());
    }
    Ok(enc(raw))
}
fn series(key: &str) -> ResultOf<(Node, Value)> {
    let name = segment(key)?;
    let meta = api(&format!("metadata?series={name}"))?;
    if !available(&meta) {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&get(&format!("{}/series/{name}", SITE.base()))?)?;
    if doc.select_first(".skind-comic")?.is_none() {
        return Err(UNSUPPORTED.into());
    }
    Ok((doc, meta))
}
fn date(raw: &str) -> Option<i64> {
    let mut words = raw.split_whitespace();
    let month = words.next()?;
    let day = words.next()?.trim_end_matches(',');
    let year = words.next()?;
    time::timestamp(&format!("Day, {day} {month} {year} 00:00:00 GMT"))
}
fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            FilterDef::Toggle {
                id: "ascending".into(),
                label: "Ascending".into(),
                default: false,
            },
            STATUS.definition(),
            FilterDef::Text {
                id: "genres".into(),
                label: "Genres, prefix exclusions with -".into(),
            },
        ]
    }
    fn browse(&self, listing: &str, q: &str, p: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        let start = (p.checked_sub(1).ok_or(INVALID)? as usize)
            .checked_mul(100)
            .ok_or(LIMIT)?;
        let shelf = api("bookshelf")?;
        let map = api("metadata-all")?;
        let fields = if listing == "search" { fields } else { &[] };
        let field = |id: &str| {
            fields
                .iter()
                .find(|v| v.id == id)
                .map(|v| v.value.as_str())
                .unwrap_or("")
        };
        let sort = if listing == "latest" {
            "updated"
        } else {
            SORT.selected(fields)?.unwrap_or("rank")
        };
        let filter = STATUS.selected(fields)?.unwrap_or("");
        let needle = fold(q);
        let mut list = vec![];
        for (rank, row) in shelf.as_array().ok_or(INVALID)?.iter().enumerate() {
            if row["kind"] != "comic" {
                continue;
            }
            let name = row["name"].as_str().ok_or(INVALID)?;
            let meta = &map[name];
            if !available(meta)
                || (!filter.is_empty()
                    && !status(meta).is_some_and(|s| s.eq_ignore_ascii_case(filter)))
            {
                continue;
            }
            let title = title(name);
            let aliases = meta["aliases"].as_str().unwrap_or("").split(", ");
            if !std::iter::once(title).chain(aliases).any(|s| {
                if needle.is_empty() {
                    s.to_lowercase().contains(&q.to_lowercase())
                } else {
                    fold(s).contains(&needle)
                }
            }) {
                continue;
            }
            if !field("genres")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .all(|s| {
                    let excluded = s.starts_with('-');
                    genres(meta).any(|g| g.eq_ignore_ascii_case(s.trim_start_matches('-')))
                        != excluded
                })
            {
                continue;
            }
            let weight = if sort == "rank" {
                u64::MAX - rank as u64
            } else {
                row[sort].as_u64().unwrap_or(0)
            };
            list.push((weight, title.to_lowercase(), row));
        }
        list.sort_by(|a, b| {
            if sort == "title" {
                b.1.cmp(&a.1)
            } else {
                b.0.cmp(&a.0)
            }
        });
        if field("ascending") == "true" {
            list.reverse();
        }
        let has_next_page = list.len().saturating_sub(start) > 100;
        let mut books = vec![];
        for (_, _, row) in list.into_iter().skip(start).take(100) {
            let name = row["name"].as_str().ok_or(INVALID)?;
            let cover_url = row["epubs"][0].as_str().and_then(|v| {
                SITE.image(&format!("/api/cover?series={}&v={}", enc(name), enc(v)))
                    .ok()
            });
            books.push(BookItem {
                key: name.into(),
                title: title(name).into(),
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (doc, m) = series(key)?;
        Ok(BookDetails {
            key: key.into(),
            title: title(key).into(),
            author: None,
            status: status(&m).map(String::from),
            genres: genres(&m).map(String::from).collect(),
            description: m["synopsis"].as_str().map(String::from),
            cover_url: doc
                .select_first(".sh-cover")?
                .and_then(|n| SITE.image(&n.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (doc, _) = series(key)?;
        let raw = doc.select_first("#ch-data")?.ok_or(DENIED)?.outer_html();
        let rows = json(
            raw.split_once('>')
                .and_then(|v| v.1.rsplit_once("</"))
                .ok_or(INVALID)?
                .0,
        )?;
        let mut result = vec![];
        for row in rows["rows"].as_array().ok_or(INVALID)? {
            let file = row[0].as_str().ok_or(INVALID)?;
            segment(file)?;
            result.push(ChapterItem {
                key: chapter_key(key, file),
                title: row[1].as_str().ok_or(INVALID)?.into(),
                number: None,
                date_upload: row[2].as_str().and_then(date),
            });
        }
        Ok(result)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let file = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let data = api(&format!(
            "comic/pages?series={}&v={}",
            segment(key)?,
            segment(file)?
        ))?;
        if !data["error"].is_null() {
            return Err("source.unavailable".into());
        }
        data["urls"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| SITE.image(v.as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
