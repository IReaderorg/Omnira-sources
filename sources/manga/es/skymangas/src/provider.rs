//! SkyMangas.kt and Dto.kt. Public API data only. Never retry a refusal.
use crate::{ORIGINS, SITE, navigation::*, reader::*, shared::*};
use std::collections::BTreeMap;
inputs!(
    menu,
    parameter,
    option_fields,
    clean,
    string,
    list,
    detail_line
);
const API: &str = ORIGINS[1];
const MENUS: &[Menu] = &[
    Menu {
        id: "sort",
        label: "Ordenar por",
        items: &[
            ("Populares", "popular"),
            ("Recientes", "latest"),
            ("Actualizados", "updated"),
            ("Mejor valorados", "rating"),
            ("Más seguidos", "follows"),
            ("Más capítulos", "chapters"),
            ("A-Z", "alpha"),
        ],
    },
    Menu {
        id: "availability",
        label: "Disponibilidad",
        items: &[
            ("Con capítulos", "readable"),
            ("Todos", "all"),
            ("Sin capítulos", "catalog_only"),
        ],
    },
];
const NUMBERS: &[(&str, &str)] = &[
    ("statusId", "Estado (ID)"),
    ("originationId", "Origen (ID)"),
    ("demographicId", "Demografía (ID)"),
    ("translationStatusId", "Traducción (ID)"),
    ("genres", "Géneros (IDs)"),
    ("tags", "Etiquetas (IDs)"),
    ("yearFrom", "Año desde"),
    ("yearTo", "Año hasta"),
    ("chapterCountMin", "Mínimo de capítulos"),
];
pub fn filters() -> Vec<FilterDef> {
    MENUS
        .iter()
        .map(Menu::definition)
        .chain(option_fields(NUMBERS))
        .collect()
}
fn slug(path: &str) -> ResultOf<&str> {
    if path.len() > 180 {
        return Err(LIMIT.into());
    }
    clean(path.strip_prefix("manhua/").ok_or(DENIED)?)
}
pub fn validate(path: &str) -> ResultOf<()> {
    slug(path).map(|_| ())
}
fn poster(row: &Value) -> Option<String> {
    image(API, row["coverUrl"].as_str()?).ok()
}
fn more(data: &Value, n: u32) -> ResultOf<bool> {
    if data["meta"]["page"].as_u64() != Some(u64::from(n)) {
        return Err(BAD.into());
    }
    Ok(data["meta"]["totalPages"].as_u64().ok_or(BAD)? > u64::from(n))
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = format!("{API}/api/v1/manhuas");
    if q.starts_with("https://") {
        let input = local(q)?;
        let mut pieces = input.split('/');
        let kind = pieces.next().ok_or(DENIED)?;
        let name = clean(pieces.next().ok_or(DENIED)?)?;
        match kind {
            "manhua" | "leer" => return Ok(one_book(details(&format!("manhua/{name}"))?)),
            "autores" | "artistas" => {
                url.push_str(&format!("/author/{name}"));
                parameter(
                    &mut url,
                    "role",
                    if kind == "autores" {
                        "author"
                    } else {
                        "artist"
                    },
                );
            }
            "generos" | "genero" => url.push_str(&format!("/genre/{name}")),
            "tags" => url.push_str(&format!("/tag/{name}")),
            _ => return Err(DENIED.into()),
        }
    } else {
        url.push_str("/search");
        if mode == "search" {
            if !q.is_empty() {
                parameter(&mut url, "q", q);
            }
            for menu in MENUS {
                if !filter_text(f, menu.id).is_empty() {
                    parameter(&mut url, menu.id, menu.selected(f)?);
                }
            }
            for &(k, _) in NUMBERS {
                let v = filter_text(f, k);
                if v.is_empty() {
                    continue;
                }
                if matches!(k, "genres" | "tags") {
                    for part in v.split(',') {
                        decimal(part)?;
                    }
                } else {
                    decimal(v)?;
                }
                parameter(&mut url, k, v);
            }
        } else {
            parameter(
                &mut url,
                "sort",
                if mode == "popular" {
                    "popular"
                } else {
                    "updated"
                },
            );
            parameter(&mut url, "availability", "readable");
        }
    }
    parameter(&mut url, "page", &n.to_string());
    parameter(&mut url, "perPage", "24");
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&data["data"])? {
        if !readable(row) {
            continue;
        }
        let path = format!("manhua/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            poster(row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more(&data, n)?,
    })
}
fn series(path: &str) -> ResultOf<Value> {
    let name = slug(path)?;
    let mut response = xhr_json(&format!("{API}/api/v1/manhuas/{name}"))?;
    let row = response.get_mut("data").ok_or(BAD)?.take();
    if row["slug"] != name || !readable(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut genres = vec![];
    if let Some(name) = string(&row["originationName"]) {
        genres.push(name);
    }
    for field in ["genres", "tags"] {
        for name in list(&row[field], "name") {
            if !genres.contains(&name) {
                genres.push(name);
            }
        }
    }
    let mut description = string(&row["synopsis"]);
    for (key, label) in [
        ("titleOriginal", "Título original"),
        ("titleAlt", "Otros títulos"),
        ("artist", "Arte"),
    ] {
        if let Some(s) = string(&row[key]) {
            detail_line(&mut description, label, &s);
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        cover_url: cover(poster(&row).as_deref()),
        description,
        genres,
        author: string(&row["author"]),
        status: match row["statusId"].as_u64() {
            Some(1) => Some("Ongoing".into()),
            Some(2) => Some("Completed".into()),
            Some(3) => Some("Hiatus".into()),
            Some(4) => Some("Cancelled".into()),
            _ => None,
        },
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let row = series(path)?;
    let id = clean(required(&row["id"])?)?;
    let data = xhr_json(&format!(
        "{API}/api/v1/chapters/manhua/{id}?page={n}&perPage=100&sort=desc"
    ))?;
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: more(&data, n)?,
    };
    let mut publication = Publication::titled(required(&row["title"])?);
    let mut dates = vec![];
    for unit in array(&data["data"])? {
        if !readable(unit) {
            continue;
        }
        let number = unit["chapterNumber"].as_f64().ok_or(BAD)?;
        let id = number.to_string();
        if id.len() > 40 {
            return Err(LIMIT.into());
        }
        let mut title = format!("Capítulo {number}");
        if let Some(t) = string(&unit["title"]) {
            title.push_str(&format!(": {t}"));
        }
        let item = chapter(path, &id, &title, Some(number as f32))?;
        publication.credit(&item, unit["groupNames"].as_str());
        page.chapters.push(item);
        dates.push(string(&unit["publishedAt"]).unwrap_or_default());
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index { page, publication })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let result = xhr_json(&format!(
        "{API}/api/v1/chapters/{}/{}",
        slug(path)?,
        clean(id)?
    ))?;
    let chapter = &result["data"];
    if !readable(chapter) {
        return Err(DENIED.into());
    }
    let mut pages = BTreeMap::new();
    let mut temporary = false;
    for row in array(&chapter["pages"])? {
        let number = row["pageNumber"].as_u64().ok_or(BAD)?;
        let url = image(API, required(&row["imageUrl"])?)?;
        if !ORIGINS.contains(&origin(&url)?) || !readable(row) {
            return Err(DENIED.into());
        }
        // Keep issued release URLs out of persistent keys and downloads.
        temporary |= url.contains('?') || url.contains("/api/v1/images/release-page");
        if pages.insert(number, url).is_some() {
            return Err(BAD.into());
        }
    }
    let first = pages.keys().next().copied().ok_or(BAD)?;
    if first > 1 || pages.len() > 1024 || pages.keys().copied().ne((first..).take(pages.len())) {
        return Err(BAD.into());
    }
    let pages = pages.into_values().collect();
    if temporary {
        Ok(Images::Temporary(pages))
    } else {
        direct(pages)
    }
}
