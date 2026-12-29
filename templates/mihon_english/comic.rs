// SPDX-License-Identifier: Apache-2.0
// Standalone webcomics with author-defined archives. Each strip remains
// independently selectable, including the multi-panel and paginated readers.
use super::*;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");

pub const RELATED: Option<Related> = None;
pub fn direct() -> Option<LinkHandler> {
    Some(details)
}
pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn browse(_: &str, q: &str, page: u32, _: &[FilterValue]) -> Reply<BookPage> {
    let q = q.to_lowercase();
    let books = ARCHIVES
        .iter()
        .filter(|(_, t, _)| page == 1 && t.to_lowercase().contains(&q))
        .map(|(route, title, author)| BookItem {
            key: format!("{BASE}{route}"),
            title: title.to_string(),
            author: Some(author.to_string()),
            cover_url: None,
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let (_, title, author) = ARCHIVES
        .iter()
        .find(|(r, _, _)| format!("{BASE}{r}") == key)
        .ok_or(DENIED)?;
    Ok(BookDetails {
        key: key.into(),
        title: title.to_string(),
        author: Some(author.to_string()),
        cover_url: None,
        status: None,
        description: None,
        genres: vec![],
    })
}

#[test]
fn archive_listings_and_details_do_not_require_covers() -> Reply<()> {
    let page = browse("", "", 1, &[])?;
    assert!(!page.books.is_empty());
    assert_eq!(page.books.len(), ARCHIVES.len());
    for book in page.books {
        assert!(book.cover_url.is_none());
        let item = details(&book.key)?;
        assert_eq!(item.key, book.key);
        assert!(item.cover_url.is_none());
    }
    assert!(matches!(details("https://unknown.invalid/"), Err(error) if error == DENIED));
    Ok(())
}

fn comics() -> Reply<Vec<ChapterRow>> {
    let mut out = vec![];
    for n in 1..=8 {
        let response_data = http::get(format!(
            "{BASE}/wp-json/wp/v2/comic?order=asc&per_page=100&page={n}&_fields=slug%2Ctitle%2Cdate_gmt"
        ))?;
        let total = response_data
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("X-WP-TotalPages"))
            .and_then(|(_, s)| s.parse::<u32>().ok());
        let items: Vec<serde_json::Value> =
            serde_json::from_str(&response(response_data)?).map_err(|_| INVALID)?;
        let more = total.map_or(items.len() == 100, |last| n < last);
        for item in items {
            let slug = item["slug"]
                .as_str()
                .filter(|s| !s.is_empty() && !s.contains(['/', ':', '?']))
                .ok_or(INVALID)?;
            let number = out.len() + 1;
            let title = item["title"]["rendered"].as_str().ok_or(INVALID)?;
            let mut entry = chapter(
                format!("{BASE}/comic/{slug}/"),
                format!("#{number}. {}", Node::parse(title)?.text()),
            )?;
            entry.number = Some(number as f32);
            entry.date_upload = item["date_gmt"]
                .as_str()
                .and_then(|s| utilities::date(&format!("{s}Z")).ok());
            out.push(entry);
        }
        if !more {
            return Ok(out);
        }
    }
    Err(LIMIT.into())
}

fn patches() -> Reply<Vec<ChapterRow>> {
    let mut url = format!("{BASE}/search/?search=");
    let mut rows = vec![];
    let mut offset = None;
    for _ in 0..8 {
        let doc = document(&url)?;
        let current = match offset {
            Some(n) => n,
            None => {
                let a = first(&doc, "div > div:first-of-type > div:first-of-type > a")?;
                let href = link(&url, &a.attr("href").ok_or(INVALID)?)?;
                path(&href)?
                    .trim_end_matches('/')
                    .parse::<u32>()
                    .map_err(|_| INVALID)?
            }
        };
        for a in doc.select("div > div > div:first-of-type > a")? {
            let page = link(&url, &a.attr("href").ok_or(INVALID)?)?;
            let n = path(&page)?
                .trim_end_matches('/')
                .parse::<u32>()
                .map_err(|_| INVALID)?;
            let mut row = chapter(page, format!("#{n} - {}", a.text()))?;
            row.number = Some(n as f32);
            rows.push(row);
        }
        if current <= 10 {
            rows.push(chapter(format!("{BASE}/1/"), "#1 - The One".into())?);
            rows.reverse();
            return Ok(rows);
        }
        offset = Some(current - 10);
        url = format!("{BASE}/search/?search=&id={}", current - 10);
    }
    Err(LIMIT.into())
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    details(key)?;
    if SLUG == "nortverse" {
        return comics();
    }
    if SLUG == "patchfriday" {
        return patches();
    }
    let mut rows = vec![];
    let mut doc = document(key)?;
    match SLUG {
        "visionhaze" => {
            let names = doc.select(".archive")?;
            let blocks = doc.select(".archivepayload")?;
            if names.len() != blocks.len() {
                return Err(INVALID.into());
            }
            for (section, block) in names.iter().zip(blocks) {
                let name = first(section, "b")?.text();
                for a in block.select("a")? {
                    let url = link(key, &a.attr("href").ok_or(INVALID)?)?;
                    let n = url
                        .rsplit_once("?p=")
                        .and_then(|p| p.1.parse::<u32>().ok())
                        .ok_or(INVALID)?;
                    let mut row = chapter(
                        format!("{BASE}/comic/p{n:03}.png"),
                        format!("Page {} - {name}", a.text()),
                    )?;
                    row.number = Some(n as f32);
                    rows.push(row);
                }
            }
            return Ok(rows);
        }
        "vixenlogic" => {
            for a in doc.select("a:has(> .comic-item)")? {
                let mut row = chapter(
                    link(key, &a.attr("href").ok_or(INVALID)?)?,
                    first(&a, ".comic-title")?.text(),
                )?;
                row.date_upload = a
                    .select_first(".comic-post-date")?
                    .and_then(|n| upload_date(&n.text(), None, false));
                rows.push(row);
            }
        }
        "oglaf" => {
            for a in doc.select("a:has(img[width='400'])")? {
                let url = link(key, &a.attr("href").ok_or(INVALID)?)?;
                let name = path(&url)?.trim_end_matches('/').to_owned();
                rows.push(chapter(url, name)?);
            }
        }
        "fairiesvstentacles" => {
            for a in doc.select("option[data-webcomic-url]")? {
                rows.push(chapter(
                    link(key, &a.attr("data-webcomic-url").ok_or(INVALID)?)?,
                    a.text(),
                )?);
            }
        }
        "randowiz" => {
            let mut base = key.to_owned();
            for index in 0..8 {
                for card in doc.select(".has-post-thumbnail")? {
                    let a = first(&card, ".elementor-post__title a")?;
                    let mut row = chapter(link(&base, &a.attr("href").ok_or(INVALID)?)?, a.text())?;
                    row.date_upload = card
                        .select_first(".elementor-post-date")?
                        .and_then(|n| upload_date(&n.text(), None, true));
                    rows.push(row);
                }
                let Some(next) = doc.select_first(".next")?.and_then(|n| n.attr("href")) else {
                    break;
                };
                if index == 7 {
                    return Err(LIMIT.into());
                }
                base = link(&base, &next)?;
                doc = document(&base)?;
            }
        }
        _ => return Err(UNSUPPORTED.into()),
    }
    rows.reverse();
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let route = path(key)?;
    match SLUG {
        "visionhaze" => {
            route
                .strip_prefix("comic/p")
                .and_then(|s| s.strip_suffix(".png"))
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or(DENIED)?;
            Ok(vec![key.into()])
        }
        "nortverse" => {
            let slug = route
                .strip_prefix("comic/")
                .and_then(|s| s.strip_suffix('/'))
                .filter(|s| !s.contains('/'))
                .ok_or(DENIED)?;
            let body = get(&format!(
                "{BASE}/wp-json/wp/v2/comic?slug={}&_fields=content",
                omnira_source_sdk::simple::encode_query_component(slug)
            ))?;
            let items: serde_json::Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
            let html = items[0]["content"]["rendered"].as_str().ok_or(INVALID)?;
            images(&Node::parse(html)?, key, "img", &["src"])
        }
        "oglaf" => {
            let mut url = key.to_owned();
            let mut urls = vec![];
            for _ in 0..8 {
                let page = document(&url)?;
                urls.push(absolute(
                    &url,
                    &first(&page, "img#strip")?.attr("src").ok_or(INVALID)?,
                )?);
                let Some(next) = page
                    .select_first("a[rel=next]")?
                    .and_then(|n| n.attr("href"))
                else {
                    return Ok(urls);
                };
                let candidate = link(&url, &next)?;
                let Some(suffix) = candidate.strip_prefix(key) else {
                    return Ok(urls);
                };
                if suffix.trim_matches('/').parse::<u32>().is_err() {
                    return Ok(urls);
                }
                url = candidate;
            }
            Err(LIMIT.into())
        }
        _ => {
            let selector = match SLUG {
                "patchfriday" => "div#strip_image img",
                "vixenlogic" => "#comic p a img",
                "fairiesvstentacles" => "div.webcomic-media img",
                "randowiz" => ".elementor-widget-theme-post-content img",
                _ => return Err(UNSUPPORTED.into()),
            };
            images(&document(key)?, key, selector, &["src"])
        }
    }
}
