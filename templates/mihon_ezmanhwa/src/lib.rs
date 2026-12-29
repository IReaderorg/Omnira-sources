//! Keiyoushi EZManhwa.kt, EZManhwaDto.kt and extension filters, 79b9d048914d.
//! Apache-2.0. Anonymous free chapters only.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::{collections::HashSet, marker::PhantomData};

pub trait Config: Default {
    fn site() -> &'static Site;
    const GENRES: &'static [(&'static str, &'static str)];
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn filters<C: Config>() -> [Select<'static>; 4] {
    [
        Select {
            id: "sort",
            label: "Sort",
            options: &[
                ("Latest", "latest"),
                ("Popular", "popular"),
                ("Newest", "newest"),
                ("Alphabetical", "alphabetical"),
            ],
        },
        Select {
            id: "status",
            label: "Status",
            options: &[
                ("All", ""),
                ("Ongoing", "ONGOING"),
                ("Completed", "COMPLETED"),
                ("Hiatus", "HIATUS"),
                ("Dropped", "DROPPED"),
            ],
        },
        Select {
            id: "type",
            label: "Type",
            options: &[
                ("All", ""),
                ("Manga", "MANGA"),
                ("Manhwa", "MANHWA"),
                ("Manhua", "MANHUA"),
            ],
        },
        Select {
            id: "genre",
            label: "Genre",
            options: C::GENRES,
        },
    ]
}

fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !matches!(s, "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn work(key: &str) -> ResultOf<()> {
    if key.strip_prefix("series/").is_some_and(valid) {
        Ok(())
    } else {
        Err(DENIED.into())
    }
}

fn fetch(site: &Site, route: &str) -> ResultOf<Value> {
    let body = get(&format!("{}/api/v1/{route}", site.origins[1]))?;
    serde_json::from_str(&body).map_err(|_| INVALID.into())
}

fn book(site: &Site, row: &Value) -> ResultOf<BookItem> {
    let slug = row["slug"].as_str().filter(|s| valid(s)).ok_or(INVALID)?;
    Ok(BookItem {
        key: format!("series/{slug}"),
        title: row["title"].as_str().ok_or(INVALID)?.into(),
        author: row["author"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from),
        cover_url: row["cover"].as_str().and_then(|s| site.image(s).ok()),
    })
}

fn public(row: &Value) -> bool {
    row.get("requiresPurchase")
        .is_none_or(|v| v.as_bool() == Some(false))
}

fn chapter(key: &str, row: &Value) -> ResultOf<ChapterItem> {
    let slug = row["slug"].as_str().filter(|s| valid(s)).ok_or(INVALID)?;
    let number = row["number"]
        .as_f64()
        .map(|n| n as f32)
        .filter(|v| v.is_finite());
    let name = row["title"].as_str().map(str::trim).unwrap_or("");
    let title = match number {
        None if name.is_empty() => "Chapter".into(),
        None => name.into(),
        Some(n) if name.is_empty() || name == n.to_string() => format!("Chapter {n}"),
        Some(n)
            if name.contains(&n.to_string())
                && ["ch", "ep"]
                    .iter()
                    .any(|p| name.to_lowercase().starts_with(p)) =>
        {
            name.into()
        }
        Some(n) if name.starts_with(['-', ':']) => format!("Chapter {n} {name}"),
        Some(n) => format!("Chapter {n} - {name}"),
    };
    Ok(ChapterItem {
        key: chapter_key(key, slug),
        title,
        number,
        date_upload: None,
    })
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        filters::<C>().iter().map(Select::definition).collect()
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if !(1..=10000).contains(&page) {
            return Err(LIMIT.into());
        }
        let mut route = format!("series?page={page}&perPage=20");
        if !query.is_empty() {
            route = format!("series/search?page={page}&perPage=20&q={}", enc(query));
        } else if listing == "search" {
            let mut sorted = false;
            for filter in filters::<C>() {
                if let Some(value) = filter.selected(fields)?.filter(|v| !v.is_empty()) {
                    route.push_str(&format!("&{}={}", filter.id, enc(value)));
                    sorted |= filter.id == "sort";
                }
            }
            if !sorted {
                route.push_str("&sort=latest");
            }
        } else {
            route.push_str(&format!("&sort={listing}"));
        }
        let data = fetch(self.site(), &route)?;
        let current = data["current"].as_u64().ok_or(INVALID)?;
        if current != u64::from(page) {
            return Err(INVALID.into());
        }
        let books = data["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|r| book(self.site(), r))
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            books,
            has_next_page: current < data["totalPages"].as_u64().ok_or(INVALID)?,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        work(key)?;
        let row = fetch(self.site(), key)?;
        let item = book(self.site(), &row)?;
        if item.key != key {
            return Err(DENIED.into());
        }
        let genres = row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|genre| genre["name"].as_str().map(String::from))
            .collect();
        let description = row["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text());
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description,
            genres,
            status: row["status"].as_str().map(String::from),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        work(key)?;
        let mut chapters = vec![];
        let mut seen = HashSet::new();
        let mut total = None;
        for page in 1..=8 {
            let route = if page == 1 {
                format!("{key}/chapters?page=1&perPage=100&sort=desc")
            } else {
                format!("{key}/chapters?perPage=100&sort=desc&page={page}")
            };
            let data = fetch(self.site(), &route)?;
            let pages = data["totalPages"].as_u64().unwrap_or(1);
            if pages > 8 {
                return Err(LIMIT.into());
            }
            if data["current"].as_u64().unwrap_or(1) != page || *total.get_or_insert(pages) != pages
            {
                return Err(INVALID.into());
            }
            for row in data["data"].as_array().ok_or(INVALID)? {
                let item = chapter(key, row)?;
                if !seen.insert(item.key.clone()) {
                    return Err(INVALID.into());
                }
                if public(row) {
                    chapters.push(item);
                }
            }
            if page >= pages {
                break;
            }
        }
        chapters.reverse();
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        let (_, slug) = key.split_once("/chapter/").ok_or(DENIED)?;
        let data = fetch(self.site(), &format!("{work}/chapters/{slug}"))?;
        if !public(&data) {
            return Err("source.subscription".into());
        }
        let rows = data["images"].as_array().ok_or(INVALID)?;
        if data["totalImages"]
            .as_u64()
            .is_some_and(|n| n != rows.len() as u64)
        {
            return Err(INVALID.into());
        }
        rows.iter()
            .map(|r| {
                r["url"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| INVALID.into())
            })
            .collect()
    }
}
