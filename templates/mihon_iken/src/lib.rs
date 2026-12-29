//! Iken.kt, Dto.kt, Filters.kt at Keiyoushi 79b9d048914d (Apache-2.0).
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as encode, templates::catalog::Select,
};
use serde_json::Value;
use std::{collections::HashSet, marker::PhantomData};

pub trait Config: Default {
    fn site() -> &'static Site;
    const HTML: bool;
    const NOVEL_INDEX: bool;
    const FILENAME_ORDER: bool;
    const PER_PAGE: u32;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const FILTERS: &[Select<'static>] = &[
    Select {
        id: "seriesStatus",
        label: "Status",
        options: &[
            ("All", ""),
            ("Ongoing", "ONGOING"),
            ("Completed", "COMPLETED"),
            ("Cancelled", "CANCELLED"),
            ("Dropped", "DROPPED"),
            ("Coming soon", "COMING_SOON"),
            ("Mass released", "MASS_RELEASED"),
        ],
    },
    Select {
        id: "seriesType",
        label: "Type",
        options: &[
            ("All", ""),
            ("Manga", "MANGA"),
            ("Manhua", "MANHUA"),
            ("Manhwa", "MANHWA"),
            ("Russian", "RUSSIAN"),
            ("Spanish", "SPANISH"),
        ],
    },
    Select {
        id: "orderBy",
        label: "Sort by",
        options: &[
            ("Last chapter", "lastChapterAddedAt"),
            ("Views", "totalViews"),
            ("Added", "createdAt"),
            ("Chapters", "chaptersCount"),
            ("Title", "postTitle"),
        ],
    },
    Select {
        id: "orderDirection",
        label: "Direction",
        options: &[("Descending", "desc"), ("Ascending", "asc")],
    },
];

fn api(site: &Site, endpoint: &str) -> ResultOf<Value> {
    let body = get(&format!("{}/api/{endpoint}", site.origins[1]))?;
    serde_json::from_str(&body).map_err(|_| INVALID.into())
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn text<'a>(v: &'a Value, name: &str) -> ResultOf<&'a str> {
    v[name]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| INVALID.into())
}

fn integer(v: &Value, name: &str) -> ResultOf<u64> {
    v[name].as_u64().ok_or_else(|| INVALID.into())
}

fn novel(post: &Value) -> bool {
    post["isNovel"] == true
        || post["seriesType"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("novel"))
}

fn entry(site: &Site, row: &Value) -> ResultOf<BookItem> {
    let slug = text(row, "slug")?;
    if !token(slug) || novel(row) {
        return Err(DENIED.into());
    }
    Ok(BookItem {
        key: format!("series/{slug}/{}", integer(row, "id")?),
        title: text(row, "postTitle")?.into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["featuredImage"]
            .as_str()
            .and_then(|raw| site.image(raw).ok()),
    })
}

fn post(site: &Site, key: &str) -> ResultOf<Value> {
    let (slug, id) = key
        .strip_prefix("series/")
        .and_then(|s| s.split_once('/'))
        .ok_or(DENIED)?;
    if !token(slug) || id.parse::<u64>().is_err() {
        return Err(DENIED.into());
    }
    let response = api(site, &format!("post?postSlug={slug}"))?;
    if entry(site, &response["post"])?.key != key {
        return Err(DENIED.into());
    }
    Ok(response)
}

fn novel_ids(site: &Site) -> ResultOf<HashSet<u64>> {
    let mut ids = HashSet::new();
    for page in 1..=6 {
        let data = api(site, &format!("posts?page={page}&perPage=100"))?;
        let count = integer(&data, "novelTotalCount")?;
        for row in data["novelPosts"].as_array().ok_or(INVALID)? {
            ids.insert(integer(row, "id")?);
        }
        if ids.len() as u64 >= count {
            return Ok(ids);
        }
    }
    Err(LIMIT.into())
}

fn filename_number(url: &str) -> u64 {
    url.split('?')
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("")
        .split(|c: char| !c.is_ascii_digit())
        .find(|s| !s.is_empty())
        .and_then(|s| s.parse().ok())
        .unwrap_or(u64::MAX)
}

