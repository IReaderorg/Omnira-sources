//! Apache-2.0. Keiyoushi src/es/zonatmoorgunoriginal, 79b9d048914d.
//! Latest rows contain titles, not series URLs. Never derive a slug from a title.
use super::*;

const OPTIONS: &[Menu] = &[
    Menu {
        id: "filter_by",
        label: "Buscar por",
        items: &[
            ("Título", "title"),
            ("Autor", "author"),
            ("Compañía", "company"),
        ],
    },
    Menu {
        id: "order_item",
        label: "Ordenar por",
        items: &[
            ("Me gusta", "likes_count"),
            ("Alfabético", "alphabetically"),
            ("Puntuación", "score"),
            ("Creación", "creation"),
            ("Fecha estreno", "release_date"),
            ("Núm. capítulos", "num_chapters"),
        ],
    },
    Menu {
        id: "order_dir",
        label: "Dirección",
        items: &[("Descendente", "desc"), ("Ascendente", "asc")],
    },
    Menu {
        id: "type",
        label: "Tipo",
        items: &[
            ("Ver todo", ""),
            ("Manga", "manga"),
            ("Manhua", "manhua"),
            ("Manhwa", "manhwa"),
            ("Webtoon", "webtoon"),
            ("Novela", "novel"),
            ("Comic", "comic"),
            ("One shot", "one_shot"),
            ("Doujinshi", "doujinshi"),
            ("OEL", "oel"),
        ],
    },
    Menu {
        id: "demography",
        label: "Demografía",
        items: &[
            ("Ver todo", ""),
            ("Seinen", "seinen"),
            ("Shoujo", "shoujo"),
            ("Shounen", "shounen"),
            ("Josei", "josei"),
            ("Kodomo", "kodomo"),
        ],
    },
    Menu {
        id: "status",
        label: "Estado",
        items: &[
            ("Ver todo", ""),
            ("En emisión", "ongoing"),
            ("Completado", "completed"),
            ("Finalizado", "ended"),
            ("En pausa", "hiatus"),
            ("Cancelado", "cancelled"),
        ],
    },
];

pub(super) fn filters() -> Vec<FilterDef> {
    let mut fields: Vec<_> = OPTIONS.iter().map(Menu::definition).collect();
    fields.extend(option_fields(&[
        ("genders[]", "Géneros"),
        ("exclude_genders[]", "Excluir géneros"),
    ]));
    fields
}

pub(super) fn library(query: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = format!("{SITE}/biblioteca");
    parameter(&mut url, "title", query.trim());
    parameter(&mut url, "_pg", "1");
    for option in OPTIONS {
        parameter(&mut url, option.id, option.selected(filters)?);
    }
    let mut genres = vec![];
    for key in ["genders[]", "exclude_genders[]"] {
        for label in filter_text(filters, key)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if genres.len() >= 32 {
                return Err(LIMIT.into());
            }
            genres.push((key, label));
        }
    }
    if !genres.is_empty() {
        let doc = page(&format!("{SITE}/biblioteca"))?;
        let mut options = vec![];
        for node in doc.select("label[for^='gender_']")? {
            let field = node.attr("for").ok_or(BAD)?;
            let id = clean(field.strip_prefix("gender_").ok_or(BAD)?)?;
            options.push((id.to_owned(), fold_latin(node.text().trim())));
        }
        let mut seen = BTreeSet::new();
        for (key, label) in genres {
            let term = fold_latin(label);
            let mut hits = options
                .iter()
                .filter(|(id, title)| id == label || title == &term);
            let (id, _) = hits.next().ok_or(BAD)?;
            if hits.next().is_some() || !seen.insert(id) {
                return Err(BAD.into());
            }
            parameter(&mut url, key, id);
        }
    }
    parameter(&mut url, "page", &n.to_string());
    let data = xhr_json(&url)?;
    let doc = public(Node::parse(required(&data["html"])?)?)?;
    catalog_cards("search", query, n, filters, CONFIG.routes[2], &url, doc)
}

pub(super) fn latest(n: u32) -> ResultOf<BookPage> {
    let url = format!("{SITE}/ultimas-subidas?page={n}");
    let doc = page(&url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for row in doc.select(".upload-file-row")? {
        if !shown(&row)? {
            continue;
        }
        let Some(title) = field(&row, ".upc__title")? else {
            continue;
        };
        let mut path = "biblioteca".to_string();
        parameter(&mut path, "title", &title.trim().to_lowercase());
        if let Some(kind) = row.attr("data-zt-type").filter(|s| !s.is_empty()) {
            parameter(&mut path, "type", clean(&kind)?);
        }
        if identity(&path).is_err() || !seen.insert(path.clone()) {
            continue;
        }
        books.push(book(
            &path,
            &title,
            select(&row, "img.upc__img@src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[rel=next]")?.is_some(),
    })
}

pub(super) fn identity(path: &str) -> ResultOf<(String, Option<&str>)> {
    if path.len() > 512 || path.contains("/episode/") {
        return Err(DENIED.into());
    }
    let value = path.strip_prefix("biblioteca?title=").ok_or(DENIED)?;
    let (raw, kind) = match value.split_once("&type=") {
        Some((title, kind)) => (title, Some(clean(kind)?)),
        None => (value, None),
    };
    if raw.contains(['&', '#', '?']) {
        return Err(DENIED.into());
    }
    Ok((link_text(&raw.replace('+', " "))?, kind))
}

pub(super) fn document_for(path: &str) -> ResultOf<Node> {
    let (title, kind) = identity(path)?;
    let mut url = format!("{SITE}/api/search/suggest");
    parameter(&mut url, "q", &title);
    let response = xhr_json(&url)?;
    let mut options = BTreeSet::new();
    for item in array(&response)? {
        if !item["title"]
            .as_str()
            .is_some_and(|name| name.trim().to_lowercase() == title.trim().to_lowercase())
        {
            continue;
        }
        if let Some(kind) = kind
            && !item["type"]
                .as_str()
                .is_some_and(|v| v.eq_ignore_ascii_case(kind))
        {
            continue;
        }
        let Some(link) = item["url"].as_str() else {
            continue;
        };
        let key = route(SITE, link)?;
        if !key.starts_with("library/") {
            continue;
        }
        if let Some(kind) = kind
            && !key
                .split('/')
                .nth(1)
                .is_some_and(|v| v.eq_ignore_ascii_case(kind))
        {
            continue;
        }
        validate(&key)?;
        options.insert(key);
    }
    if options.len() != 1 {
        return Err(BAD.into());
    }
    let target = options.into_iter().next().ok_or(BAD)?;
    let doc = page(&format!("{SITE}/{target}"))?;
    if need(&doc, "h1.zt-hd__title")?.trim().to_lowercase() != title.trim().to_lowercase() {
        return Err(DENIED.into());
    }
    Ok(doc)
}
