// SPDX-License-Identifier: Apache-2.0
// Adapted from MangaWorld.kt and Filters.kt. Host-managed sessions only.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("genres.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

const SORTS: &[(&str, &str)] = &[
    ("Rilevanza", ""),
    ("Più letti", "most_read"),
    ("Meno letti", "less_read"),
    ("Più votati", "top_rated"),
    ("Più recenti", "newest"),
    ("Meno recenti", "oldest"),
    ("A-Z", "a-z"),
    ("Z-A", "z-a"),
];
const STATES: &[(&str, &str)] = &[
    ("In corso", "ongoing"),
    ("Finito", "completed"),
    ("Droppato", "dropped"),
    ("In pausa", "paused"),
    ("Cancellato", "canceled"),
];
const TYPES: &[(&str, &str)] = &[
    ("Doujinshi", "doujinshi"),
    ("Manga", "manga"),
    ("Manhua", "manhua"),
    ("Manhwa", "manhwa"),
    ("Oneshot", "oneshot"),
    ("Thai", "thai"),
    ("Vietnamita", "vietnamese"),
];

pub fn filters() -> Vec<FilterDef> {
    let sort: Vec<_> = SORTS.iter().map(|v| v.0).collect();
    let mut defs = vec![
        input("year", "Anno di uscita"),
        choice("sort", "Ordina per", &sort),
    ];
    for (id, caption, options) in [
        ("status", "Stato", STATES),
        ("type", "Tipologia", TYPES),
        ("genre", "Genere", GENRES),
    ] {
        for &(label, code) in options {
            defs.push(FilterDef::Toggle {
                id: format!("{id}_{code}"),
                label: format!("{caption} · {label}"),
                default: false,
            });
        }
    }
    defs
}

fn archive_filters(url: &mut String, f: &[FilterValue]) -> Reply<()> {
    let year = field(f, "year");
    if !year.is_empty() {
        url.push_str(&format!("&year={}", encode(year)));
    }
    let sort = field(f, "sort");
    let (_, value) = SORTS
        .iter()
        .find(|&&(label, code)| sort == label || sort == code)
        .ok_or(INVALID)?;
    if !value.is_empty() {
        url.push_str(&format!("&sort={}", encode(value)));
    }
    for (id, options) in [("status", STATES), ("type", TYPES), ("genre", GENRES)] {
        let mut chosen = std::collections::BTreeSet::new();
        // Keep saved single selections, numbered genre slots and the comma-separated extension.
        for entry in f.iter().filter(|v| {
            v.id == id
                || (id == "genre"
                    && matches!(
                        v.id.as_str(),
                        "genre_1" | "genre_2" | "genre_3" | "genre_4" | "genre_extra"
                    ))
        }) {
            for token in entry
                .value
                .split(',')
                .map(str::trim)
                .filter(|s| !matches!(*s, "" | "Tutti" | "-"))
            {
                let &(_, code) = options
                    .iter()
                    .find(|&&(label, code)| token == label || token == code)
                    .ok_or(INVALID)?;
                chosen.insert(code);
            }
        }
        for &(_, code) in options {
            if chosen.contains(code) || field(f, &format!("{id}_{code}")) == "true" {
                url.push_str(&format!("&{id}={code}"));
            }
        }
    }
    Ok(())
}

