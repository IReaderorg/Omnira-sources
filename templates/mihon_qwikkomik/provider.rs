//! Keiyoushi QwikKomik.kt and QwikDataDto. The ordered page map requires
//! serde_json preserve_order. Traverse only requested references, never expand
//! the graph recursively, and keep unapproved target URLs out of proxy requests.
use crate::{LIST, ORIGINS, SINGLE_ROUTE, SITE, STATUSES, TYPES, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: STATUSES,
};

pub fn filters() -> Vec<FilterDef> {
    let mut filters = vec![
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
        FilterDef::Select {
            id: "type".into(),
            label: "Type".into(),
            options: std::iter::once("All".to_string())
                .chain(TYPES.iter().map(|s| s.to_string()))
                .collect(),
        },
    ];
    if STATUSES.len() > 1 {
        filters.push(STATUS.definition());
    }
    filters
}

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty()
        || s.len() > 256
        || !s.chars().all(|c| c.is_alphanumeric() || "-_%".contains(c))
        || ["%2e", "%2f", "%5c", "%25"]
            .iter()
            .any(|tag| s.to_lowercase().contains(tag))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}

fn route(kind: &str) -> String {
    if SINGLE_ROUTE {
        "manhwa".to_string()
    } else {
        kind.to_lowercase()
    }
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (kind, id) = path.split_once('/').ok_or(DENIED)?;
    if !TYPES.iter().any(|t| route(t) == kind) {
        return Err(DENIED.into());
    }
    slug(id).map(|_| ())
}

#[path = "table.rs"]
mod table;
use table::Table;

impl Table {
    fn load(path: &str, page: Option<u32>) -> ResultOf<Self> {
        let query = page.map(|n| format!("?page={n}")).unwrap_or_default();
        Self::decode(json(&format!("{SITE}/{path}q-data.json{query}"))?)
    }

    fn card(&self, row: &Value) -> ResultOf<BookItem> {
        let title = self.text(row, "title").ok_or(BAD)?;
        let path = format!(
            "{}/{}",
            route(self.text(row, "type").ok_or(BAD)?),
            slug(self.text(row, "slug").ok_or(BAD)?)?
        );
        validate(&path)?;
        let poster = self.text(row, "poster").and_then(|s| s.split('?').next());
        book(&path, title, poster)
    }

    fn series(&self, path: &str) -> ResultOf<&Value> {
        let row = self
            .loaders()?
            .into_iter()
            .find(|r| r.get("slug").is_some())
            .ok_or(BAD)?;
        if self.card(row)?.key != format!("{SITE}/{path}") {
            return Err(DENIED.into());
        }
        Ok(row)
    }
}

