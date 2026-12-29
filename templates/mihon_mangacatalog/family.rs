// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaCatalog.kt, including the Manga Maniac layout.
use super::*;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn find(key: &str) -> Reply<(&'static str, &'static str)> {
    let input = path(key)?.trim_end_matches('/');
    let slug = match input.rsplit('/').next().ok_or(DENIED)? {
        "solo-leveling-novel" if SLUG == "readsololevelingmangamanhwaonline" => {
            "solo-leveling-light-novel"
        }
        value => value,
    };
    TITLES
        .iter()
        .find(|(_, route)| {
            let current = route.trim_matches('/');
            input == current
                || (current.rsplit('/').next() == Some(slug)
                    && (input == slug
                        || input.strip_prefix("manga/") == Some(slug)
                        || input.strip_prefix("series/") == Some(slug)
                        || SLUG == "readsololevelingmangamanhwaonline"
                            && matches!(
                                input,
                                "solo-leveling-novel"
                                    | "manga/solo-leveling-novel"
                                    | "series/solo-leveling-novel"
                            )))
        })
        .copied()
        .ok_or_else(|| DENIED.into())
}

fn current_url(route: &str) -> String {
    if SLUG == "towerofgodmangaonline" && route == "/manga/tower-of-god/" {
        format!("{BASE}/")
    } else {
        format!("{BASE}{route}")
    }
}

