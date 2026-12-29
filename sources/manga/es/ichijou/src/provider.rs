//! Apache-2.0, Keiyoushi src/es/ichijou at 79b9d048914d.
//! Public chapter response only. Never refresh a denied request.
use crate::{SITE, reader::*, shared::*};
use std::collections::BTreeSet;

inputs!(
    public_link,
    times,
    option_fields,
    parameter,
    string,
    scalar,
    list
);

const HOME: &str = "https://api.ichijoutranslations.com/api/home";
pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}
pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("type", "Tipo"), ("genre", "Género"), ("sort", "Ordenar")])
}
fn get(route: &str) -> ResultOf<Value> {
    let mut response = xhr_json(&format!("{HOME}{route}"))?;
    Ok(response["data"].take())
}
fn poster(row: &Value) -> Option<String> {
    let images = row["workImages"].as_array()?;
    for kind in ["card", "cover"] {
        for image in images {
            if image["image_type"]["code"] == kind || image["imageTypeCode"] == kind {
                return string(&image["image_url"]).or_else(|| string(&image["imageUrl"]));
            }
        }
    }
    None
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search" && q.starts_with("https://") {
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let path = public_link(q, &[])?.strip_prefix("obras/").ok_or(DENIED)?;
        let id = decimal(path.split(['-', '?', '/']).next().ok_or(BAD)?)?;
        return Ok(one_book(details(id)?));
    }
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    if mode == "latest" {
        let home = get("")?;
        let ids = array(&home["newChaptersMangas"])?
            .iter()
            .filter_map(|v| string(&v["workId"]))
            .filter(|v| seen.insert(v.clone()))
            .collect::<Vec<_>>();
        let start = (n as usize - 1).saturating_mul(5);
        for id in ids.iter().skip(start).take(5) {
            let row = get(&format!("/works/{}", decimal(id)?))?;
            if !matches!(
                row["type"]["code"].as_str(),
                Some("manga" | "manhwa" | "manhua" | "one_shot")
            ) {
                continue;
            }
            books.push(book(id, required(&row["title"])?, poster(&row).as_deref())?);
        }
        return Ok(BookPage {
            books,
            has_next_page: start.saturating_add(5) < ids.len(),
        });
    }
    let mut rows = vec![];
    let mut more = false;
    let selected = filter_text(f, "type");
    let genre = filter_text(f, "genre");
    for kind in ["13", "14", "15", "16"] {
        if !selected.is_empty() && selected != kind {
            continue;
        }
        let mut route = format!("/explore?page={n}&limit=24&type={kind}");
        if !q.is_empty() {
            parameter(&mut route, "search", q);
        }
        route.push_str("&sortBy=title&sortOrder=ASC");
        let data = get(&route)?;
        more |= data["meta"]["hasNext"] == true;
        for work in array(&data["data"])? {
            if !genre.is_empty()
                && !array(&work["workGenres"])?
                    .iter()
                    .any(|v| v["genre"]["name"] == genre)
            {
                continue;
            }
            if seen.insert(scalar(&work["id"])?) {
                rows.push(work.clone());
            }
        }
    }
    match filter_text(f, "sort") {
        "asc" => rows.sort_by_key(|v| string(&v["title"])),
        "desc" => rows.sort_by_key(|v| std::cmp::Reverse(string(&v["title"]))),
        _ => rows.sort_by_key(|v| std::cmp::Reverse(v["viewCount"].as_u64())),
    }
    for row in rows {
        books.push(book(
            &scalar(&row["id"])?,
            required(&row["title"])?,
            poster(&row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = get(&format!("/works/{path}"))?;
    if !matches!(
        row["type"]["code"].as_str(),
        Some("manga" | "manhwa" | "manhua" | "one_shot")
    ) {
        return Err(DENIED.into());
    }
    let mut genres = list(&get(&format!("/genres/work/{path}"))?, "name");
    genres.extend(string(&row["type"]["name"]));
    genres.extend(list(&row["workContentWarnings"], "name"));
    let names = list(
        &get(&format!("/getAlternativeNames/work/{path}"))?,
        "alternativeName",
    );
    let mut text = string(&row["synopsis"]).unwrap_or_default();
    if !names.is_empty() {
        text.push_str(&format!("\n\n{}", names.join(" · ")));
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: scalar(&row["title"])?,
        cover_url: cover(poster(&row).as_deref()),
        author: None,
        genres,
        status: string(&row["publicationStatus"]["name"]),
        description: (!text.is_empty()).then_some(text),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 1 {
        return Err("source.removed".into());
    }
    let data = get(&format!("/getContentWork/work/{path}"))?;
    let mut groups = vec![];
    groups.extend(string(&get(&format!("/scans/work/{path}"))?["name"]));
    let joints = get(&format!("/getWorkJoints/work/{path}"))?;
    groups.extend(
        array(&joints)?
            .iter()
            .filter_map(|v| string(&v["scan"]["name"])),
    );
    let mut volumes = data["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    volumes.sort_by_key(|v| v["orderIndex"].as_i64());
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut seen = BTreeSet::new();
    for volume in std::iter::once(&data).chain(volumes) {
        let mut rows = volume["chapters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["needLectorImages"] == true)
            .collect::<Vec<_>>();
        rows.sort_by_key(|v| v["orderIndex"].as_i64());
        for row in rows {
            let id = scalar(&row["id"])?;
            if !seen.insert(id.clone()) {
                continue;
            }
            let number = scalar(&row["displayNumber"])?;
            let mut label = format!("Capítulo {number}");
            if let Some(vol) = string(&volume["displayNumber"]) {
                label = format!("Vol. {vol} {label}");
            }
            if let Some(title) = string(&row["title"]) {
                label.push_str(&format!(" - {title}"));
            }
            if !groups.is_empty() {
                label.push_str(&format!(" ({})", groups.join(", ")));
            }
            chapters.push(chapter(path, decimal(&id)?, &label, number.parse().ok())?);
            dates.push(string(&row["createdAt"]).unwrap_or_default());
        }
    }
    times(&mut chapters, &dates, None)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = get(&format!("/works/{path}/chapters/{}", decimal(id)?))?;
    let mut rows = array(&data["chapter"]["images"])?
        .iter()
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v["pageIndex"].as_u64());
    direct(
        rows.into_iter()
            .map(|v| image(SITE, required(&v["imageUrl"])?))
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
