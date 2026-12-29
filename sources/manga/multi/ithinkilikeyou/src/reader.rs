//! Keiyoushi src/all/ithinkilikeyou, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use serde_json::Value;
use std::collections::HashSet;

fn slug(key: &str) -> ResultOf<&str> {
    key.strip_prefix("series/")
        .filter(|s| {
            !s.is_empty()
                && s.len() < 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
        .ok_or_else(|| DENIED.into())
}

fn series(key: Option<&str>) -> ResultOf<Vec<BookDetails>> {
    let mut url = format!("{}/wp-json/wp/v2/series?", SITE.base());
    if let Some(key) = key {
        url.push_str(&format!("slug={}&", slug(key)?));
    }
    url.push_str("per_page=100&_embed=wp%3Afeaturedmedia%2Cwp%3Aterm&_fields=id%2Cslug%2Ctitle%2Ccontent%2C_links.wp%3Afeaturedmedia%2C_links.wp%3Aterm%2C_embedded");
    let data: Vec<Value> = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
    let mut result = vec![];
    for row in data {
        let key = format!("series/{}", row["slug"].as_str().ok_or(INVALID)?);
        slug(&key)?;
        let title = Node::parse(row["title"]["rendered"].as_str().ok_or(INVALID)?)?.text();
        let description = row["content"]["rendered"]
            .as_str()
            .filter(|s| !s.contains("patron_only"))
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text());
        let embedded = &row["_embedded"];
        let cover_url = embedded["wp:featuredmedia"][0]["source_url"]
            .as_str()
            .and_then(|s| SITE.image(s).ok());
        let mut genres = vec![];
        for group in embedded["wp:term"].as_array().into_iter().flatten() {
            for term in group.as_array().into_iter().flatten() {
                if let Some(name) = term["name"].as_str() {
                    genres.push(Node::parse(name)?.text());
                }
            }
        }
        result.push(BookDetails {
            key,
            title,
            description,
            cover_url,
            genres,
            author: None,
            status: None,
        });
    }
    Ok(result)
}

fn route(link: &str) -> ResultOf<String> {
    let path = link
        .strip_prefix(SITE.base())
        .unwrap_or(link)
        .strip_prefix('/')
        .ok_or(DENIED)?;
    safe_path(path)?;
    if path.starts_with('/') {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }

    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let query = q.to_lowercase();
            for item in series(None)? {
                if item.title.to_lowercase().contains(&query) {
                    books.push(BookItem {
                        key: item.key,
                        title: item.title,
                        author: None,
                        cover_url: item.cover_url,
                    });
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        series(Some(key))?
            .into_iter()
            .find(|v| v.key == key)
            .ok_or_else(|| DENIED.into())
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        slug(key)?;
        let mut path = format!("{key}/");
        let mut visited = HashSet::new();
        let mut chapters = vec![];
        let mut seen = HashSet::new();
        loop {
            if visited.len() >= 12 || !visited.insert(path.clone()) {
                return Err(LIMIT.into());
            }
            let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
            for row in doc.select("#comic-list li.comic")? {
                if row.select_first("img[src*='lockedTn']")?.is_some() {
                    continue;
                }
                let Some(link) = row.select_first("a[href]")? else {
                    continue;
                };
                let raw = route(&link.attr("href").ok_or(INVALID)?)?;
                let part = raw
                    .split('?')
                    .next()
                    .filter(|s| s.starts_with("comic/"))
                    .ok_or(DENIED)?;
                if !seen.insert(part.to_owned()) {
                    return Err(INVALID.into());
                }
                let title = row.select_first(".comic-title")?.ok_or(INVALID)?.text();
                chapters.push(ChapterItem {
                    key: chapter_key(key, part),
                    title,
                    number: None,
                    date_upload: None,
                });
            }
            let Some(next) = doc.select_first("nav.pagination a.next")? else {
                break;
            };
            path = route(&next.attr("href").ok_or(INVALID)?)?;
            if !path.starts_with(&format!("{key}/")) {
                return Err(DENIED.into());
            }
        }
        chapters.reverse();
        for (i, c) in chapters.iter_mut().enumerate() {
            c.number = Some((i + 1) as f32);
        }
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        let path = key.split_once("/chapter/").ok_or(DENIED)?.1;
        let raw = get(&format!("{}/{path}", SITE.base()))?;
        if raw.contains("patron_only") {
            return Err("source.subscription".into());
        }
        Node::parse(&raw)?
            .select("#spliced-comic img[class*='wp-image-']")?
            .iter()
            .map(|img| img.attr("src").ok_or_else(|| INVALID.into()))
            .collect()
    }
}
