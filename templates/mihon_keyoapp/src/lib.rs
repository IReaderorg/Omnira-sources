//! Keiyoushi lib-multisrc/keyoapp (79b9d048914d), Apache-2.0.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as encode};
use serde_json::Value;
use std::{collections::HashSet, marker::PhantomData};

#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    Classic,
    Mei,
    Writer,
    Nyanu,
    Livewire,
    V2,
}

pub trait Config: Default {
    fn site() -> &'static Site;
    const LAYOUT: Layout;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn attr(node: &Node, name: &str) -> ResultOf<String> {
    node.attr(name)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| INVALID.into())
}

fn text(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .map(|n| n.text().trim().to_owned())
        .filter(|v| !v.is_empty()))
}

fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}

fn path(site: &Site, raw: &str) -> ResultOf<String> {
    let url = raw.strip_prefix(site.base()).unwrap_or(raw);
    let path = url.strip_prefix('/').unwrap_or(url);
    if path.is_empty()
        || path.len() > 210
        || path.split('/').any(|s| matches!(s, "." | ".."))
        || path.starts_with('/')
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

fn novel(card: &Node) -> ResultOf<bool> {
    for name in ["data-type", "aria-label"] {
        if card
            .attr(name)
            .is_some_and(|v| v.eq_ignore_ascii_case("novel"))
        {
            return Ok(true);
        }
    }
    Ok(card
        .select_first("[data-type='novel' i], [aria-label='novel' i]")?
        .is_some()
        || card
            .select("span")?
            .iter()
            .any(|s| s.text().trim().eq_ignore_ascii_case("novel")))
}

fn cover(site: &Site, node: &Node, selector: &str) -> Option<String> {
    let image = node.select_first(selector).ok()??;
    let raw = if let Some(style) = image.attr("style").filter(|s| s.contains("url(")) {
        style
            .split_once("url(")?
            .1
            .split_once(')')?
            .0
            .trim_matches(['\'', '"', ' '])
            .into()
    } else {
        image
            .attr("data-src")
            .or_else(|| image.attr("content"))
            .or_else(|| image.attr("src"))?
    };
    site.image(&raw).ok()
}

fn values<'a>(filters: &'a [FilterValue], id: &str) -> Vec<&'a str> {
    filters
        .iter()
        .filter(|f| f.id == id)
        .flat_map(|f| f.value.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

// Only copy query pairs published by this provider for the requested option.
// Never follow links from filter data or execute the site's dropdown JavaScript.
fn options(site: &Site, wanted: &[&str]) -> ResultOf<String> {
    if wanted.is_empty() {
        return Ok(String::new());
    }
    let doc = Node::parse(&get(&format!("{}/?browse=1", site.base()))?)?;
    let mut query = String::new();
    let mut matched = HashSet::new();
    for link in doc.select("[id^='fsel-'] a[role='option'][href]")? {
        let title = link.text();
        let Some(choice) = wanted.iter().find(|s| title.trim().eq_ignore_ascii_case(s)) else {
            continue;
        };
        let href = attr(&link, "href")?;
        let Some((_, params)) = href.split_once('?') else {
            continue;
        };
        for pair in params.split('&') {
            let Some((k, v)) = pair.split_once('=') else {
                continue;
            };
            if k == "browse" || v.is_empty() || v == "novel" {
                continue;
            }
            if !pair
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.%[]=+".contains(&b))
                || ["_ajax", "offset", "q", "page"].contains(&k)
                || !matched.insert(*choice)
            {
                return Err(INVALID.into());
            }
            query.push('&');
            query.push_str(pair);
            break;
        }
    }
    if matched.len() != wanted.len() {
        return Err(INVALID.into());
    }
    Ok(query)
}

fn matches(card: &Node, query: &str, filters: &[FilterValue]) -> ResultOf<bool> {
    if !query.is_empty()
        && !attr(card, "title")?
            .to_lowercase()
            .contains(&query.to_lowercase())
    {
        return Ok(false);
    }
    for id in ["status", "type"] {
        let choices = values(filters, id);
        if choices.is_empty() {
            continue;
        }
        let value = attr(card, &format!("data-{id}"))?;
        if !choices.iter().any(|s| s.eq_ignore_ascii_case(&value)) {
            return Ok(false);
        }
    }
    let genres = values(filters, "genre");
    if genres.is_empty() {
        return Ok(true);
    }
    let tags: Vec<String> =
        serde_json::from_str(&attr(card, "tags")?.replace("___", "'")).map_err(|_| INVALID)?;
    Ok(genres
        .iter()
        .all(|s| tags.iter().any(|tag| tag.eq_ignore_ascii_case(s))))
}

fn fetch(
    site: &Site,
    layout: Layout,
    listing: &str,
    query: &str,
    page: u32,
    filters: &[FilterValue],
) -> ResultOf<(Node, bool)> {
    let base = site.base();
    let mut url = match (layout, listing) {
        (Layout::V2, "latest") => format!("{base}/?_ajax=recent-chapters&page={page}"),
        (Layout::V2, _) => {
            let mut url = format!("{base}/?_ajax=search");
            if !query.is_empty() {
                url.push_str(&format!("&q={}", encode(query)));
            }
            if listing == "popular" {
                url.push_str("&sort=popular");
            }
            url.push_str(&format!("&offset={}", (page - 1) * 20));
            url.push_str(&options(site, &values(filters, "options"))?);
            let data = json(&get(&url)?)?;
            return Ok((
                Node::parse(data["html"].as_str().ok_or(INVALID)?)?,
                data["has_more"].as_bool().ok_or(INVALID)?,
            ));
        }
        (Layout::Livewire, "popular") => format!("{base}/search?sort=popular&page={page}"),
        (Layout::Livewire, "latest") => format!("{base}/latest?page={page}"),
        (Layout::Livewire, _) => format!("{base}/search"),
        (_, "popular") => format!("{base}/"),
        (_, "latest") => format!("{base}/latest/"),
        _ => format!("{base}/series"),
    };
    if listing == "search" && layout != Layout::V2 {
        let mut params = vec![];
        if layout == Layout::Livewire {
            if page > 1 {
                params.push(format!("page={page}"));
            }
            if !query.is_empty() {
                params.push(format!(
                    "title={}",
                    encode(&query.chars().take(100).collect::<String>())
                ));
            }
        } else if !query.is_empty() {
            params.push(format!("q={}", encode(query)));
        }
        for id in ["genre", "type", "status"] {
            for value in values(filters, id) {
                params.push(format!("{id}={}", encode(value)));
            }
        }
        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }
    }
    let doc = Node::parse(&get(&url)?)?;
    let next = match (layout, listing) {
        (Layout::V2, _) => doc
            .select_first("button[aria-label^='Next']:not([disabled])")?
            .is_some(),
        (Layout::Livewire, "latest") => doc.select_first("a[href*='?page=']")?.is_some(),
        _ => false,
    };
    Ok((doc, next))
}