fn chapters(site: &Site, key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let response = post(site, key)?;
    let parent = &response["post"];
    let slug = text(parent, "slug")?;
    let id = integer(parent, "id")?;
    let total = response["totalChapterCount"].as_u64().unwrap_or(0);
    let mut rows = parent["chapters"].as_array();
    let fallback;
    if rows.is_none_or(|rows| (rows.len() as u64) < total) {
        fallback = api(site, &format!("chapters?postId={id}"))?;
        rows = fallback["post"]["chapters"].as_array();
    }
    let rows = rows.ok_or(INVALID)?;
    if (rows.len() as u64) < total {
        return Err(INVALID.into());
    }
    let mut found = vec![];
    let mut seen = HashSet::new();
    for row in rows.iter().rev() {
        if ["isLocked", "isTimeLocked"]
            .iter()
            .any(|k| row.get(*k).is_some_and(|v| v.as_bool() != Some(false)))
            || row.get("price").is_some_and(|v| v.as_u64() != Some(0))
        {
            continue;
        }
        if row["mangaPost"]["slug"].as_str().is_some_and(|p| p != slug) {
            return Err(DENIED.into());
        }
        let chapter = text(row, "slug")?;
        let cid = integer(row, "id")?;
        if !token(chapter) || !seen.insert(cid) {
            return Err(INVALID.into());
        }
        let label = match &row["number"] {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => return Err(INVALID.into()),
        };
        let mut title = format!("Chapter {label}");
        if let Some(extra) = row["title"].as_str().filter(|s| !s.is_empty()) {
            title.push_str(" - ");
            title.push_str(extra);
        }
        found.push((
            ChapterItem {
                key: chapter_key(key, &cid.to_string()),
                title,
                number: label.parse::<f32>().ok().filter(|n| n.is_finite()),
                date_upload: None,
            },
            format!("series/{slug}/{chapter}"),
        ));
    }
    Ok(found)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        let mut filters: Vec<_> = FILTERS.iter().map(Select::definition).collect();
        filters.push(FilterDef::Text {
            id: "genres".into(),
            label: "Genres, separated by commas".into(),
        });
        filters
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if !(1..=10000).contains(&page) {
            return Err(LIMIT.into());
        }
        let mut path = format!("query?perPage={}&searchTerm={}", C::PER_PAGE, encode(query));
        match listing {
            "popular" => path.push_str("&orderBy=totalViews"),
            "latest" => path.push_str("&orderBy=lastChapterAddedAt"),
            _ => {
                for filter in FILTERS {
                    if let Some(value) = filter.selected(filters)? {
                        path.push_str(&format!("&{}={value}", filter.id));
                    }
                }
                if let Some(input) = filters
                    .iter()
                    .find(|f| f.id == "genres" && !f.value.trim().is_empty())
                {
                    let genres = api(self.site(), "genres")?;
                    let mut ids = vec![];
                    for part in input.value.split(',') {
                        let row = genres
                            .as_array()
                            .ok_or(INVALID)?
                            .iter()
                            .find(|g| {
                                g["name"]
                                    .as_str()
                                    .is_some_and(|s| s.eq_ignore_ascii_case(part.trim()))
                            })
                            .ok_or(INVALID)?;
                        ids.push(integer(row, "id")?.to_string());
                    }
                    path.push_str(&format!("&genreIds={}", encode(&ids.join(","))));
                }
            }
        }
        let result = api(self.site(), &format!("{path}&page={page}"))?;
        let skip = if C::NOVEL_INDEX {
            novel_ids(self.site())?
        } else {
            HashSet::new()
        };
        let mut books = vec![];
        for row in result["posts"].as_array().ok_or(INVALID)? {
            if novel(row) || skip.contains(&integer(row, "id")?) {
                continue;
            }
            books.push(entry(self.site(), row)?);
        }
        Ok(BookPage {
            books,
            has_next_page: integer(&result, "totalCount")? > u64::from(page * C::PER_PAGE),
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let response = post(self.site(), key)?;
        let row = &response["post"];
        let item = entry(self.site(), row)?;
        let mut genres = vec![];
        if let Some(kind) = row["seriesType"].as_str() {
            genres.push(kind.into());
        }
        for genre in row["genres"].as_array().into_iter().flatten() {
            genres.push(text(genre, "name")?.into());
        }
        let description = row["postContent"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|n| n.text());
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            status: row["seriesStatus"].as_str().map(String::from),
            description,
            genres,
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(chapters(self.site(), key)?
            .into_iter()
            .map(|(item, _)| item)
            .collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let (_, route) = chapters(self.site(), work)?
            .into_iter()
            .find(|(row, _)| row.key == key)
            .ok_or(DENIED)?;
        if C::HTML {
            let doc = Node::parse(&get(&format!("{}/{route}", self.site().base()))?)?;
            return doc
                .select("img[data-reader-page-image], .comic-images-wrapper img")?
                .iter()
                .map(|img| img.attr("src").ok_or_else(|| INVALID.into()))
                .collect();
        }
        let id = key.rsplit('/').next().ok_or(DENIED)?;
        let data = api(self.site(), &format!("chapter?chapterId={id}"))?;
        let chapter = &data["chapter"];
        for field in [
            "isShortLinkLocked",
            "isLockedByCoins",
            "isPermanentlyLocked",
        ] {
            if chapter
                .get(field)
                .is_some_and(|v| v.as_bool() != Some(false))
            {
                return Err(DENIED.into());
            }
        }
        let mut images = vec![];
        for image in chapter["images"].as_array().ok_or(INVALID)? {
            let url = text(image, "url")?;
            let sort = if C::FILENAME_ORDER {
                filename_number(url)
            } else {
                image["order"].as_u64().unwrap_or(u64::MAX)
            };
            images.push((sort, url.replace(' ', "%20")));
        }
        images.sort_by_key(|(n, _)| *n);
        Ok(images.into_iter().map(|(_, url)| url).collect())
    }
}
