//! Komix public page data. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.komix",
    name: "Komix",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    origins: &["https://komix.to"],
    nsfw: true,
    latest: true,
    description: "Komix editions and group-specific chapter lists.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Most Popular", ""),
        ("Latest Update", "date"),
        ("Recently Added", "new"),
        ("Highest Rated", "rating"),
        ("A → Z", "az"),
        ("Z → A", "za"),
        ("Best match", "relevance"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Any", ""),
        ("Releasing", "ongoing"),
        ("Completed", "completed"),
        ("On Hiatus", "hiatus"),
        ("Cancelled", "dropped"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("Any", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
    ],
};
#[derive(Default)]
struct Provider;

fn data(path: &str) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    let value = get(&format!("{}/api/page-data/{path}", SITE.base()))?;
    serde_json::from_str(&value).map_err(|_| INVALID.into())
}
fn slug(id: &str) -> ResultOf<&str> {
    safe_path(id)?;
    if id.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn item(row: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: slug(row["slug"].as_str().ok_or(INVALID)?)?.to_string(),
        title: row["title"].as_str().ok_or(INVALID)?.trim().to_string(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["cover_image"]
            .as_str()
            .and_then(|s| links::absolute(&SITE, "", s).ok()),
    })
}
fn work(key: &str) -> ResultOf<Value> {
    let data = data(&format!("title/{}", slug(key)?))?;
    if data["manga"]["slug"] != key {
        return Err(DENIED.into());
    }
    Ok(data)
}
fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let value = work(key)?;
    let mut rows = vec![];
    for c in value["chapters"].as_array().ok_or(INVALID)? {
        let n = c["chapter_number"].as_f64().ok_or(INVALID)?;
        let mut title = c["title"].as_str().ok_or(INVALID)?.to_string();
        let mut path = n.to_string();
        let mut id = path.clone();
        if let Some(group) = c["group"].as_str() {
            path.push_str(&format!("?group={}", enc(group)));
            id.push_str(&format!("~{}", enc(group)));
            if !group.is_empty() && group != "(none)" {
                title.push_str(&format!(" [{group}]"));
            }
        }
        let date_upload = c["release_date"]
            .as_str()
            .or_else(|| c["created_at"].as_str())
            .and_then(time::timestamp);
        rows.push((
            ChapterItem {
                key: chapter_key(key, &id),
                title,
                number: Some(n as f32),
                date_upload,
            },
            path,
        ));
    }
    Ok(rows)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            FilterDef::Text {
                id: "genre".into(),
                label: "Genre".into(),
            },
            STATUS.definition(),
            TYPE.definition(),
        ]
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
        let mut args = vec![];
        if !q.is_empty() {
            args.push(format!("q={}", enc(q)));
        }
        if listing == "latest" {
            args.push("sort=date".into());
        }
        if listing == "search" {
            if let Some(sort) = SORT.selected(fields)?.filter(|s| !s.is_empty()) {
                args.push(format!("sort={sort}"));
            }
            if let Some(tag) = fields
                .iter()
                .find(|v| v.id == "genre" && !v.value.trim().is_empty())
            {
                let genres = data("browse")?;
                let genre = genres["allGenres"]
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .find(|v| {
                        ["name", "slug"].iter().any(|k| {
                            v[*k]
                                .as_str()
                                .is_some_and(|s| s.eq_ignore_ascii_case(tag.value.trim()))
                        })
                    })
                    .ok_or(INVALID)?;
                args.push(format!(
                    "genre={}",
                    enc(genre["slug"].as_str().ok_or(INVALID)?)
                ));
            }
            for filter in [STATUS, TYPE] {
                if let Some(v) = filter.selected(fields)?.filter(|s| !s.is_empty()) {
                    args.push(format!("{}={v}", filter.id));
                }
            }
        }
        if page > 1 {
            args.push(format!("page={page}"));
        }
        let route = if args.is_empty() {
            "browse".to_string()
        } else {
            format!("browse?{}", args.join("&"))
        };
        let result = data(&route)?;
        let count = result["totalCount"].as_u64().ok_or(INVALID)?;
        let current = result["page"].as_u64().ok_or(INVALID)?;
        let books = result["results"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(item)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: current.saturating_mul(60) < count,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let value = work(key)?;
        let row = &value["manga"];
        let book = item(row)?;
        let mut genres = vec![];
        if let Some(t) = row["type"].as_str() {
            genres.push(t.to_string());
        }
        for genre in row["genres"].as_array().into_iter().flatten() {
            if let Some(s) = genre["name"].as_str()
                && !genres.iter().any(|v| v == s)
            {
                genres.push(s.to_string());
            }
        }
        let mut lines = vec![];
        if let Some(d) = row["description"].as_str() {
            lines.push(d.to_string());
        }
        if let Some(artist) = row["artist"].as_str() {
            lines.push(format!("Art by {artist}"));
        }
        let alts = row["alternative_titles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        if !alts.is_empty() {
            lines.push(alts.join(", "));
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            genres,
            description: (!lines.is_empty()).then(|| lines.join("\n\n")),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, path) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let result = data(&format!("chapter/{key}/{path}"))?;
        result["chapter"]["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| {
                // The site's own image endpoint accepts the public page identifier unchanged.
                let reference = v["enc"].as_str().filter(|s| !s.is_empty()).ok_or(INVALID)?;
                SITE.image(&format!("/api/images?t={}", enc(reference)))
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
