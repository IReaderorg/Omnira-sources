//! ShadowManga.kt and Dto.kt, distinct mature registration.
//! Only follow a public pagination cursor returned by this catalog.
use crate::{SITE, navigation::*, reader::*, shared::*};
use std::collections::BTreeSet;
inputs!(parameter, option_fields, string, scalar, list);

pub fn filters() -> Vec<FilterDef> {
    let mut defs = option_fields(&[("generos", "Géneros"), ("_exclude", "Excluir")]);
    defs.push(FilterDef::Select {
        id: "orden".into(),
        label: "Orden".into(),
        options: vec!["Recientes".into(), "Más vistos".into(), "A-Z".into()],
    });
    defs
}
fn numeric(s: &str) -> ResultOf<&str> {
    if s.starts_with('0') {
        return Err(DENIED.into());
    }
    decimal(s)
}
pub fn validate(path: &str) -> ResultOf<()> {
    numeric(path.strip_prefix("ext/").unwrap_or(path)).map(|_| ())
}
fn series_key(row: &Value) -> ResultOf<String> {
    if row["externo"] == true || row["id"].is_null() || row["id"] == 0 {
        Ok(format!("ext/{}", numeric(&scalar(&row["smId"])?)?))
    } else {
        Ok(numeric(&scalar(&row["id"])?)?.into())
    }
}
fn catalog_page(mode: &str, q: &str, f: &[FilterValue], cursor: Option<&str>) -> ResultOf<Value> {
    let mut url = format!("{SITE}/api/series-locales/adultos");
    if mode != "search" {
        parameter(
            &mut url,
            "orden",
            if mode == "popular" {
                "vistos"
            } else {
                "recientes"
            },
        );
    }
    parameter(
        &mut url,
        "pageSize",
        if mode == "search" { "24" } else { "48" },
    );
    if let Some(c) = cursor {
        parameter(&mut url, "p", c);
    }
    if mode == "search" {
        if !q.is_empty() {
            parameter(&mut url, "q", q);
        }
        let genres = filter_text(f, "generos");
        if !genres.is_empty() {
            parameter(&mut url, "generos", genres);
        }
        match filter_text(f, "orden") {
            "Más vistos" => parameter(&mut url, "orden", "vistos"),
            "A-Z" => parameter(&mut url, "orden", "az"),
            _ => {}
        }
    }
    xhr_json(&url)
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        let link = local(q)?;
        let path = if let Some(id) = link.strip_prefix("serie/local/") {
            numeric(id)?.to_string()
        } else {
            format!(
                "ext/{}",
                numeric(link.strip_prefix("adultos/manga/o/").ok_or(DENIED)?)?
            )
        };
        return Ok(one_book(details(&path)?));
    }
    if n > 8 {
        return Err(LIMIT.into());
    }
    let mut seen = BTreeSet::new();
    let mut cursor = None;
    for page in 1..=n {
        let data = catalog_page(mode, q, f, cursor.as_deref())?;
        if data["page"].as_u64().is_some_and(|p| p != u64::from(page)) {
            return Err(BAD.into());
        }
        let next = string(&data["pageTokens"]["next"]);
        if let Some(c) = &next {
            if c.len() > 256
                || !c.starts_with("cx_")
                || !c
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                || !seen.insert(c.clone())
            {
                return Err(DENIED.into());
            }
        }
        if page < n {
            cursor = Some(next.ok_or(UNSUPPORTED)?);
            continue;
        }
        let mut books = vec![];
        let excluded = filter_text(f, "_exclude");
        let mut keys = BTreeSet::new();
        for row in array(&data["items"])? {
            if !readable(row) || (mode != "search" && row["externo"] == true) {
                continue;
            }
            let tags = list(&row["generos"], "");
            if excluded
                .split(',')
                .map(str::trim)
                .any(|x| !x.is_empty() && tags.iter().any(|s| s.eq_ignore_ascii_case(x)))
            {
                continue;
            }
            let key = series_key(row)?;
            if keys.insert(key.clone()) {
                books.push(book(
                    &key,
                    required(&row["titulo"])?,
                    row["portadaUrl"].as_str(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: next.is_some() && n < 8,
        });
    }
    Err(LIMIT.into())
}

fn work(path: &str) -> ResultOf<Value> {
    validate(path)?;
    let row = xhr_json(&format!("{SITE}/api/series-locales/{path}"))?;
    let (field, expected) = path
        .strip_prefix("ext/")
        .map_or(("id", path), |s| ("smId", s));
    if scalar(&row[field])? != expected || !readable(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = work(path)?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["titulo"])?.into(),
        cover_url: cover(row["portadaUrl"].as_str()),
        author: string(&row["autor"]),
        genres: list(&row["generos"], ""),
        description: string(&row["descripcion"]),
        status: if path.starts_with("ext/") {
            Some("Completed".into())
        } else {
            string(&row["estado"])
        },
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
    let row = work(path)?;
    let mut publication = Publication::titled(required(&row["titulo"])?);
    if path.starts_with("ext/") {
        let id = if row.get("capituloId").is_none() {
            "1".to_owned()
        } else {
            scalar(&row["capituloId"])?
        };
        page.chapters
            .push(chapter(path, numeric(&id)?, "Capítulo 1", Some(1.0))?);
        publication.current_index = Some(row);
    } else {
        let mut units = vec![];
        for part in array(&row["capitulos"])? {
            if !readable(part) {
                continue;
            }
            let number = part["numeroCapitulo"].as_f64().ok_or(BAD)?;
            let mut title = format!("Capítulo {number}");
            if let Some(t) = string(&part["titulo"]) {
                title.push_str(&format!(" - {t}"));
            }
            let item = chapter(
                path,
                numeric(&scalar(&part["id"])?)?,
                &title,
                Some(number as f32),
            )?;
            units.push((
                number,
                item,
                string(&part["fechaSubida"]).unwrap_or_default(),
            ));
        }
        units.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut dates = vec![];
        for (_, item, date) in units {
            page.chapters.push(item);
            dates.push(date);
        }
        upload_dates(&mut page.chapters, &dates);
    }
    Ok(Index { page, publication })
}
pub fn images(path: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let key: &str = path;
    let external = key.starts_with("ext/");
    let resource = if external {
        key.to_string()
    } else {
        format!("{key}/capitulos/{}", numeric(id)?)
    };
    let data = xhr_json(&format!("{SITE}/api/series-locales/{resource}/paginas"))?;
    let pages = array(&data["paginas"])?;
    if !readable(&data)
        || (external
            && path.index()?["totalPaginas"]
                .as_u64()
                .is_some_and(|v| v > 0 && v != pages.len() as u64))
    {
        return Err(DENIED.into());
    }
    direct(
        pages
            .iter()
            .map(|v| image(SITE, required(v)?))
            .collect::<ResultOf<_>>()?,
    )
}
