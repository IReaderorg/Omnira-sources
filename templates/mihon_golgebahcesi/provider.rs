//! Keiyoushi GolgeBahcesi.kt and Dto.kt. Public legacy pages only.
use crate::{API, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

const SORT: &[&str] = &["default", "latest", "popular", "rating", "alphabetical"];
const STATUS: &[&str] = &["", "ONGOING", "COMPLETED", "HIATUS", "DROPPED"];
const FORMAT: &[&str] = &["", "MANHWA", "MANHUA", "MANGA"];

pub fn filters() -> Vec<FilterDef> {
    [
        (
            "sort",
            "Sıralama",
            &["Varsayılan", "En Yeni", "Popüler", "Puan", "A-Z"][..],
        ),
        (
            "status",
            "Durum",
            &[
                "Tümü",
                "Devam Ediyor",
                "Tamamlandı",
                "Ara Verildi",
                "Bırakıldı",
            ][..],
        ),
        ("type", "Format", &["Tümü", "Manhwa", "Manhua", "Manga"][..]),
    ]
    .into_iter()
    .map(|(id, label, items)| FilterDef::Select {
        id: id.into(),
        label: label.into(),
        options: items.iter().map(|s| s.to_string()).collect(),
    })
    .chain([
        FilterDef::Text {
            id: "creator".into(),
            label: "Yapımcı".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Tür".into(),
        },
        FilterDef::Text {
            id: "minChapters".into(),
            label: "Minimum Bölüm".into(),
        },
    ])
    .collect()
}

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 180 || !s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn series_id(path: &str) -> ResultOf<&str> {
    slug(path.strip_prefix("manga/").ok_or(DENIED)?)
}
pub fn validate(path: &str) -> ResultOf<()> {
    series_id(path).map(|_| ())
}

fn restricted(row: &Value) -> bool {
    ["isAdult", "isEcchi", "adultLoginRequired", "isLocked"]
        .iter()
        .any(|key| !matches!(row.get(*key), None | Some(Value::Bool(false))))
}

fn poster(row: &Value) -> Option<String> {
    let raw = row["coverImage"]
        .as_str()
        .or_else(|| row["cover"].as_str())?;
    image(API, raw).ok()
}

pub fn catalog(mode: &str, q: &str, n: u32, params: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let mut url = format!("{API}/api/series?page={n}&limit=24");
    if !q.is_empty() {
        url.push_str(&format!("&search={}", encode_query_component(q)))
    }
    if mode == "search" {
        for (field, keys) in filters().iter().zip([SORT, STATUS, FORMAT]) {
            let FilterDef::Select { id, options, .. } = field else {
                return Err(BAD.into());
            };
            let i = options
                .iter()
                .position(|s| s == filter_text(params, id))
                .unwrap_or(0);
            let v = keys.get(i).ok_or(BAD)?;
            if !v.is_empty() {
                url.push_str(&format!("&{id}={v}"));
            }
        }
        for id in ["genre", "creator", "minChapters"] {
            let v = filter_text(params, id);
            if !v.is_empty() {
                url.push_str(&format!("&{id}={}", encode_query_component(v)));
            }
        }
    } else {
        url.push_str(&format!("&sort={mode}"));
    }
    let result = xhr_json(&url)?;
    let paging = &result["pagination"];
    if paging["currentPage"].as_u64() != Some(u64::from(n)) {
        return Err(BAD.into());
    }
    let mut books = Vec::new();
    for row in array(&result["data"])? {
        if restricted(row) {
            continue;
        }
        let id = slug(required(&row["slug"])?)?;
        books.push(book(
            &format!("manga/{id}"),
            required(&row["title"])?,
            poster(row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: paging["totalPages"].as_u64().ok_or(BAD)? > u64::from(n),
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let id = series_id(path)?;
    let row = xhr_json(&format!("{API}/api/series/{id}"))?;
    if row["slug"] != id || restricted(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let genres = array(&row["genres"])?
        .iter()
        .map(|v| required(v).map(str::to_string))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.to_owned(),
        cover_url: cover(poster(&row).as_deref()),
        description: row["description"].as_str().map(str::to_owned),
        author: row["author"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        genres,
        status: match row["status"].as_str() {
            Some("ONGOING") => Some("Ongoing".into()),
            Some("COMPLETED") => Some("Completed".into()),
            Some("HIATUS") => Some("Hiatus".into()),
            Some("DROPPED") => Some("Dropped".into()),
            _ => None,
        },
    })
}

fn open(row: &Value) -> bool {
    row["isLocked"] == false
        && !restricted(row)
        && row["lock"].is_null()
        && (row["deliverySystem"].is_null() || row["deliverySystem"] == "legacy")
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: Vec::new(),
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    // The chapter list alone cannot establish the title's access rules.
    let work = series(path)?;
    let id = required(&work["slug"])?;
    let data = xhr_json(&format!("{API}/api/series/{id}/chapters"))?;
    let mut dates = Vec::new();
    for row in array(&data)? {
        if row["seriesSlug"] != id {
            return Err(DENIED.into());
        }
        if !open(row) {
            continue;
        }
        let key = format!(
            "{}/{}",
            slug(required(&row["id"])?)?,
            slug(required(&row["slug"])?)?
        );
        if path.len() + key.len() + "/episode/".len() > 256 {
            return Err(LIMIT.into());
        }
        page.chapters.push(chapter(
            path,
            &key,
            required(&row["title"])?,
            row["number"].as_f64().map(|v| v as f32),
        )?);
        dates.push(
            row["releaseDate"]
                .as_str()
                .or_else(|| row["createdAt"].as_str())
                .unwrap_or_default()
                .to_owned(),
        );
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index {
        page,
        publication: Publication::titled(required(&work["title"])?),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (uid, chapter_slug) = id.split_once('/').ok_or(DENIED)?;
    let row = xhr_json(&format!("{API}/api/chapters/{}", slug(uid)?))?;
    if !open(&row)
        || row["id"] != uid
        || row["slug"] != chapter_slug
        || row["seriesSlug"] != series_id(path)?
    {
        return Err(DENIED.into());
    }
    let pages = array(&row["pages"])?;
    if pages.is_empty() || pages.len() > 1024 {
        return Err(BAD.into());
    }
    let mut urls = Vec::with_capacity(pages.len());
    for page in pages {
        let raw = required(&page["url"]).map_err(|_| DENIED)?;
        urls.push(image(API, raw)?);
    }
    Ok(Images::Direct(urls))
}