fn cards(doc: &Node, layout: Layout, listing: &str) -> ResultOf<Vec<Node>> {
    let selector = match (layout, listing) {
        (Layout::V2, "latest") => "article.ru-card",
        (Layout::V2, _) => "a.group[href]",
        (_, "latest") => "div.grid > div.group",
        (Layout::Livewire, _) => r"main#main-content [wire\:key*='serie']",
        (_, "search") => "#searched_series_page > button",
        (Layout::Mei, _) => ".series-splide .splide__slide:not(.splide__slide--clone)",
        (Layout::Nyanu, _) => "div.comic-list-layout .grid > .group",
        _ => {
            let mut rows = vec![];
            for section in doc.select("div")? {
                let mut take = false;
                for child in section.select(":scope > div")? {
                    if take {
                        rows.extend(child.select(if layout == Layout::Writer {
                            ".group.overflow-hidden"
                        } else {
                            ".group.overflow-hidden.grid"
                        })?);
                    }
                    let title = child.text();
                    take = title.contains("Trending")
                        || (layout != Layout::Writer && title.contains("Popular"));
                }
            }
            return Ok(rows);
        }
    };
    doc.select(selector)
}

fn classic_pages(doc: &Node) -> ResultOf<Vec<String>> {
    let images = doc.select("#pages > img")?;
    let cdn = "https://cdn.keyoapp.com";
    if images
        .iter()
        .any(|img| img.attr("uid").is_some_and(|v| !v.is_empty()))
    {
        let known = doc.select("script")?.iter().any(|s| {
            let source = s.text();
            let Some((_, rhs)) = source.split_once("realUrl") else {
                return false;
            };
            let Some(rhs) = rhs.trim_start().strip_prefix('=') else {
                return false;
            };
            rhs.trim_start().starts_with("`https://cdn.keyoapp.com/")
        });
        if !known {
            return Err(DENIED.into());
        }
        return images
            .iter()
            .map(|img| Ok(format!("{cdn}/uploads/{}", attr(img, "uid")?)))
            .collect();
    }
    images
        .iter()
        .map(|img| {
            let raw = img
                .attr("data-lazy-src")
                .or_else(|| img.attr("data-src"))
                .or_else(|| img.attr("src"))
                .ok_or(INVALID)?;
            let url = if raw.starts_with("//") {
                format!("https:{raw}")
            } else {
                raw
            };
            if !url.starts_with("https://cdn.keyoapp.com/") {
                return Err(DENIED.into());
            }
            Ok(url)
        })
        .collect()
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        let fields = if C::LAYOUT == Layout::V2 {
            vec![("options", "Browse options (comma-separated labels)")]
        } else {
            vec![
                ("genre", "Genres"),
                ("type", "Types"),
                ("status", "Statuses"),
            ]
        };
        fields
            .into_iter()
            .map(|(id, label)| FilterDef::Text {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let layout = C::LAYOUT;
        if !(1..=10000).contains(&page) {
            return Err(LIMIT.into());
        }
        if page > 1 && !matches!(layout, Layout::Livewire | Layout::V2) {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let (doc, mut has_next_page) = fetch(self.site(), layout, listing, query, page, filters)?;
        let rows = cards(&doc, layout, listing)?;
        if layout == Layout::Livewire && listing != "latest" {
            has_next_page = rows.len() >= 20;
        }
        let mut books = vec![];
        let mut seen = HashSet::new();
        for row in rows {
            if novel(&row)? {
                continue;
            }
            let (link, title, selector) = if layout == Layout::V2 {
                if listing == "latest" {
                    let a = row.select_first("h2.ru-title > a")?.ok_or(INVALID)?;
                    (attr(&a, "href")?, a.text(), "img.ru-cover-img")
                } else {
                    (
                        attr(&row, "href")?,
                        text(&row, "h2")?.ok_or(INVALID)?,
                        "img",
                    )
                }
            } else {
                if layout != Layout::Livewire
                    && listing == "search"
                    && !matches(&row, query, filters)?
                {
                    continue;
                }
                let a = row.select_first("a[href]")?.ok_or(INVALID)?;
                let selector = if layout == Layout::Livewire {
                    "img[alt$=' cover']"
                } else {
                    "[style*='background-image']"
                };
                (attr(&a, "href")?, attr(&a, "title")?, selector)
            };
            let key = path(self.site(), &link)?;
            if !seen.insert(key.clone()) {
                continue;
            }
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: cover(self.site(), &row, selector),
            });
        }
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let site = self.site();
        let path = path(site, key)?;
        let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
        let (title, cover_selector, description, genre) = match C::LAYOUT {
            Layout::V2 => {
                let meta = doc
                    .select_first("[data-series-uid][data-series-slug]")?
                    .ok_or(INVALID)?;
                if attr(&meta, "data-series-slug")? != path.trim_end_matches('/') {
                    return Err(DENIED.into());
                }
                (
                    "h1",
                    "meta[property='og:image']",
                    "#series-desc",
                    "a[href*='?browse&tag']",
                )
            }
            Layout::Livewire => (
                "div.grid > h1",
                "img[alt$=' cover']",
                "#expand_content p",
                "a[href*='/genres/']",
            ),
            _ => (
                "div.grid > h1",
                "div[class*='photoURL'], div[style*='photoURL']",
                "#expand_content p",
                "a[href*='genre=']",
            ),
        };
        let mut author = text(&doc, "p.l2-by")?.map(|s| {
            s.trim_start_matches("By ")
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .into()
        });
        for person in doc.select(".l3-person")? {
            if text(&person, ".l3-role")?.as_deref() == Some("Author") {
                author = text(&person, ".truncate")?;
            }
        }
        if C::LAYOUT == Layout::Livewire {
            for (label, value) in doc.select("dt")?.iter().zip(doc.select("dd")?) {
                if label.text().contains("Author") {
                    author = Some(value.text());
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, title)?.ok_or(INVALID)?,
            author,
            cover_url: cover(site, &doc, cover_selector),
            description: text(&doc, description)?,
            status: text(&doc, "a[aria-label='Status']")?,
            genres: doc.select(genre)?.iter().map(Node::text).collect(),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let site = self.site();
        let work = path(site, key)?;
        let mut chapters = vec![];
        if C::LAYOUT == Layout::V2 {
            let slug = work.trim_end_matches('/');
            if slug.contains('/') {
                return Err(DENIED.into());
            }
            let data = json(&get(&format!(
                "{}/?_chapters_html=1&series_slug={slug}",
                site.base()
            ))?)?;
            let doc = Node::parse(data["rows_html"].as_str().ok_or(INVALID)?)?;
            for row in doc.select("a.chapter-row[href]")? {
                if !matches!(row.attr("data-ch-locked").as_deref(), Some("0") | None) {
                    continue;
                }
                let href = path(site, &attr(&row, "href")?)?;
                chapters.push(ChapterItem {
                    key: chapter_key(key, &href),
                    title: attr(&row, "data-ch-label")?,
                    number: None,
                    date_upload: row
                        .attr("data-ch-date")
                        .and_then(|s| s.parse::<i64>().ok())
                        .and_then(|s| s.checked_mul(1000)),
                });
            }
        } else {
            if !work.starts_with("series/") {
                return Err(DENIED.into());
            }
            let doc = Node::parse(&get(&format!("{}/{work}", site.base()))?)?;
            for row in doc.select("#chapters > a, #chapters > div")? {
                if row
                    .select_first("img[alt*='Coin' i], img[src*='star-circle']")?
                    .is_some()
                    || row
                        .select(".text-sm span")?
                        .iter()
                        .any(|n| n.text().contains("Upcoming"))
                {
                    continue;
                }
                let link = match row.attr("href") {
                    Some(href) => href,
                    None => attr(&row.select_first("a[href]")?.ok_or(INVALID)?, "href")?,
                };
                chapters.push(ChapterItem {
                    key: chapter_key(key, &path(site, &link)?),
                    title: text(&row, ".text-sm")?.ok_or(INVALID)?,
                    number: None,
                    date_upload: None,
                });
            }
        }
        chapters.reverse();
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|row| row.key == key) {
            return Err(DENIED.into());
        }
        let (_, chapter) = key.split_once("/chapter/").ok_or(DENIED)?;
        let doc = Node::parse(&get(&format!("{}/{chapter}", self.site().base()))?)?;
        match C::LAYOUT {
            Layout::V2 => doc
                .select("#strip-reader img.reader-page")?
                .iter()
                .map(|img| attr(img, "src"))
                .collect(),
            Layout::Livewire => {
                let data = doc
                    .select_first("[x-data^='immersiveReader']")?
                    .and_then(|n| n.attr("x-data"))
                    .ok_or("source.subscription")?;
                let pages = data
                    .split_once("JSON.parse('")
                    .and_then(|(_, s)| s.split_once("')"))
                    .ok_or(INVALID)?
                    .0;
                let decoded: String =
                    serde_json::from_str(&format!("\"{pages}\"")).map_err(|_| INVALID)?;
                json(&decoded)?
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .map(|row| {
                        row["path"]
                            .as_str()
                            .map(String::from)
                            .ok_or_else(|| INVALID.into())
                    })
                    .collect()
            }
            _ => classic_pages(&doc),
        }
    }
}