pub fn browse(listing: &str, query: &str, page: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let url = match listing {
        "popular" => format!("{BASE}/archive?sort=most_read&page={page}"),
        "latest" => format!("{BASE}/?page={page}"),
        _ => {
            let mut url = format!("{BASE}/archive?page={page}");
            if !query.is_empty() {
                url.push_str(&format!("&keyword={}", encode(query)));
            }
            archive_filters(&mut url, f)?;
            url
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".archive-grid .archive-card, article.card")? {
        let a = first(&card, ".card-title a")?;
        let key = link(&url, &a.attr("href").ok_or(INVALID)?)?;
        books.push(BookItem {
            key: key.trim_end_matches('/').into(),
            author: None,
            title: attr(&a, &["title"]).unwrap_or_else(|| a.text()),
            cover_url: cover(
                &url,
                card.select_first(".card-cover img")?
                    .and_then(|n| n.attr("src")),
            ),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(".pager a[rel=next]")?.is_some(),
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(key)?;
    let info = first(&doc, ".manga-info")?;
    let mut credits = labels(
        &info,
        ".manga-facts a[href*='author='], .manga-facts a[href*='artist=']",
    )?;
    let mut seen = std::collections::BTreeSet::new();
    credits.retain(|s| seen.insert(s.clone()));
    let mut description = label(&doc, ".manga-plot")?;
    for row in info.select(".manga-alt")? {
        if let Some(heading) = label(&row, "strong")?.filter(|s| s.contains("Titoli alternativi")) {
            let title = row.text();
            let names = title
                .strip_prefix(&heading)
                .unwrap_or("")
                .trim_start_matches(':')
                .trim();
            if !names.is_empty() && names.len() <= 1024 {
                let text = description.get_or_insert_with(String::new);
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&format!("Titoli alternativi: {names}"));
            }
            break;
        }
    }
    if let Some(year) = label(&info, "a[href*='year=']")? {
        let text = description.get_or_insert_with(String::new);
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&format!("Anno di uscita: {year}"));
    }
    Ok(BookDetails {
        key: key.into(),
        title: first(&info, "h1.manga-title")?.text(),
        author: (!credits.is_empty()).then(|| credits.join(", ")),
        description,
        genres: labels(&info, "a[href*='type='], .hero-chips a")?,
        status: label(&info, ".manga-facts a[href*='status=']")?.and_then(|v| {
            match v.to_lowercase().as_str() {
                "in corso" => Some("Ongoing".into()),
                "finito" => Some("Completed".into()),
                "in pausa" => Some("On hiatus".into()),
                "cancellato" => Some("Cancelled".into()),
                _ => None,
            }
        }),
        cover_url: cover(
            key,
            doc.select_first(".manga-cover img")?
                .and_then(|n| n.attr("src")),
        ),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let doc = document(key)?;
    let mut alternatives = Vec::new();
    for node in doc.select(".manga-info .manga-alt")? {
        if let Some(heading) = label(&node, "strong")?.filter(|s| s.contains("Titoli alternativi"))
        {
            let raw = node.text();
            if let Some(aliases) = raw.strip_prefix(&heading).filter(|s| s.len() <= 1024) {
                alternatives.extend(
                    aliases
                        .trim_start_matches(':')
                        .split(',')
                        .map(str::to_owned),
                );
            }
        }
    }
    let names = series_names(label(&doc, ".manga-info h1.manga-title")?, alternatives);
    doc.select(".volume-list .ch-row")?
        .iter()
        .rev()
        .map(|n| {
            let url = link(key, &first(n, "a.ch")?.attr("href").ok_or(INVALID)?)?;
            let mut row = chapter(
                url.split('?').next().ok_or(INVALID)?.into(),
                first(n, ".ch-name")?.text(),
            )?;
            row.series = names.clone();
            row.date_upload = labels(n, ".ch-date")?
                .last()
                .and_then(|s| upload_date(s, None, true));
            row.number = row
                .title
                .to_lowercase()
                .split_once("capitolo ")
                .and_then(|(_, s)| leading_number(s));
            Ok(row)
        })
        .collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let url = match key.split_once('?') {
        Some((_, query)) if query.contains("style=list") => key.to_owned(),
        Some((_, query)) if query.contains("style=pages") => {
            key.replace("style=pages", "style=list")
        }
        Some(_) => format!("{key}&style=list"),
        None => format!("{key}?style=list"),
    };
    images(&document(&url)?, &url, "img.reader-page", &["src"])
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let pieces: Vec<_> = path(url)?.trim_end_matches('/').split('/').collect();
    let ["manga", id, slug, ..] = pieces.as_slice() else {
        return Err(DENIED.into());
    };
    details(&format!("{BASE}/manga/{id}/{slug}"))
}

#[cfg(test)]
mod archive_cases {
    use super::*;

    #[test]
    fn archive_combines_saved_and_new_selections() {
        let mut url = String::new();
        let fields = [
            FilterValue {
                id: "sort".into(),
                value: "Più letti".into(),
            },
            FilterValue {
                id: "status".into(),
                value: "completed".into(),
            },
            FilterValue {
                id: "status_ongoing".into(),
                value: "true".into(),
            },
            FilterValue {
                id: "type_manga".into(),
                value: "true".into(),
            },
            FilterValue {
                id: "type_manhwa".into(),
                value: "true".into(),
            },
            FilterValue {
                id: "genre_1".into(),
                value: "Sci-fi".into(),
            },
            FilterValue {
                id: "genre_extra".into(),
                value: "Sport, Fantasy".into(),
            },
            FilterValue {
                id: "genre_fantasy".into(),
                value: "true".into(),
            },
            FilterValue {
                id: "genre_storico".into(),
                value: "true".into(),
            },
        ];
        archive_filters(&mut url, &fields).expect("valid multi-select archive filters");
        assert_eq!(
            url,
            "&sort=most_read&status=ongoing&status=completed&type=manga&type=manhwa&genre=fantasy&genre=sci-fi&genre=sport&genre=storico"
        );
    }
}
