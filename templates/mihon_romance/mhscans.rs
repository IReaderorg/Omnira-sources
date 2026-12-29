//! Apache-2.0. Keiyoushi src/es/mhscans MHScans.kt and Filters.kt.
use super::*;

const SORT: &[(&str, &str)] = &[
    ("Más visto", "views"),
    ("Más reciente", "latest"),
    ("Actualizado", "updated"),
    ("Mejor valorado", "rating"),
    ("A-Z", "title"),
];
const TYPE: &[(&str, &str)] = &[
    ("Todos", ""),
    ("Manga", "Manga"),
    ("Manhwa", "Manhwa"),
    ("Manhua", "Manhua"),
    ("Doujinshi", "Doujinshi"),
    ("Otro", "Other"),
];
const STATUS: &[(&str, &str)] = &[
    ("Todos", ""),
    ("En curso", "Ongoing"),
    ("Completado", "Completed"),
    ("En pausa", "Hiatus"),
    ("Cancelado", "Cancelled"),
];
const OPTIONS: &[Menu] = &[
    Menu {
        id: "sort",
        label: "Ordenar por",
        items: SORT,
    },
    Menu {
        id: "type",
        label: "Tipo",
        items: TYPE,
    },
    Menu {
        id: "status",
        label: "Estado",
        items: STATUS,
    },
];

pub(super) fn filters() -> Vec<FilterDef> {
    let mut filters: Vec<_> = OPTIONS.iter().map(Menu::definition).collect();
    filters.push(FilterDef::Text {
        id: "genre".into(),
        label: "Género".into(),
    });
    filters
}

pub(super) fn search(q: &str, n: u32, f: &[FilterValue]) -> ResultOf<String> {
    let mut url = format!("{SITE}/library");
    if !q.is_empty() {
        parameter(&mut url, "q", q);
    }
    for &Menu {
        id, items: options, ..
    } in OPTIONS
    {
        let input = filter_text(f, id);
        let value = if input.is_empty() {
            options[0].1
        } else {
            options
                .iter()
                .find(|(label, value)| input == *label || input == *value)
                .ok_or(BAD)?
                .1
        };
        if !value.is_empty() {
            parameter(&mut url, id, value);
        }
    }
    let genre = filter_text(f, "genre");
    if !genre.is_empty() {
        let roster = page(&format!("{SITE}/library"))?;
        let mut found = false;
        for item in roster.select("a.dd-opt[href*='genre=']")? {
            let Some(href) = item.attr("href") else {
                continue;
            };
            let link = at(SITE, &href)?;
            if origin(&link)? != SITE {
                continue;
            }
            let Some(value) = link
                .split_once('?')
                .and_then(|(_, q)| q.split('&').find_map(|a| a.strip_prefix("genre=")))
            else {
                continue;
            };
            if value == genre
                || value == omnira_source_sdk::simple::encode_query_component(genre)
                || item.text().trim().eq_ignore_ascii_case(genre)
            {
                if value.is_empty()
                    || value.len() > 240
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._%+".contains(&b))
                {
                    return Err(BAD.into());
                }
                // Reuse only the single published query value, never its URL.
                url.push_str("&genre=");
                url.push_str(value);
                found = true;
                break;
            }
        }
        if !found {
            return Err("source.removed".into());
        }
    }
    parameter(&mut url, "page", &n.to_string());
    Ok(url)
}

pub(super) fn describe(doc: &Node, info: &mut BookDetails) -> ResultOf<()> {
    let mut author = None;
    let mut artist = None;
    for row in doc.select(".comic-credit-box")? {
        let Some(value) = field(&row, ".comic-credit-box__val")?.filter(|s| s != "—") else {
            continue;
        };
        match field(&row, ".comic-credit-box__label")?
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "autor" if author.is_none() => author = Some(value),
            "artista" if artist.is_none() => artist = Some(value),
            _ => {}
        }
    }
    if author == artist {
        artist = None;
    }
    let credits = author.into_iter().chain(artist).collect::<Vec<_>>();
    if !credits.is_empty() {
        info.author = Some(credits.join(", "));
    }
    info.status = match info.status.as_deref().map(str::to_lowercase).as_deref() {
        Some("en emisión") => Some("Ongoing".into()),
        Some("completado") => Some("Completed".into()),
        Some("en hiato") => Some("Hiatus".into()),
        Some("cancelado" | "cancelled") => Some("Cancelled".into()),
        _ => None,
    };
    Ok(())
}

pub(super) fn date(raw: String) -> String {
    let folded = fold_latin(&raw);
    let Some((_, tail)) = folded.split_once("hace ") else {
        return raw;
    };
    let mut parts = tail.split_whitespace();
    let Some(amount) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
        return raw;
    };
    let Some(unit) = parts.next() else {
        return raw;
    };
    for (key, label) in [
        ("min", "minute"),
        ("h", "hour"),
        ("d", "day"),
        ("sem", "week"),
        ("mes", "month"),
        ("a", "year"),
    ] {
        if unit.starts_with(key) {
            return format!("{amount} {label}{} ago", if amount == 1 { "" } else { "s" });
        }
    }
    raw
}