fn filter_route(filters: &[FilterValue]) -> ResultOf<String> {
    if let Some(f) = filters
        .iter()
        .find(|f| f.id == "genre" && !f.value.trim().is_empty())
    {
        let table = Table::load("tax/genre/", None)?;
        for loader in table.loaders()?.into_iter().filter(|v| v.is_array()) {
            for r in array(loader)? {
                let row = table.at(r)?;
                if table.text(row, "name") == Some(f.value.trim()) {
                    return Ok(format!(
                        "tax/genre/{}",
                        slug(table.text(row, "slug").ok_or(BAD)?)?
                    ));
                }
            }
        }
        return Err(UNSUPPORTED.into());
    }
    if let Some(f) = filters.iter().find(|f| f.id == "type" && f.value != "All") {
        return Ok(format!("type/{}", encode(&f.value.to_lowercase())));
    }
    Ok(STATUS
        .selected(filters)?
        .filter(|s| !s.is_empty())
        .unwrap_or(LIST)
        .into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = raw.split('/').take(2).collect::<Vec<_>>().join("/");
        validate(&path)?;
        if n == 1 {
            let table = Table::load(&format!("{path}/"), None)?;
            books.push(table.card(table.series(&path)?)?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let path = match mode {
        "popular" => "popular/".into(),
        "latest" => String::new(),
        _ if !q.is_empty() => format!("search/{}/", encode(q)),
        _ => format!("{}/", filter_route(filters)?),
    };
    let table = Table::load(&path, Some(n))?;
    let loaders = table.loaders()?;
    if let Some(page) = loaders.iter().find(|r| r.get("totalPages").is_some()) {
        for r in array(table.at(&page["items"])?)? {
            books.push(table.card(table.at(r)?)?);
        }
        let total = table.at(&page["totalPages"])?.as_u64().ok_or(BAD)?;
        return Ok(BookPage {
            books,
            has_next_page: u64::from(n) < total,
        });
    }
    for loader in loaders.into_iter().filter(|v| v.is_array()) {
        for index in array(loader)? {
            let mut row = table.at(index)?;
            if let Some(r) = row.get("komik") {
                row = table.at(r)?;
            }
            if table.text(row, "slug").is_some_and(|s| !s.is_empty()) {
                if books.len() >= 512 {
                    return Err(LIMIT.into());
                }
                books.push(table.card(row)?);
            }
        }
    }
    Ok(BookPage {
        has_next_page: books.len() >= n as usize * 18,
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let table = Table::load(&format!("{path}/"), None)?;
    let row = table.series(path)?;
    let card = table.card(row)?;
    let mut authors = vec![];
    let mut genres = vec![table.text(row, "type").ok_or(BAD)?.to_string()];
    if let Ok(values) = table.at(&row["taxonomy_relation"]) {
        for r in array(values)? {
            let tag = table.at(&table.at(r)?["taxonomy"])?;
            let Some(name) = table.text(tag, "name").filter(|s| *s != "Unknown") else {
                continue;
            };
            match table.text(tag, "type") {
                Some("author") => authors.push(name),
                Some("genre") if !genres.iter().any(|g| g == name) => genres.push(name.into()),
                _ => {}
            }
        }
    }
    Ok(BookDetails {
        key: card.key,
        title: card.title,
        cover_url: card.cover_url,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: table.text(row, "synopsis").map(str::to_owned),
        status: table.text(row, "status").map(str::to_owned),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 {
        let table = Table::load(&format!("{path}/"), None)?;
        let row = table.series(path)?;
        for r in array(table.at(&row["chapters"])?)? {
            let v = table.at(&table.at(r)?["chapter"])?;
            let value = match v {
                Value::Number(num) => num.to_string(),
                Value::String(text) => text.clone(),
                _ => return Err(BAD.into()),
            };
            let num = value.parse::<f32>().map_err(|_| BAD)?;
            if !num.is_finite() || !value.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                return Err(BAD.into());
            }
            let date = table.text(table.at(r)?, "created_at").unwrap_or_default();
            dates.push(date.trim_start_matches('\u{6}').to_owned());
            chapters.push(chapter(
                path,
                &value,
                &format!("Chapter {value}"),
                Some(num),
            )?);
        }
        upload_dates(&mut chapters, &dates);
        chapters.sort_by(|a, b| {
            b.number
                .partial_cmp(&a.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        chapters.dedup_by(|a, b| a.number == b.number);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let table = Table::load(&format!("{path}/chapter-{id}/"), None)?;
    let data = table
        .loaders()?
        .into_iter()
        .find_map(|v| v.get("data"))
        .ok_or(BAD)?;
    let list = table.at(&table.at(data)?["chapters"])?;
    let ch = table.at(array(list)?.first().ok_or(BAD)?)?;
    let images = table.at(&ch["images"])?.as_object().ok_or(BAD)?;
    if images.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut urls = vec![];
    for r in images.values() {
        let url = table.text(table.at(r)?, "src").ok_or(BAD)?;
        if !ORIGINS.contains(&origin(url)?) {
            return Err(DENIED.into());
        }
        urls.push(url.into());
    }
    Ok(Images::Direct(urls))
}
