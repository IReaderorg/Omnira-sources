//! Apache-2.0. Keiyoushi src/es/lectormangalat at 79b9d048914d.
use super::*;

const SORT: Menu = Menu {
    id: "sort",
    label: "Ordenar por",
    items: &[
        ("Popularidad", "views"),
        ("Actualización", ""),
        ("Valoración", "rating"),
        ("Recientes", "created_at"),
    ],
};
const STATUS: Menu = Menu {
    id: "estado",
    label: "Estado",
    items: &[
        ("Todos", ""),
        ("En emisión", "En emisión"),
        ("Finalizado", "Finalizado"),
    ],
};

pub(super) fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), STATUS.definition()]
}

pub(super) fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        let tail = public_link(q, &[])?.split('?').next().ok_or(DENIED)?;
        let slug = clean(
            tail.strip_prefix("comics/")
                .and_then(|v| v.split('/').next())
                .ok_or(DENIED)?,
        )?;
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        return Ok(one_book(details(slug)?));
    }
    let mut url = format!("{}/api/series", crate::ORIGINS[1]);
    if !q.is_empty() {
        parameter(&mut url, "q", q);
    }
    if mode == "popular" {
        parameter(&mut url, "sort", "views");
    }
    if mode == "search" {
        for menu in [SORT, STATUS] {
            let value = menu.selected(f)?;
            if !value.is_empty() {
                parameter(&mut url, menu.id, value);
            }
        }
    }
    parameter(&mut url, "page", &n.to_string());
    let data = xhr_json(&url)?;
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for item in array(&data["data"])? {
        let Some(slug) = item["slug"].as_str().filter(|v| !v.trim().is_empty()) else {
            continue;
        };
        if !readable(item) || !seen.insert(slug) {
            continue;
        }
        books.push(book(
            clean(slug)?,
            required(&item["titulo"])?,
            item["portada"].as_str(),
        )?);
    }
    let has_next_page = if data["meta"].is_null() {
        false
    } else {
        let current = number(&data, "meta/current_page").ok_or(BAD)?;
        if current != u64::from(n) {
            return Err(BAD.into());
        }
        current < number(&data, "meta/last_page").ok_or(BAD)?
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub(super) fn series(path: &str) -> ResultOf<Value> {
    let mut data = xhr_json(&endpoint(CONFIG.details[0], clean(path)?, "", 1, ""))?;
    let row = data["data"].take();
    if required(&row["slug"])? != path || !readable(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub(super) fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let title = scalar(&row["titulo"])?;
    let mut genres = Vec::new();
    let mut description = string(&row["sinopsis"]);
    if let Some(alt) = string(&row["titulo_alternativo"]).filter(|s| s != &title) {
        detail_line(&mut description, "Título alternativo", &alt);
    }
    if let Some(group) = string(&row["grupo"]["nombre"]) {
        detail_line(&mut description, "Grupo", &group);
    }
    genres.extend(string(&row["tipo"]));
    for name in list(&row["generos"], "") {
        if !genres.contains(&name) {
            genres.push(name);
        }
    }
    let status = match row["estado"].as_str().map(fold_latin).as_deref() {
        Some("en emision") => Some("Ongoing".into()),
        Some("finalizado") => Some("Completed".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: None,
        cover_url: cover(row["portada"].as_str()),
        description,
        genres,
        status,
    })
}

pub(super) fn index(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let data = series(path)?;
    let mut seen = BTreeSet::new();
    let mut chapters = Vec::new();
    let mut dates = Vec::new();
    for item in array(&data["capitulos"])?.iter().rev() {
        if !readable(item) {
            continue;
        }
        let id = scalar(&item["id"])?;
        if !seen.insert(id.clone()) {
            continue;
        }
        let number = scalar(&item["numero"])?;
        let mut title = format!("Capítulo {number}");
        if let Some(subtitle) = string(&item["titulo"]) {
            title.push_str(" - ");
            title.push_str(&subtitle);
        }
        chapters.push(chapter(path, decimal(&id)?, &title, number.parse().ok())?);
        dates.push(string(&item["publicado_en"]).unwrap_or_default());
    }
    times(&mut chapters, &dates, None)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub(super) fn pages(id: &str) -> ResultOf<Images> {
    // Reader::member already selected this chapter ID from series(path).
    let data = xhr_json(&endpoint(CONFIG.reader[0], "", decimal(id)?, 1, ""))?;
    if !readable(&data["data"]) {
        return Err(DENIED.into());
    }
    direct(
        array(&data["data"]["paginas"])?
            .iter()
            .map(|v| {
                let url = required(v)?;
                origin(url)?;
                Ok(url.to_owned())
            })
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
