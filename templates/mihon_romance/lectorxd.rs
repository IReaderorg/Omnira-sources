//! Apache-2.0. Keiyoushi src/es/lectorxd at 79b9d048914d.
//! Only the general audience catalogue is available on this registration.
use super::*;

const ORDER: Menu = Menu {
    id: "orderBy",
    label: "Ordenar por",
    items: &[
        ("Recientes", "recent"),
        ("Mejor valorados", "rating"),
        ("Más vistos", "views"),
        ("Más gente leyendo", "leyendo"),
        ("Más gente por leer", "por_leer"),
        ("Más completados", "completado"),
        ("Más capítulos", "chapters"),
    ],
};
const KIND: Menu = Menu {
    id: "types",
    label: "Tipo",
    items: &[
        ("Todos", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("One Shot", "one_shot"),
    ],
};
const STATE: Menu = Menu {
    id: "status",
    label: "Estado",
    items: &[
        ("Todos", ""),
        ("En emisión", "en_emision"),
        ("Completado", "completado"),
    ],
};
const DEMO: Menu = Menu {
    id: "demographics",
    label: "Demografía",
    items: &[
        ("Todos", ""),
        ("Shounen", "shounen"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Josei", "josei"),
    ],
};

pub(super) fn filters() -> Vec<FilterDef> {
    vec![
        ORDER.definition(),
        STATE.definition(),
        KIND.definition(),
        DEMO.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "Géneros (nombres o ID separados por comas)".into(),
        },
    ]
}

pub(super) fn series(path: &str) -> ResultOf<(&str, &str)> {
    let (kind, slug) = path.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
    if !matches!(
        kind,
        "manga" | "manhwa" | "manhua" | "one_shot" | "one-shot"
    ) {
        return Err(DENIED.into());
    }
    Ok((kind, clean(slug)?))
}

fn tags(input: &str) -> ResultOf<String> {
    let doc = page(&format!(
        "{SITE}/catalogo?adult=safe&filters=true&orderBy=recent"
    ))?;
    let mut choices = Vec::new();
    for label in doc.select("#categoryOptions label[data-category-name]")? {
        let Some(name) = select(&label, "@data-category-name")? else {
            continue;
        };
        let Some(id) = select(&label, "input[name=tags]@value")? else {
            continue;
        };
        if decimal(&id).is_ok() {
            choices.push((fold_latin(&name), id));
        }
    }
    let mut result = Vec::new();
    for term in input.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let target = fold_latin(term);
        let mut found = false;
        for (name, id) in &choices {
            if name == &target || id == term {
                found = true;
                if !result.contains(id) {
                    result.push(id.clone());
                }
                if result.len() > 64 {
                    return Err(LIMIT.into());
                }
            }
        }
        if !found {
            return Err(BAD.into());
        }
    }
    if result.is_empty() {
        return Err(BAD.into());
    }
    Ok(result.join(","))
}

fn image_src(node: &Node) -> ResultOf<Option<String>> {
    let Some(src) = select(node, "@data-src|data-lazy-src|src")? else {
        return Ok(None);
    };
    if src.starts_with("data:") {
        return Ok(None);
    }
    image(SITE, &src).map(Some)
}

pub(super) fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let sort = if mode == "popular" {
        "rating"
    } else {
        ORDER.selected(f)?
    };
    let mut url = format!("{SITE}/catalogo?adult=safe&filters=true&orderBy={sort}");
    if n > 1 {
        parameter(&mut url, "page", &n.to_string());
    }
    if !q.is_empty() {
        parameter(&mut url, "search", q);
    }
    if mode == "search" {
        for opt in [KIND, STATE, DEMO] {
            let v = opt.selected(f)?;
            if !v.is_empty() {
                parameter(&mut url, opt.id, v);
            }
        }
        let tag = filter_text(f, "tags");
        if !tag.is_empty() {
            parameter(&mut url, "tags", &tags(tag)?);
        }
    }
    let doc = page(&url)?;
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for row in doc.select(CONFIG.cards[0])? {
        let Some(raw) = select(&row, "@href")? else {
            continue;
        };
        let Ok(path) = route(&url, &raw) else {
            continue;
        };
        if series(&path).is_err() || !seen.insert(path.clone()) {
            continue;
        }
        let Some(title) = field(&row, "h4")? else {
            continue;
        };
        let poster = match row.select_first("img[src], img[data-src], img[data-lazy-src]")? {
            Some(node) => image_src(&node)?.and_then(|url| cover(Some(&url))),
            None => None,
        };
        books.push(book(&path, &title, poster.as_deref())?);
    }
    let has_next_page = doc.select_first(CONFIG.next)?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub(super) fn describe(doc: &Node, info: &mut BookDetails) -> ResultOf<()> {
    let mut seen = BTreeSet::new();
    info.genres.clear();
    for a in doc.select(CONFIG.info[5])? {
        let Some(link) = a.attr("href") else { continue };
        let name = a.text().trim().to_owned();
        if !name.is_empty()
            && query_arg(&link, "tags").is_some_and(|s| decimal(s).is_ok())
            && seen.insert(name.clone())
        {
            info.genres.push(name);
        }
    }
    for (label, value) in doc
        .select("span:has(+ *)")?
        .iter()
        .zip(doc.select("span + *")?)
    {
        if fold_latin(label.text().trim()) == "titulos alternativos" {
            detail_line(&mut info.description, "Títulos alternativos", &value.text());
            break;
        }
    }
    if let Some(parent) = doc.select_first("*:has(> * > h1)")? {
        let status = fold_latin(&parent.text());
        info.status = if status.contains("completado") {
            Some("Completed".into())
        } else if status.contains("en emision") {
            Some("Ongoing".into())
        } else {
            None
        };
    }
    if let Some(id) = select(doc, "footer[id^='rating-help-']@id")?
        && let Some(id) = id
            .strip_prefix("rating-help-")
            .filter(|id| clean(id).is_ok())
    {
        let mut url = format!("{SITE}/api/mangas/rating-summary");
        parameter(&mut url, "id", id);
        let data = xhr_json(&url)?;
        spanish_rating(info, string(&data["average"]), true);
    }
    Ok(())
}

pub(super) fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (kind, slug) = series(path)?;
    let route = id
        .strip_prefix(&format!("{kind}/{slug}/leer/"))
        .ok_or(DENIED)?;
    if let Some((num, group)) = route.split_once("?g=") {
        clean(num)?;
        decimal(group)?;
    } else {
        clean(route)?;
    }
    let doc = page(&format!("{SITE}/{id}"))?;
    let mut seen = BTreeSet::new();
    let mut urls = vec![];
    for img in doc.select(CONFIG.images[0])? {
        if let Some(url) = image_src(&img)?
            && seen.insert(url.clone())
        {
            urls.push(url);
        }
    }
    direct(urls)
}