pub fn browse(_: &str, query: &str, page: u32, _: &[FilterValue]) -> Reply<BookPage> {
    let q = query.to_lowercase();
    let slug = q.replace(' ', "-");
    let books = TITLES
        .iter()
        .filter(|(title, route)| {
            page == 1
                && (title.to_lowercase().contains(&q)
                    || route
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .is_some_and(|s| s.contains(&slug)))
        })
        .map(|(title, route)| BookItem {
            key: format!("{BASE}{route}"),
            title: title.to_string(),
            author: None,
            cover_url: None,
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn table() -> bool {
    matches!(SLUG, "readberserkmanga" | "readonepunchmanmangaonlinetwo")
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let (name, route) = find(key)?;
    let mut row = BookDetails {
        key: key.into(),
        title: name.into(),
        cover_url: None,
        author: None,
        description: None,
        genres: vec![],
        status: None,
    };
    if route == "/chapter/black-clover-chapter-one-shot/" {
        return Ok(row);
    }
    let url = current_url(route);
    let doc = document(&url)?;
    if SLUG == "towerofgodmangaonline" {
        row.description = doc
            .select_first("meta[property='og:description']")?
            .and_then(|n| n.attr("content"));
        row.cover_url = cover(
            &url,
            doc.select_first("meta[property='og:image']")?
                .and_then(|n| n.attr("content")),
        );
    } else if table() {
        row.title = first(&doc, "h2 > span")?
            .text()
            .trim_start_matches("Manga: ")
            .to_owned();
        row.description = label(&doc, "div.card-body > p")?;
        row.cover_url = cover(
            &url,
            doc.select_first(".card-img-right")?
                .and_then(|n| n.attr("src")),
        );
    } else if let Some(section) = doc.select_first("section.series-overview")? {
        row.title = first(&section, "h1")?.text();
        row.genres = labels(&section, ".genre-list a")?;
        row.description = label(&section, ".series-description")?;
        row.cover_url = cover(
            &url,
            section
                .select_first(".series-cover img")?
                .and_then(|n| n.attr("src")),
        );
        let mut status_field = false;
        for field in section.select(".series-facts dt, .series-facts dd")? {
            if field.outer_html().starts_with("<dt") {
                status_field = field.text().trim().trim_end_matches(':') == "Status";
                continue;
            }
            if !status_field {
                continue;
            }
            status_field = false;
            match field.text().trim() {
                "publishing" => row.status = Some("Ongoing".into()),
                "finished" => row.status = Some("Completed".into()),
                _ => (),
            }
        }
    } else {
        row.title = first(&doc, "div.container > h1")?.text();
        row.description = label(&doc, "div.bg-bg-secondary > div.px-6 > div.flex-col")?.map(|s| {
            s.split_once("Description")
                .map_or(s.as_str(), |(_, text)| text)
                .trim()
                .to_owned()
        });
        row.cover_url = cover(
            &url,
            doc.select_first("div.flex > img")?
                .and_then(|n| n.attr("src")),
        );
    }
    Ok(row)
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let (registered, route) = find(key)?;
    let url = current_url(route);
    let doc = document(&url)?;
    let dropdown = route == "/chapter/black-clover-chapter-one-shot/";
    let tower = SLUG == "towerofgodmangaonline";
    let title = if dropdown || tower {
        None
    } else if table() {
        label(&doc, "h2 > span")?.map(|s| s.trim_start_matches("Manga: ").to_owned())
    } else {
        label(&doc, "section.series-overview h1, div.container > h1")?
    };
    let names = series_names(title.or_else(|| Some(registered.into())), None);
    let rows = if dropdown {
        first(&doc, "select")?.select("option[value*='/chapter/']")?
    } else if tower {
        doc.select("a[href*='/manga/tower-of-god-chapter-']")?
    } else if table() {
        doc.select("tbody > tr")?
    } else {
        doc.select("div.w-full > div.bg-bg-secondary > div.grid, #chapter-entries li[data-chapter-entry] > a")?
    };
    let mut out = vec![];
    for n in rows.into_iter().rev() {
        let (href, title) = if dropdown {
            (
                format!("{}/", n.attr("value").ok_or(INVALID)?.trim_end_matches('/')),
                n.text().replace("CH#", "Chapter"),
            )
        } else if tower {
            let url = n.attr("href").ok_or(INVALID)?;
            let num: String = url
                .split("chapter-")
                .nth(1)
                .ok_or(INVALID)?
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            (url, format!("Chapter {num}"))
        } else if table() {
            let selector = if SLUG == "readberserkmanga" {
                "a.btn-primary"
            } else {
                "a"
            };
            (
                first(&n, selector)?.attr("href").ok_or(INVALID)?,
                first(&n, "td:first-child")?.text(),
            )
        } else if let Some(url) = n.attr("href") {
            (url, first(&n, ".chapter-row-copy")?.text())
        } else {
            let a = first(&n, ".col-span-4 > a")?;
            let mut name = a.text();
            if let Some(sub) = label(&n, ".text-xs:not(a)")? {
                name.push_str(&format!(" - {sub}"));
            }
            (a.attr("href").ok_or(INVALID)?, name)
        };
        if href.trim().is_empty() || href.trim().starts_with('#') {
            continue;
        }
        let mut row = chapter(link(&url, &href)?, title)?;
        row.series = names.clone();
        let date = n
            .select_first("time")?
            .and_then(|t| t.attr("datetime"))
            .or(label(&n, "td:nth-child(2)")?);
        row.date_upload = date.and_then(|s| utilities::date(&s).ok());
        out.push(row);
    }
    Ok(out)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    // The series URL supplies the index. Resolve each image against the
    // selected chapter, including the table and one-shot dropdown variants.
    let doc = document(local(key)?)?;
    match SLUG {
        "towerofgodmangaonline" => {
            let mut urls = images(
                &doc,
                key,
                "img[src*='blogger.googleusercontent.com'], img[src*='bp.blogspot.com']",
                &["src"],
            )?;
            let mut seen = std::collections::BTreeSet::new();
            urls.retain(|v| seen.insert(v.clone()));
            Ok(urls)
        }
        "readberserkmanga" => images(&doc, key, "div.pages img.pages__img", &["src"]),
        _ => images(
            &doc,
            key,
            "img.js-page:not(noscript img), img.pages__img, figure.page-slot > img",
            &["data-src", "src"],
        ),
    }
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let (_, route) = find(url)?;
    details(&format!("{BASE}{route}"))
}
