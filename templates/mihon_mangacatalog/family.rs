// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaCatalog.kt, including the Manga Maniac layout.
use super::*;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
use std::collections::BTreeSet;

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn find(key: &str) -> Reply<(&'static str, &'static str)> {
    let input = path(key)?.trim_end_matches('/');
    if SLUG == "readblackclovermangaonline"
        && matches!(
            input,
            "manga/black-clover" | "series/black-clover" | "black-clover"
        )
    {
        return TITLES
            .iter()
            .copied()
            .find(|(_, route)| *route == "/chapter/black-clover-chapter-one-shot/")
            .ok_or_else(|| DENIED.into());
    }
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

fn search_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn browse(_: &str, query: &str, page: u32, _: &[FilterValue]) -> Reply<BookPage> {
    let q = search_key(query);
    let books = TITLES
        .iter()
        .filter(|(title, route)| {
            let slug = route
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default();
            page == 1
                && (query.trim().is_empty()
                    || !q.is_empty()
                        && (search_key(title).contains(&q) || search_key(slug).contains(&q)))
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

fn canonical(doc: &Node, url: &str) -> Reply<Option<String>> {
    doc.select_first("link[rel~=canonical][href]")?
        .map(|a| link(url, &a.attr("href").ok_or(INVALID)?))
        .transpose()
}

// The network is transitioning from /manga/{slug} to /series/{id}/{slug}.
// Never let an unrelated canonical page populate the requested book.
fn check_work(doc: &Node, url: &str, route: &str) -> Reply<()> {
    let Some(canonical) = canonical(doc, url)? else {
        return Ok(());
    };
    let base = canonical.split('?').next().ok_or(DENIED)?;
    if base.trim_end_matches('/') == current_url(route).trim_end_matches('/')
        || find(base).is_ok_and(|(_, found)| found == route)
    {
        return Ok(());
    }
    if let Some(slug) = route.trim_matches('/').strip_prefix("manga/")
        && let Some(tail) = path(base)?.trim_end_matches('/').strip_prefix("series/")
        && let Some((id, name)) = tail.split_once('/')
        && !id.is_empty()
        && name == slug
    {
        return Ok(());
    }
    Err(DENIED.into())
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
    check_work(&doc, &url, route)?;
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
    let first = current_url(route);
    let mut url = first.clone();
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for n in 1..=10 {
        let doc = document(&url)?;
        check_work(&doc, &url, route)?;
        append(&doc, &url, registered, route, &mut out, &mut seen)?;
        // The Black Clover selector lives on a chapter. Its next link
        // advances the reader, not the series archive.
        if route == "/chapter/black-clover-chapter-one-shot/" {
            break;
        }
        let Some(next) = doc.select_first("a[rel~=next][href],nav.pagination a.next[href]")? else {
            break;
        };
        let dest = link(&url, &next.attr("href").ok_or(INVALID)?)?;
        let page = n + 1;
        if dest != format!("{first}?page={page}")
            && dest.trim_end_matches('/') != format!("{}/page/{page}", first.trim_end_matches('/'))
        {
            return Err(DENIED.into());
        }
        if n == 10 {
            return Err(LIMIT.into());
        }
        url = dest;
    }
    out.reverse();
    Ok(out)
}

fn append(
    doc: &Node,
    url: &str,
    registered: &str,
    route: &str,
    out: &mut Vec<ChapterRow>,
    seen: &mut BTreeSet<String>,
) -> Reply<()> {
    let dropdown = route == "/chapter/black-clover-chapter-one-shot/";
    let tower = SLUG == "towerofgodmangaonline";
    let title = if dropdown || tower {
        None
    } else if table() {
        label(doc, "h2 > span")?.map(|s| s.trim_start_matches("Manga: ").to_owned())
    } else {
        label(doc, "section.series-overview h1, div.container > h1")?
    };
    let names = series_names(title.or_else(|| Some(registered.into())), None);
    if table() {
        // Select cells in the table's document context. Re-parsing a tr as
        // a standalone fragment can discard its td elements.
        let selector = if SLUG == "readberserkmanga" {
            "a.btn-primary"
        } else {
            "a"
        };
        let rows = doc.select(&format!("tbody > tr:has({selector}) > td:first-child"))?;
        let links = doc.select(&format!("tbody > tr {selector}"))?;
        if rows.len() != links.len() {
            return Err(INVALID.into());
        }
        let dates = doc.select(&format!("tbody > tr:has({selector}) > td:nth-child(2)"))?;
        for (i, (cell, a)) in rows.into_iter().zip(links).enumerate() {
            let href = a.attr("href").ok_or(INVALID)?;
            if href.trim().is_empty() || href.trim().starts_with('#') {
                continue;
            }
            let destination = link(url, &href)?;
            if !seen.insert(destination.trim_end_matches('/').to_owned()) {
                continue;
            }
            let mut row = chapter(destination, cell.text())?;
            row.series = names.clone();
            row.date_upload = dates
                .get(i)
                .and_then(|node| utilities::date(&node.text()).ok());
            out.push(row);
        }
        return Ok(());
    }
    let rows = if dropdown {
        first(doc, "select:has(option[value*='/chapter/'])")?
            .select("option[value*='/chapter/']")?
    } else if tower {
        doc.select("a[href*='/manga/tower-of-god-chapter-']")?
    } else {
        doc.select("div.w-full > div.bg-bg-secondary > div.grid, #chapter-entries li[data-chapter-entry] > a")?
    };
    for n in rows {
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
        let destination = link(url, &href)?;
        if !seen.insert(destination.trim_end_matches('/').to_owned()) {
            continue;
        }
        if out.len() >= 1600 {
            return Err(LIMIT.into());
        }
        let mut row = chapter(destination, title)?;
        row.series = names.clone();
        let date = n
            .select_first("time")?
            .and_then(|t| t.attr("datetime"))
            .or(label(&n, "td:nth-child(2)")?);
        row.date_upload = date.and_then(|s| utilities::date(&s).ok());
        out.push(row);
    }
    Ok(())
}

fn tower_image(url: &str) -> bool {
    origin(url).is_ok_and(|host| {
        host == "https://blogger.googleusercontent.com"
            || host == "https://bp.blogspot.com"
            || host.ends_with(".bp.blogspot.com")
    })
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let doc = document(local(key)?)?;
    if let Some(url) = canonical(&doc, key)?
        && url.trim_end_matches('/') != key.trim_end_matches('/')
    {
        return Err(DENIED.into());
    }
    let selector = match SLUG {
        "towerofgodmangaonline" => {
            "img[src*='blogger.googleusercontent.com'],img[src*='bp.blogspot.com'],img[data-src*='blogger.googleusercontent.com'],img[data-src*='bp.blogspot.com']"
        }
        "readberserkmanga" => "div.pages img.pages__img:not(noscript img)",
        _ => {
            "img.js-page:not(noscript img), img.pages__img:not(noscript img), figure.page-slot > img:not(noscript img)"
        }
    };
    let mut seen = BTreeSet::new();
    let mut urls = vec![];
    for img in doc.select(selector)? {
        if img.attr("aria-hidden").as_deref() == Some("true") {
            continue;
        }
        let src =
            attr(&img, &["data-original", "data-lazy-src", "data-src", "src"]).ok_or(INVALID)?;
        let page = absolute(key, &src)?;
        if SLUG == "towerofgodmangaonline" && !tower_image(&page) {
            continue;
        }
        if seen.insert(page.clone()) {
            urls.push(page);
        }
    }
    Ok(urls)
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let (_, route) = find(url)?;
    details(&format!("{BASE}{route}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_and_slug_search_have_the_same_normalization() {
        assert_eq!(search_key("Chapter   No.  1"), search_key("chapter-no-1"));
    }
    #[test]
    fn tower_artwork_checks_the_origin_not_the_path() {
        assert!(tower_image("https://2.bp.blogspot.com/page.png"));
        assert!(!tower_image(
            "https://other.invalid/blogger.googleusercontent.com/url"
        ));
    }
}
