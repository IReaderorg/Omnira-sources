//! Keiyoushi MoonlightTL.kt, DTOs and LectorAsteria.kt.
use crate::{ASTERIA, SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Ordenar por",
    options: &[
        ("Actualización", "actualizacionCap"),
        ("Nombre", "name"),
        ("Visitas", "visitas"),
        ("Creación", "created_at"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "direction",
    label: "Orden",
    options: &[("Descendente", "desc"), ("Ascendente", "asc")],
};
const STATUS: Select<'static, u64> = Select {
    id: "status",
    label: "Estado",
    options: &[
        ("Todos", 0),
        ("En curso", 1),
        ("En pausa", 2),
        ("Abandonado", 3),
        ("Completado", 4),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), ORDER.definition(), STATUS.definition()]
}

fn slug(slug: &str) -> ResultOf<&str> {
    if slug.is_empty()
        || slug.len() > 240
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(slug)
}

pub fn validate(path: &str) -> ResultOf<()> {
    slug(path.strip_prefix("ver/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n != 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if q.chars().count() == 1 {
        return Err("source.invalid".into());
    }
    let route = if mode == "latest" {
        "lastUpdates"
    } else {
        "comics"
    };
    let response = json(&format!("{SITE}/api/{route}"))?;
    let needle = q.to_lowercase();
    let status = STATUS.selected(filters)?.unwrap_or_default();
    let mut rows = array(&response["response"])?
        .iter()
        .filter(|row| {
            row["type"] != "novela"
                && (status == 0 || row["state_id"] == status)
                && ["name", "alternativeName"].iter().any(|field| {
                    row[*field]
                        .as_str()
                        .is_some_and(|name| name.to_lowercase().contains(&needle))
                })
        })
        .collect::<Vec<_>>();
    if mode == "popular" {
        rows.sort_by_key(|r| {
            std::cmp::Reverse(r["trending"]["mensual"].as_u64().unwrap_or_default())
        });
    } else if mode == "search" {
        let key = SORT.selected(filters)?.unwrap_or("actualizacionCap");
        rows.sort_by(|a, b| match key {
            "visitas" => a["trending"][key]
                .as_u64()
                .cmp(&b["trending"][key].as_u64()),
            _ => a[key].as_str().cmp(&b[key].as_str()),
        });
        if ORDER.selected(filters)? != Some("asc") {
            rows.reverse();
        }
    }
    for row in rows {
        let path = format!("ver/{}", slug(required(&row["slug"])?)?);
        books.push(book(
            &path,
            required(&row["name"])?,
            row["urlImg"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn project(path: &str) -> ResultOf<Value> {
    let name = path.strip_prefix("ver/").ok_or(DENIED)?;
    let mut response = json(&format!("{SITE}/api/showProject/{name}"))?;
    let row = response["response"].take();
    if row["type"] == "novela" || row["slug"] != name {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = project(path)?;
    let names = |list: &str, field: &str| {
        row[list]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x[field]["name"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let authors = names("autors", "autor").join(", ");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        cover_url: cover(row["urlImg"].as_str()),
        description: row["sinopsis"].as_str().map(str::to_owned),
        author: (!authors.is_empty()).then_some(authors),
        genres: names("genders", "gender"),
        status: STATUS.options.iter().find_map(|(label, code)| {
            (*code != 0 && row["state_id"] == *code).then(|| label.to_string())
        }),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for ch in array(&project(path)?["lastChapters"])? {
            let id = slug(required(&ch["slug"])?)?;
            let number = ch["num"].as_f64().ok_or(BAD)?;
            let mut title = format!("Capítulo {number}");
            if let Some(name) = ch["name"].as_str().filter(|s| !s.trim().is_empty()) {
                title.push_str(&format!(" - {name}"));
            }
            chapters.push(chapter(path, id, &title, Some(number as f32))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}/{}", slug(id)?))?;
    if !ASTERIA && doc.select_first("form[method=post]")?.is_some() {
        return Err("source.verification".into());
    }
    let selector = if ASTERIA {
        "main > div > img.block"
    } else {
        "main.contenedor.read img, main > img"
    };
    let mut urls = vec![];
    for el in doc.select(selector)? {
        let src = if ASTERIA {
            el.attr("src")
        } else {
            ["data-lazy-src", "data-src", "data-cfsrc", "src"]
                .iter()
                .find_map(|attr| el.attr(attr))
        };
        urls.push(image(SITE, &src.ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
