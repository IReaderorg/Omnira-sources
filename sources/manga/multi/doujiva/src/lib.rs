//! Doujiva, upstream attribution in NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::simple::encode_query_component as enc;
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.multi.doujiva",
    name: "Doujiva",
    lang: "multi",
    kind: "manga",
    origins: &["https://doujiva.com", "https://cdn.doujiva.com"],
    description: "Mature public editions and their ordered chapters.",
    nsfw: true,
    latest: true,
    direction: "rtl",
};
#[derive(Default)]
struct Provider;

fn api(route: &str) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    let raw = get(&format!("{}/api/v1/{route}", SITE.base()))?;
    let data: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    if data["ok"] != true {
        return Err("source.unavailable".into());
    }
    Ok(data)
}
fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn item(row: &Value) -> ResultOf<BookItem> {
    let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
    let lang = row["language"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 16
                && s.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
        })
        .unwrap_or("multi");
    Ok(BookItem {
        key: format!("{lang}/{id}"),
        title: row["title"].as_str().ok_or(INVALID)?.into(),
        author: None,
        cover_url: row["coverUrl"].as_str().and_then(|v| SITE.image(v).ok()),
    })
}
fn manga(key: &str) -> ResultOf<Value> {
    let id = slug(key.split_once('/').ok_or(DENIED)?.1)?;
    let mut result = api(&format!("manga/{id}"))?;
    let row = result["data"].take();
    if item(&row)?.key != key {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn tags(row: &Value, kinds: &[&str]) -> Vec<String> {
    let mut names = vec![];
    for tag in row["tags"].as_array().into_iter().flatten() {
        if tag["category"].as_str().is_some_and(|c| kinds.contains(&c))
            && let Some(name) = tag["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            && !names.iter().any(|v| v == name)
        {
            names.push(name.to_string());
        }
    }
    names
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn browse(&self, listing: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let route = match listing {
            "popular" => "manga?sort=popular-today".to_string(),
            "latest" => "manga?sort=newest".to_string(),
            "search" if q.is_empty() => {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            "search" => format!("search?q={}", enc(q)),
            _ => return Err(UNSUPPORTED.into()),
        };
        let result = api(&format!("{route}&page={page}&limit=24"))?;
        let mut books = vec![];
        for row in result["data"].as_array().ok_or(INVALID)? {
            if ["title", "slug"]
                .iter()
                .any(|k| row[*k].as_str().is_none_or(|s| s.trim().is_empty()))
            {
                continue;
            }
            books.push(item(row)?);
        }
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) < result["meta"]["totalPages"].as_u64().unwrap_or(1),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = manga(key)?;
        let book = item(&row)?;
        let authors = tags(&row, &["ARTIST", "GROUP"]);
        let mut lines = vec![];
        if let Some(s) = row["description"].as_str() {
            lines.push(s.to_string());
        }
        for (name, label) in [
            ("language", "Language"),
            ("mediaType", "Type"),
            ("sourceName", "Source"),
        ] {
            if let Some(v) = row[name].as_str().filter(|s| !s.trim().is_empty()) {
                lines.push(format!("{label}: {v}"));
            }
        }
        if let Some(n) = row["pageCount"].as_u64().filter(|n| *n > 0) {
            lines.push(format!("Pages: {n}"));
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            genres: tags(&row, &["TAG", "PARODY"]),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            description: (!lines.is_empty()).then(|| lines.join("\n")),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = manga(key)?;
        row["chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .rev()
            .map(|c| {
                let id = slug(c["id"].as_str().ok_or(INVALID)?)?;
                let n = c["number"].as_f64().ok_or(INVALID)?;
                let mut title = format!("Chapter {n}");
                if let Some(s) = c["title"].as_str().filter(|s| !s.trim().is_empty()) {
                    title.push_str(&format!(" - {s}"));
                }
                Ok(ChapterItem {
                    key: chapter_key(key, id),
                    title,
                    number: Some(n as f32),
                    date_upload: None,
                })
            })
            .collect()
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let id = key.split_once('/').ok_or(DENIED)?.1;
        let chapter = part.rsplit('/').next().ok_or(INVALID)?;
        let result = api(&format!("manga/{id}/chapters/{chapter}"))?;
        result["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| SITE.image(v["imageUrl"].as_str().ok_or(INVALID)?))
            .collect()
    }
}

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
