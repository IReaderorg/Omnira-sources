//! Keiyoushi VineTheme.kt, Filters.kt and Dto.kt (Apache-2.0).
//! Only open comic chapters with a complete set of public, direct pages.
use crate::{MATURE, SITE, next::Models, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Recently Updated", "updated"),
        ("Most Bookmarked", "popular"),
        ("Most Viewed", "views"),
        ("Longest", "longest"),
        ("Trending", "trending"),
        ("Top Rated", "rating"),
        ("Newest", "newest"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("All", ""),
        ("Manhwa", "Manhwa"),
        ("Manhua", "Manhua"),
        ("Manga", "Manga"),
        ("Webtoon", "Webtoon"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "Ongoing"),
        ("Completed", "Completed"),
        ("Hiatus", "Hiatus"),
        ("Dropped", "Dropped"),
        ("Discontinued", "Discontinued"),
        ("Upcoming", "Upcoming"),
    ],
};
const PREFIX: &str = "series/comic/";

pub fn filters() -> Vec<FilterDef> {
    vec![TYPE.definition(), STATUS.definition(), SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, PREFIX)?;
    if path.ends_with('/') {
        return Err(DENIED.into());
    }
    Ok(())
}

fn comic(row: &Value) -> bool {
    matches!(
        row["type"].as_str(),
        Some("MANHWA" | "MANHUA" | "MANGA" | "WEBTOON")
    ) && (MATURE || row.get("isMature").is_none_or(|v| v == false))
}

fn card(row: &Value, fallback: Option<&str>) -> ResultOf<BookItem> {
    let slug = required(&row["urlSlug"])
        .ok()
        .or(fallback)
        .or_else(|| row["slug"].as_str())
        .ok_or(BAD)?;
    let path = format!("{PREFIX}{slug}");
    validate(&path)?;
    book(&path, required(&row["title"])?, row["coverImage"].as_str())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        let path = path.trim_end_matches('/');
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let query = if mode == "search" || !filters.is_empty() {
        let mut query = "limit=24&contentMode=comics".to_string();
        if !q.is_empty() {
            query.push_str(&format!("&q={}", encode(q)))
        }
        for filter in [&TYPE, &STATUS, &SORT] {
            if let Some(value) = filter.selected(filters)?.filter(|v| !v.is_empty()) {
                query.push_str(&format!("&{}={value}", filter.id));
            }
        }
        format!("{query}&page={n}")
    } else {
        let sort = if mode == "latest" {
            "updated"
        } else {
            "popular"
        };
        format!("sort={sort}&contentMode=comics&page={n}&limit=24")
    };
    let result = xhr_json(&format!("{SITE}/api/series?{query}"))?;
    let rows = array(&result["data"])?;
    if rows.len() > 24 {
        return Err(LIMIT.into());
    }
    Ok(BookPage {
        books: rows
            .iter()
            .filter(|r| comic(r))
            .map(|r| card(r, None))
            .collect::<ResultOf<_>>()?,
        has_next_page: result["meta"]["hasMore"] == true,
    })
}

fn series(path: &str, n: u32) -> ResultOf<(Value, BookItem)> {
    let page = if n == 1 {
        String::new()
    } else {
        format!("&page={n}")
    };
    let body = component_data(&format!("{SITE}/{path}?sort=desc{page}&_rsc"))?;
    let models = Models::parse(&body)?;
    let value = models
        .select(|v| {
            v.get("chapters").is_some()
                && v.get("series").is_some()
                && !v["series"]["type"]
                    .as_str()
                    .is_some_and(|t| t.contains("NOVEL"))
        })?
        .ok_or(DENIED)?;
    let row = &value["series"];
    if !comic(row) {
        return Err(DENIED.into());
    }
    let slug = path.strip_prefix(PREFIX).ok_or(DENIED)?;
    if required(&row["urlSlug"]).or_else(|_| required(&row["slug"]))? != slug {
        return Err(DENIED.into());
    }
    let item = card(row, Some(slug))?;
    Ok((value, item))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (data, item) = series(path, 1)?;
    let row = &data["series"];
    let mut genres = Vec::new();
    for tag in ["genres", "tags"]
        .into_iter()
        .filter_map(|k| row[k].as_array())
        .flatten()
    {
        if let Ok(name) = required(&tag["name"]).or_else(|_| required(&tag["genre"]["slug"]))
            && !genres.iter().any(|s| s == name)
        {
            genres.push(name.to_owned());
        }
    }
    let description = row["description"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|html| Node::parse(html).map(|d| d.text().trim().to_owned()))
        .transpose()?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: None,
        description,
        genres,
        status: row["status"].as_str().map(str::to_owned),
    })
}

fn open(row: &Value) -> bool {
    row.get("isLocked").is_none_or(|v| v == false) && row.get("coinPrice").is_none_or(|v| v == 0)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let (data, item) = series(path, n)?;
    let total = data
        .get("totalPages")
        .map_or(Some(1), Value::as_u64)
        .ok_or(BAD)?;
    if total > 100 {
        return Err(LIMIT.into());
    }
    let rows = array(&data["chapters"])?;
    let mut publication = Publication::titled(&item.title);
    let mut numbers = std::collections::BTreeSet::new();
    let mut routes = serde_json::Map::new();
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in rows {
        let number = row["number"]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0 && *v < 1e9)
            .ok_or(BAD)?;
        let label = number.to_string();
        // A duplicate number is ambiguous even if only one row appears open.
        if !numbers.insert(label.clone()) {
            return Err(BAD.into());
        }
        if !open(row) {
            continue;
        }
        let id = required(&row["id"])?;
        if !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        {
            return Err(BAD.into());
        }
        let title = required(&row["title"])
            .ok()
            .filter(|t| *t != label)
            .map_or_else(|| format!("Chapter {label}"), str::to_owned);
        let entry = chapter(path, id, &title, Some(number as f32))?;
        publication.credit(&entry, data["series"]["team"]["name"].as_str());
        routes.insert(id.into(), Value::String(label));
        dates.push(row["publishedAt"].as_str().unwrap_or_default().to_owned());
        chapters.push(entry);
    }
    upload_dates(&mut chapters, &dates);
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    publication.current_index = Some(Value::Object(routes));
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: u64::from(n) < total,
        },
        publication,
    })
}

pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let number = required(&selected.index()?[id])?;
    let path: &str = selected;
    let body = component_data(&format!("{SITE}/{path}/chapter/{number}?_rsc"))?;
    let data = Models::parse(&body)?
        .select(|r| r.get("chapter").is_some() && !r["chapter"].is_null())?
        .ok_or(UNSUPPORTED)?;
    let row = &data["chapter"];
    if !open(row)
        || row.get("id").is_some_and(|v| v != id)
        || row
            .get("number")
            .is_some_and(|v| v.as_f64() != number.parse().ok())
    {
        return Err(DENIED.into());
    }
    let pages = array(&row["pages"])?;
    if pages.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    let mut urls = vec![];
    for page in pages {
        if !page["fragmentMap"].is_null()
            || !page["fragmentMapIv"].is_null()
            || !page
                .get("fragments")
                .is_none_or(|v| v.is_null() || v.as_array().is_some_and(Vec::is_empty))
        {
            return Err(UNSUPPORTED.into());
        }
        urls.push(image(SITE, required(&page["imageUrl"])?)?);
    }
    Ok(Images::Direct(urls))
}
