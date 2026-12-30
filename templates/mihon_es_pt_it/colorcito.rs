//! Both ColorcitoScan.kt registrations have the same public data model.
//! Their roots supply separate source IDs and disjoint origin grants.
use crate::{SITE, navigation::*, reader::*, shared::*};
inputs!(public, page, string, clean, option_fields, detail_line);
include!("../mihon_romance/next_frames.rs");

pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 180 {
        return Err(LIMIT.into());
    }
    clean(path).map(|_| ())
}
pub fn filters() -> Vec<FilterDef> {
    // Preserve the original filter keys and accepted values on saved searches.
    let mut defs = option_fields(&[
        ("_genres", "Géneros"),
        ("_exclude", "Excluir géneros"),
        ("_state", "Estado (1–5)"),
    ]);
    for (id, label, options) in [
        (
            "_type",
            "Tipo",
            &[
                "Todos",
                "Manhwa +19",
                "+19 Sin Censura",
                "Manhwa",
                "Manhwa BL",
                "BL Sin Censura",
                "Manga",
                "Webtoon",
                "Manhua",
            ][..],
        ),
        (
            "_sort",
            "Orden",
            &["popular", "latest", "title", "rating"][..],
        ),
        (
            "_direction",
            "Dirección",
            &["Predeterminada", "Ascendente", "Descendente"][..],
        ),
    ] {
        defs.push(FilterDef::Select {
            id: id.into(),
            label: label.into(),
            options: options.iter().map(|s| s.to_string()).collect(),
        });
    }
    defs
}
fn names(row: &Value, key: &str, group: &str) -> Vec<String> {
    row[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let item = if group.is_empty() { v } else { &v[group] };
            string(&item["name"])
        })
        .collect()
}
fn is_novel(row: &Value) -> bool {
    names(row, "origins", "origin")
        .iter()
        .any(|v| v.to_lowercase().starts_with("novela"))
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if q.starts_with("https://") {
        let link = local(q)?;
        let slug = link
            .strip_prefix("ver/")
            .and_then(|s| s.split('/').next())
            .ok_or(DENIED)?;
        return Ok(one_book(details(slug)?));
    }
    let data = xhr_json(&format!("{SITE}/api/comics"))?;
    let q = q.to_lowercase();
    let state = filter_text(f, "_state");
    let kind = filter_text(f, "_type");
    let words = |id: &str| {
        filter_text(f, id)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let include = words("_genres");
    let exclude = words("_exclude");
    let mut rows = vec![];
    for row in array(&data["response"])? {
        if !readable(row) || is_novel(row) {
            continue;
        }
        if !q.is_empty()
            && !["name", "alternativeName"].iter().any(|k| {
                row[*k]
                    .as_str()
                    .is_some_and(|s| s.to_lowercase().contains(&q))
            })
        {
            continue;
        }
        if !state.is_empty() && string(&row["state_id"]).as_deref() != Some(state) {
            continue;
        }
        if !matches!(kind, "" | "Todos")
            && !names(row, "origins", "origin")
                .iter()
                .any(|v| v.eq_ignore_ascii_case(kind))
        {
            continue;
        }
        let genres = names(row, "genders", "gender")
            .into_iter()
            .map(|v| v.to_lowercase())
            .collect::<Vec<_>>();
        if include.iter().all(|v| genres.contains(v)) && !exclude.iter().any(|v| genres.contains(v))
        {
            rows.push(row);
        }
    }
    let order = if mode == "search" {
        filter_text(f, "_sort")
    } else {
        mode
    };
    let ascending = match filter_text(f, "_direction") {
        "Ascendente" => true,
        "Descendente" => false,
        _ => order == "title",
    };
    rows.sort_by(|a, b| {
        let compare = match order {
            "title" => a["name"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .cmp(&b["name"].as_str().unwrap_or_default().to_lowercase()),
            "latest" => a["actualizacionCap"]
                .as_str()
                .cmp(&b["actualizacionCap"].as_str()),
            "rating" => a["averageRating"]
                .as_f64()
                .unwrap_or_default()
                .total_cmp(&b["averageRating"].as_f64().unwrap_or_default()),
            _ => a["trending"]["visitas"]
                .as_u64()
                .cmp(&b["trending"]["visitas"].as_u64()),
        };
        if ascending {
            compare
        } else {
            compare.reverse()
        }
    });
    let mut books = vec![];
    for row in rows {
        let path = required(&row["slug"])?;
        validate(path)?;
        books.push(book(path, required(&row["name"])?, row["urlImg"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}
fn project(path: &str) -> ResultOf<Value> {
    validate(path)?;
    let mut response = xhr_json(&format!("{SITE}/api/showProject/{path}"))?;
    let row = response.get_mut("response").ok_or(BAD)?.take();
    if row["slug"] != path || is_novel(&row) || !readable(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = project(path)?;
    let mut genres = names(&row, "origins", "origin");
    for tag in names(&row, "genders", "gender") {
        if !genres.contains(&tag) {
            genres.push(tag);
        }
    }
    let mut description = string(&row["sinopsis"]);
    if let Some(alt) = string(&row["alternativeName"]) {
        detail_line(&mut description, "Otros títulos", &alt);
    }
    let artists = names(&row, "artists", "");
    if !artists.is_empty() {
        detail_line(&mut description, "Arte", &artists.join(", "));
    }
    let authors = names(&row, "autors", "");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.to_owned(),
        cover_url: cover(row["urlImg"].as_str()),
        genres,
        description,
        status: string(&row["state"]["estado"]),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let row = project(path)?;
    let mut publication = Publication::titled(required(&row["name"])?);
    let mut dates = vec![];
    // Keep the existing Omnira chapter order and stable project/slug IDs.
    for unit in array(&row["lastChapters"])?.iter().rev() {
        if !readable(unit) {
            continue;
        }
        let id = clean(required(&unit["slug"])?)?;
        if path.len() + id.len() + "/episode/".len() > 256 {
            return Err(LIMIT.into());
        }
        let number = string(&unit["num"]);
        let label = number
            .as_ref()
            .map_or_else(|| id.to_owned(), |s| format!("Capítulo {s}"));
        let item = chapter(path, id, &label, number.and_then(|s| s.parse().ok()))?;
        publication.credit(&item, unit["name"].as_str());
        page.chapters.push(item);
        dates.push(string(&unit["created_at"]).unwrap_or_default());
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index { page, publication })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = page(&format!("{SITE}/ver/{path}/{id}"))?;
    let data = payload(&doc, &["/pages", "/isLocked"])?;
    if data["isLocked"] != false || !readable(&data) {
        return Err(DENIED.into());
    }
    let urls: Value = serde_json::from_str(required(&data["pages"]["urlImg"])?).map_err(|_| BAD)?;
    direct(
        array(&urls)?
            .iter()
            .map(|v| image(SITE, required(v)?))
            .collect::<ResultOf<_>>()?,
    )
}
