use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Populer", "popular"),
        ("Baru ditambahkan", "added"),
        ("Update terbaru", "update"),
        ("Rating", "rating"),
        ("Judul A-Z", "title"),
    ],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Tipe",
    options: &[
        ("Semua", ""),
        ("Manhwa", "Manhwa"),
        ("Manga", "Manga"),
        ("Manhua", "Manhua"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "Ongoing"),
        ("Completed", "Completed"),
        ("Hiatus", "Hiatus"),
        ("Cancelled", "Cancelled"),
    ],
};
const SOURCE: Select<'static> = Select {
    id: "source",
    label: "Sumber",
    options: &[("Semua", ""), ("Project", "project"), ("Mirror", "mirror")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        KIND.definition(),
        STATUS.definition(),
        SOURCE.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre +".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Genre −".into(),
        },
    ]
}

use crate::numbered;

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

fn legacy(q: &str) -> ResultOf<Option<String>> {
    if q.starts_with('{') {
        let v: Value = serde_json::from_str(q).map_err(|_| BAD)?;
        return Ok(Some(required(&v["slug"])?.into()));
    }
    let raw = if let Some((host, path)) = q.strip_prefix("https://").and_then(|s| s.split_once('/'))
    {
        if !host.ends_with(".ikiru.ws") {
            return Ok(None);
        }
        path
    } else if let Some(path) = q.strip_prefix('/') {
        path
    } else {
        return Ok(None);
    };
    Ok(raw
        .strip_prefix("manga/")
        .or_else(|| raw.strip_prefix("series/"))
        .and_then(|s| s.split(['/', '?', '#']).next())
        .map(str::to_owned))
}

fn novel(row: &Value) -> bool {
    row["type"]
        .as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("novel"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(slug) = legacy(q)? {
        let path = format!("series/{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/api/v1/series?page={n}");
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode(q.trim())));
    }
    let sort = if mode == "latest" {
        "update"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    url.push_str(&format!("&sort={sort}"));
    for (key, option) in [("type", KIND), ("status", STATUS), ("source", SOURCE)] {
        if let Some(value) = option.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&{key}={value}"));
        }
    }
    let include = filter_text(filters, "genre");
    let exclude = filter_text(filters, "exclude");
    if !include.is_empty() || !exclude.is_empty() {
        let genres = numbered::response(xhr_json(&format!("{SITE}/api/v1/genres"))?)?;
        for (key, terms) in [("genre", include), ("exclude", exclude)] {
            if terms.is_empty() {
                continue;
            }
            let slugs = numbered::genres(&genres, terms, "slug")?;
            url.push_str(&format!("&{key}={}", encode(&slugs.join(","))));
        }
    }
    let data = xhr_json(&url)?;
    let has_next_page = data["pagination"]["hasNextPage"] == true;
    let mut books = vec![];
    for row in array(&numbered::response(data)?)? {
        if novel(row) {
            continue;
        }
        let path = format!("series/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["coverUrl"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let row = numbered::response(xhr_json(&format!("{SITE}/api/v1/{path}"))?)?;
    if novel(&row) || row["slug"] != path.strip_prefix("series/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let people: Vec<_> = ["author", "artist"]
        .iter()
        .filter_map(|k| row[*k].as_str())
        .collect();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        cover_url: cover(row["coverUrl"].as_str()),
        description: row["synopsis"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text()),
        genres: row["genreNames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let data = detail(path)?;
    let rows = array(&data["chapters"])?;
    let mut page = numbered::records(path, rows, "chapterNumber")?;
    // Numbered records can omit premium entries. Match dates to surviving
    // decimal chapter keys, never to positions in the original array.
    let mut by_id = std::collections::BTreeMap::new();
    for row in rows {
        if row.get("isPremium").is_some_and(|flag| flag != false) {
            continue;
        }
        if let Some(n) = row["chapterNumber"].as_f64()
            && let Some(date) = row["publishedAt"].as_str()
        {
            by_id.insert(n.to_string(), date);
        }
    }
    let dates = page
        .chapters
        .iter()
        .map(|part| {
            let id = part.key.rsplit('/').next().unwrap_or_default();
            by_id.get(id).copied().unwrap_or_default().to_owned()
        })
        .collect::<Vec<_>>();
    upload_dates(&mut page.chapters, &dates);
    Ok(Index {
        page,
        publication: Publication::titled(required(&data["title"])?),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let row = numbered::response(xhr_json(&format!("{SITE}/api/v1/{path}/chapters/{id}"))?)?;
    let pages = array(&row["pages"])?;
    if pages.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for page in pages {
        if !seen.insert(page["pageNumber"].as_u64().ok_or(BAD)?) {
            return Err(BAD.into());
        }
    }
    numbered::ordered(&row["pages"], "imageUrl")
}
