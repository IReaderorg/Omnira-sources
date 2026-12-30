//! Ritto.kt, Dto.kt and Filters.kt. No follow or session actions.
use crate::{SITE, navigation::*, reader::*, shared::*};
inputs!(public, page, terms, menu, parameter, option_fields);
include!("../../../../../templates/mihon_romance/next_frames.rs");

const FLAGS: &[(&str, &str)] = &[("No", ""), ("Sí", "true")];
const MENUS: &[Menu] = &[
    Menu {
        id: "orden",
        label: "Ordenar por",
        items: &[
            ("Más vistas", "vistas"),
            ("Actualizadas recientemente", "reciente"),
            ("Recién agregadas", "nuevas"),
            ("Más favoritas", "favoritos"),
            ("Título (A-Z)", "titulo"),
        ],
    },
    Menu {
        id: "tipo",
        label: "Tipo",
        items: &[
            ("Todo", ""),
            ("Manga", "MANGA"),
            ("Manhwa", "MANHWA"),
            ("Manhua", "MANHUA"),
            ("One-shot", "ONE_SHOT"),
            ("Doujinshi", "DOUJINSHI"),
            ("OEL", "OEL"),
            ("Otro", "OTRO"),
        ],
    },
    Menu {
        id: "estado",
        label: "Estado",
        items: &[
            ("Todos", ""),
            ("En emisión", "EN_EMISION"),
            ("Finalizado", "FINALIZADO"),
            ("Pausado", "PAUSADO"),
            ("Cancelado", "CANCELADO"),
        ],
    },
    Menu {
        id: "soloConCapitulos",
        label: "Solo con capítulos",
        items: FLAGS,
    },
    Menu {
        id: "esOriginal",
        label: "Solo originales de Ritto",
        items: FLAGS,
    },
    Menu {
        id: "destacada",
        label: "Solo destacadas",
        items: FLAGS,
    },
];
const FIELDS: &[(&str, &str)] = &[
    ("genero", "Género"),
    ("categoria", "Categoría"),
    ("etiqueta", "Etiqueta"),
    ("anioDesde", "Desde el año"),
    ("anioHasta", "Hasta el año"),
];
pub fn filters() -> Vec<FilterDef> {
    MENUS
        .iter()
        .map(Menu::definition)
        .chain(option_fields(FIELDS))
        .collect()
}
pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 180 || path.ends_with('/') {
        return Err(DENIED.into());
    }
    work_path(path, "obra/")
}

