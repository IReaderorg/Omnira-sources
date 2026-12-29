use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("Son Güncellemeler", "updates"),
        ("En Yüksek Puan", "rating"),
        ("Başlık A-Z", "title"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tüm Durumlar", ""),
        ("Devam ediyor", "ongoing"),
        ("Tamamlandı", "completed"),
        ("Ara Verdi", "hiatus"),
        ("İptal Edildi", "cancelled"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Tür".into(),
        },
    ]
}

use crate::next::flight;

fn components(path: &str) -> ResultOf<String> {
    component_data(&format!("{SITE}/{path}?_rsc"))
}

fn catalogue() -> ResultOf<Value> {
    flight(&components("manga")?, |v| v["allSeries"].is_array())
}

fn card(v: &Value) -> ResultOf<BookItem> {
    let path = format!("manga/{}", required(&v["slug"])?);
    validate(&path)?;
    book(&path, required(&v["title"])?, v["coverUrl"].as_str())
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, _: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let link = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.aftertoon.com/"));
    if let Some(slug) = link.and_then(|s| s.strip_prefix("manga/")) {
        let path = format!("manga/{}", slug.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let data = if mode == "popular" {
        flight(&components("")?, |v| {
            v.as_array().is_some_and(|rows| {
                !rows.is_empty()
                    && rows
                        .iter()
                        .all(|r| r["viewCount"].is_number() && r["slug"].is_string())
            })
        })?
    } else {
        catalogue()?
    };
    let mut genre = filter_text(filters, "genre");
    let mut query = q.trim().to_lowercase();
    if let Some(raw) = link.and_then(|s| s.strip_prefix("tur/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let entry = array(&data["genres"])?
            .iter()
            .find(|g| g["slug"] == slug)
            .ok_or(UNSUPPORTED)?;
        genre = required(&entry["name"])?;
        query.clear();
    }
    let status = STATUS.selected(filters)?.unwrap_or_default();
    let mut rows = vec![];
    let items = if mode == "popular" {
        &data
    } else {
        &data["allSeries"]
    };
    for row in array(items)? {
        if (query.is_empty() || required(&row["title"])?.to_lowercase().contains(&query))
            && (status.is_empty() || row["status"] == status)
            && (genre.is_empty() || array(&row["genres"])?.iter().any(|g| g == genre))
        {
            rows.push(row);
        }
    }
    if mode == "popular" {
        rows.sort_by_key(|v| std::cmp::Reverse(v["viewCount"].as_u64().unwrap_or_default()));
    } else {
        match SORT.selected(filters)? {
            Some("rating") => rows.sort_by(|a, b| {
                b["rating"]
                    .as_f64()
                    .unwrap_or_default()
                    .total_cmp(&a["rating"].as_f64().unwrap_or_default())
            }),
            Some("title") => {
                rows.sort_by_cached_key(|v| v["title"].as_str().unwrap_or_default().to_lowercase())
            }
            _ => {}
        }
    }
    Ok(BookPage {
        books: rows.into_iter().map(card).collect::<ResultOf<_>>()?,
        has_next_page: false,
    })
}

fn series(path: &str, body: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    flight(body, |v| v["chapters"].is_array() && v["slug"] == slug)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let body = components(path)?;
    let v = series(path, &body)?;
    let item = card(&v)?;
    let author = flight(&body, |r| {
        r["__html"]
            .as_str()
            .is_some_and(|s| s.contains("ComicSeries"))
    })
    .ok()
    .and_then(|r| serde_json::from_str::<Value>(r["__html"].as_str()?).ok())
    .and_then(|r| {
        r["@graph"]
            .as_array()?
            .iter()
            .find_map(|node| node["author"]["name"].as_str().map(str::to_owned))
    });
    let index = catalogue()?;
    let status = array(&index["allSeries"])?
        .iter()
        .find(|r| r["slug"] == v["slug"])
        .and_then(|r| r["status"].as_str().map(str::to_owned));
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author,
        status,
        genres: array(&v["genres"])?
            .iter()
            .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
            .collect(),
        description: v["description"].as_str().map(str::to_owned),
    })
}

fn turkish_date(label: &str) -> Option<String> {
    let (day, tail) = label.split_once('.')?;
    let (month, year) = tail.split_once('.')?;
    if day.len() != 2 || month.len() != 2 || year.len() != 4 {
        return None;
    }
    Some(format!("{year}-{month}-{day}T00:00:00+03:00"))
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path, &components(path)?)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])? {
        let id = required(&row["slug"])?;
        work_path(id, "")?;
        dates.push(
            row["timeAgo"]
                .as_str()
                .and_then(turkish_date)
                .unwrap_or_default(),
        );
        chapters.push(chapter(path, id, required(&row["title"])?, None)?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = flight(&components(&format!("{path}/{id}"))?, |r| {
        r["pages"].is_array()
    })?;
    let items = &v["pages"];
    let mut pages = vec![];
    for row in array(items)? {
        pages.push((
            row["pageNumber"].as_i64().ok_or(BAD)?,
            image(SITE, required(&row["imageUrl"])?)?,
        ));
    }
    pages.sort_by_key(|(n, _)| *n);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, src)| src).collect(),
    ))
}
