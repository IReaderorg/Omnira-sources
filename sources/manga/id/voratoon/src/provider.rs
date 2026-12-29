use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Terbaru", "new"),
        ("Populer", "popular"),
        ("Rating", "rating"),
        ("A - Z", "az"),
        ("Seri Baru", "newseries"),
        ("Favorit", "bookmark"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
        ("Cancelled", "cancelled"),
    ],
};
const FORMAT: Select<'static> = Select {
    id: "format",
    label: "Format",
    options: &[
        ("Semua", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("Webtoon", "webtoon"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tipe",
    options: &[("Semua", ""), ("Project", "project"), ("Mirror", "mirror")],
};
const ANIME: Select<'static> = Select {
    id: "anime",
    label: "Adaptasi",
    options: &[("Semua", ""), ("Animated", "yes"), ("Yet Animated", "no")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FORMAT.definition(),
        TYPE.definition(),
        ANIME.definition(),
        FilterDef::Text {
            id: "min".into(),
            label: "Minimum Chapter".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

use crate::next::{Models, flight};

fn item(row: &Value) -> ResultOf<BookItem> {
    let data = &row["data"];
    let slug = match data["slug"].as_str() {
        Some(slug) => slug.to_string(),
        None => row["id"].as_u64().ok_or(BAD)?.to_string(),
    };
    let path = format!("series/{slug}");
    validate(&path)?;
    let mut entry = book(
        &path,
        required(&data["title"])?,
        data["coverImage"].as_str(),
    )?;
    entry.author = data["author"].as_str().map(str::to_owned);
    Ok(entry)
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/series/")) {
        let path = format!(
            "series/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/browse?page={n}");
    match mode {
        "popular" => url.push_str("&sort=popular"),
        "latest" => url.push_str("&sort=new"),
        _ => {
            if !q.is_empty() {
                url.push_str(&format!("&q={}", encode(q)));
            }
            url.push_str(&format!(
                "&sort={}",
                SORT.selected(filters)?.unwrap_or("new")
            ));
            for opt in [STATUS, FORMAT, TYPE, ANIME] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    url.push_str(&format!("&{}={value}", opt.id));
                }
            }
            if let Ok(min) = filter_text(filters, "min").parse::<u32>()
                && min > 0
            {
                url.push_str(&format!("&min={min}"));
            }
            let requested = filter_text(filters, "genre");
            if !requested.is_empty() {
                let data = flight(&component_data(&format!("{SITE}/browse"))?, |v| {
                    v["genres"].is_array()
                })?;
                let mut names = vec![];
                for term in requested.split(',') {
                    let name = array(&data["genres"])?
                        .iter()
                        .filter_map(|tag| tag["data"]["name"].as_str())
                        .find(|s| s.eq_ignore_ascii_case(term.trim()))
                        .ok_or(UNSUPPORTED)?;
                    names.push(name.to_lowercase());
                }
                url.push_str(&format!("&genre={}", encode(&names.join(","))));
            }
        }
    }
    let v = flight(&component_data(&url)?, |v| {
        v["series"].is_array() && v.get("seriesMeta").is_some()
    })?;
    let books = array(&v["series"])?
        .iter()
        .map(item)
        .collect::<ResultOf<_>>()?;
    let meta = &v["seriesMeta"];
    Ok(BookPage {
        books,
        has_next_page: meta["page"].as_u64().unwrap_or_default()
            < meta["lastPage"].as_u64().unwrap_or_default(),
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let body = component_data(&format!("{SITE}/{path}"))?;
    let data = Models::parse(&body)?
        .select(|v| v.get("series").is_some() && v.get("chapters").is_some())?
        .ok_or(BAD)?;
    let first = &data["series"][0];
    if item(first)?.key != format!("{SITE}/{path}")
        && first["id"]
            .as_u64()
            .is_none_or(|id| path != format!("series/{id}"))
    {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = series(path)?;
    let entry = item(&v["series"][0])?;
    let data = &v["series"][0]["data"];
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: entry.title,
        cover_url: entry.cover_url,
        author: entry.author,
        description: data["synopsis"].as_str().map(str::to_owned),
        status: data["status"].as_str().map(str::to_owned),
        genres: data["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g["data"]["name"].as_str().map(str::to_owned))
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let data = series(path)?;
    let publication = Publication::titled(required(&data["series"][0]["data"]["title"])?);
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])? {
        let num = row["data"]["index"]
            .as_f64()
            .or_else(|| row["chapterIndex"].as_f64())
            .ok_or(BAD)? as f32;
        if !num.is_finite() {
            return Err(BAD.into());
        }
        let mut name = format!("Chapter {num}");
        if let Ok(title) = required(&row["data"]["title"]) {
            name.push_str(&format!(": {title}"));
        }
        dates.push(
            row["createdAt"]
                .as_str()
                .or_else(|| row["updatedAt"].as_str())
                .unwrap_or_default()
                .to_owned(),
        );
        chapters.push(chapter(path, &num.to_string(), &name, Some(num))?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let body = component_data(&format!("{SITE}/{path}/chapter/{id}"))?;
    let v = Models::parse(&body)?
        .select(|row| row.get("chapter").is_some())?
        .ok_or(UNSUPPORTED)?;
    let chapter = &v["chapter"];
    if let Some(number) = chapter["data"]["index"]
        .as_f64()
        .or_else(|| chapter["chapterIndex"].as_f64())
        && (number as f32).to_string() != id
    {
        return Err(DENIED.into());
    }
    if chapter["data"]["images"].is_null() {
        return Err(UNSUPPORTED.into());
    }
    let pages = array(&v["chapter"]["data"]["images"])?;
    if pages.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(
        pages
            .iter()
            .map(|url| image(SITE, required(url)?))
            .collect::<ResultOf<_>>()?,
    ))
}