fn cards(doc: &Node, skip: usize, more: bool) -> ResultOf<BookPage> {
    let items = doc.select(".v-obra, .ot")?;
    if skip > items.len() {
        return Err(BAD.into());
    }
    let mut books = vec![];
    for row in items.into_iter().skip(skip) {
        if field(&row, ".v-sub, .ot__etq")?
            .ok_or(BAD)?
            .starts_with("Novela")
        {
            continue;
        }
        let path = local(&attr(&row, "a[href]", "href")?.ok_or(BAD)?)?;
        let path = path.trim_end_matches('/');
        validate(path)?;
        books.push(book(
            path,
            &field(&row, ".v-obra-t, .ot__titulo")?.ok_or(BAD)?,
            attr(&row, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        let path = local(q)?;
        if path.starts_with("autor/") || path.starts_with("scan/") {
            let (prefix, _) = path.split_once('/').ok_or(DENIED)?;
            work_path(&path, &format!("{prefix}/"))?;
            return cards(&page(&format!("{SITE}/{path}"))?, 0, false);
        }
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let mut url = format!("{SITE}/catalogo");
    if mode == "search" {
        if !q.is_empty() {
            parameter(&mut url, "busqueda", q);
        }
        for menu in MENUS {
            if !filter_text(f, menu.id).is_empty() {
                let value = menu.selected(f)?;
                if !value.is_empty() {
                    parameter(&mut url, menu.id, value);
                }
            }
        }
        for &(key, _) in FIELDS {
            let v = filter_text(f, key);
            if v == "novela-original" {
                return Err(UNSUPPORTED.into());
            }
            if !v.is_empty() {
                parameter(&mut url, key, v);
            }
        }
    } else {
        parameter(
            &mut url,
            "orden",
            if mode == "popular" {
                "vistas"
            } else {
                "reciente"
            },
        );
    }
    parameter(&mut url, "pagina", &n.to_string());
    let doc = page(&url)?;
    let data = payload(&doc, &["/tandas", "/porTanda", "/total"])?;
    let batch = data["tandas"]
        .as_u64()
        .filter(|&v| v == u64::from(n))
        .ok_or(BAD)?;
    let count = data["porTanda"]
        .as_u64()
        .filter(|&v| (1..=4096).contains(&v))
        .ok_or(BAD)?;
    cards(
        &doc,
        ((batch - 1) * count) as usize,
        batch * count < data["total"].as_u64().ok_or(BAD)?,
    )
}

fn series(path: &str) -> ResultOf<(Node, String, String)> {
    validate(path)?;
    let doc = page(&format!("{SITE}/{path}"))?;
    let title = field(&doc, ".v-fi-t h1")?.ok_or(BAD)?;
    let heading = field(&doc, ".v-fi-t p")?.ok_or(BAD)?;
    let kind = heading.split(" · ").next().ok_or(BAD)?;
    if kind.starts_with("Novela") {
        return Err(DENIED.into());
    }
    Ok((doc, title, kind.to_owned()))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title, kind) = series(path)?;
    let mut genres = vec![kind];
    genres.extend(terms(&doc, ".v-fi-g a")?);
    let mut author = None;
    let mut status = None;
    for dl in doc.select("dl")? {
        let mut key = String::new();
        for el in dl.select("dt, dd")? {
            if el.outer_html().starts_with("<dt") {
                key = el.text();
                continue;
            }
            match key.trim_end_matches(':') {
                "Autor" => author = Some(el.text()),
                "Estado" => status = Some(el.text()),
                _ => {}
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        genres,
        author,
        status,
        description: field(&doc, ".v-sino")?,
        cover_url: cover(attr(&doc, ".v-fi-d img", "src")?.as_deref()),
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
    let (doc, title, _) = series(path)?;
    let data = payload(&doc, &["/filas"])?;
    let mut publication = Publication::titled(&title);
    let mut dates = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for row in array(&data["filas"])? {
        let mut label = required(&row["etiqueta"])?.to_owned();
        if let Some(t) = row["titulo"].as_str().filter(|v| !v.is_empty()) {
            label.push_str(&format!(" - {t}"));
        }
        for edition in array(&row["versiones"])? {
            if !edition["bloqueo"].is_null() || !readable(edition) {
                continue;
            }
            let id = chapter_link(path, required(&edition["href"])?)?;
            // Different teams can share a chapter number. Only an identical
            // edition URL is a duplicate.
            if !seen.insert(id.clone()) {
                continue;
            }
            let item = chapter(path, &id, &label, row["numero"].as_f64().map(|v| v as f32))?;
            let mut teams = vec![required(&edition["scan"])?];
            if let Some(groups) = edition["con"].as_array() {
                teams.extend(groups.iter().filter_map(Value::as_str));
            }
            publication.credit(&item, Some(&teams.join(", ")));
            page.chapters.push(item);
            dates.push(edition["iso"].as_str().unwrap_or_default().to_owned());
        }
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index { page, publication })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = page(&format!("{SITE}/{id}"))?;
    if doc
        .select_first(".v-reserva, input[type=password]")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let data = payload(&doc, &["/servidores"])?;
    let first = array(&data["servidores"])?.first().ok_or(BAD)?;
    if !readable(&data) || !readable(first) {
        return Err(DENIED.into());
    }
    direct(
        array(&first["paginas"])?
            .iter()
            .map(|v| image(SITE, required(v)?))
            .collect::<ResultOf<_>>()?,
    )
}
