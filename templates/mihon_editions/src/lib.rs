//! Mature illustrated editions. Adapted from Keiyoushi src/en/{eahentai,hentara,milftoon}.
//! Apache-2.0, 79b9d048914d. See individual NOTICE files.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq)]
pub enum Feed {
    Album,
    Episode,
    Route,
}
use Feed::*;
pub trait Config: Default {
    const FEED: Feed;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const ALBUM_SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Popular all time", "views_alltime"),
        ("Latest", "date_desc"),
        ("Popular today", "views_daily"),
        ("Popular this week", "views_weekly"),
        ("Popular this month", "views_monthly"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Search in",
    options: &[
        ("Everything", "gallery"),
        ("Artists", "artist"),
        ("Characters", "character"),
        ("Parodies", "series"),
        ("Categories", "albumType"),
    ],
};
const EP_SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Latest", "latest"),
        ("Popular", "popular"),
        ("Alphabetical", "title"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Any", ""),
        ("Action", "Action"),
        ("BL", "BL"),
        ("Cheating", "Cheating"),
        ("Detective", "Detective"),
        ("Drama", "Drama"),
        ("Harem", "Harem"),
        ("In-Law", "In-Law"),
        ("MILF", "MILF"),
        ("Married", "Married"),
        ("Office", "Office"),
        ("Romance", "Romance"),
        ("Spin-Off", "Spin-Off"),
        ("Thriller", "Thriller"),
        ("University", "University"),
        ("College", "College"),
        ("Nerd", "Nerd"),
    ],
};

fn slug(value: &str) -> ResultOf<&str> {
    safe_path(value)?;
    if value.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(value)
}
fn data<C: Config>(path: &str) -> ResultOf<Value> {
    if !C::site().nsfw {
        return Err(DENIED.into());
    }
    let raw = get(&format!("{}/{path}", C::site().base()))?;
    if C::FEED == Route {
        let (_, payload) = raw
            .split_once("window.__INITIAL_ROUTE_DATA__=")
            .ok_or(INVALID)?;
        let json = payload.trim_start();
        if !json.starts_with('{') {
            return Err(INVALID.into());
        }
        return serde_json::Deserializer::from_str(json)
            .into_iter::<Value>()
            .next()
            .ok_or(INVALID)?
            .map_err(|_| INVALID.into());
    }
    serde_json::from_str(&raw).map_err(|_| INVALID.into())
}
fn values(row: &Value, key: &str) -> Vec<String> {
    row[key]
        .as_str()
        .unwrap_or("")
        .split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
fn names(row: &Value, key: &str) -> Vec<String> {
    row[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(String::from))
        .collect()
}
fn album_image(site: &Site, uri: &str) -> ResultOf<String> {
    safe_path(&uri.replace(' ', "+"))?;
    let path = uri
        .split('/')
        .map(|v| enc(v).replace("%20", "+"))
        .collect::<Vec<_>>()
        .join("/");
    site.image(&format!("{}/file/ea-gallery/{path}", site.origins[1]))
}
fn book<C: Config>(row: &Value) -> ResultOf<BookItem> {
    let site = C::site();
    let title = row["title"].as_str().ok_or(INVALID)?.trim().to_string();
    let key = if C::FEED == Album {
        row["albumID"].as_u64().ok_or(INVALID)?.to_string()
    } else {
        slug(row["slug"].as_str().ok_or(INVALID)?)?.to_string()
    };
    let authors = values(row, "author");
    let cover_url = match C::FEED {
        Album => row["thumbnailUri"]
            .as_str()
            .and_then(|s| album_image(site, s).ok()),
        Episode => row["thumbnail_url"]
            .as_str()
            .and_then(|s| site.image(s).ok()),
        Route => row["coverPath"].as_str().and_then(|s| {
            site.image(&format!(
                "{}/{}",
                site.origins[1],
                s.trim_start_matches('/')
            ))
            .ok()
        }),
    };
    Ok(BookItem {
        key,
        title,
        cover_url,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
    })
}
fn work<C: Config>(key: &str) -> ResultOf<Value> {
    slug(key)?;
    match C::FEED {
        Album => {
            let id = key.parse::<u64>().map_err(|_| DENIED)?;
            let mut items = data::<C>(&format!("api/image/album/{id}"))?;
            if items[0]["albumID"] != id {
                return Err(DENIED.into());
            }
            Ok(items[0].take())
        }
        Episode => {
            let data = data::<C>(&format!("r2-data/comics/{key}.json"))?;
            if data["comic"]["slug"] != key {
                return Err(DENIED.into());
            }
            Ok(data)
        }
        Route => data::<C>(&format!("comics/{key}")),
    }
}
fn parts(feed: Feed, key: &str, value: &Value) -> ResultOf<Vec<(ChapterItem, String)>> {
    let mut list = vec![];
    match feed {
        Album => {
            let date_upload = value["addDt"].as_str().and_then(time::timestamp);
            list.push((
                ChapterItem {
                    key: chapter_key(key, "album"),
                    title: "Chapter".into(),
                    number: Some(1.0),
                    date_upload,
                },
                String::new(),
            ));
        }
        Episode => {
            for ep in value["episodes"].as_array().ok_or(INVALID)? {
                let n = ep["episode_number"].as_u64().ok_or(INVALID)?;
                let mut title = format!("Chapter {n}");
                if let Some(s) = ep["title"].as_str().filter(|s| !s.trim().is_empty()) {
                    title.push_str(&format!(" - {s}"));
                }
                let date_upload = ep["created_at"].as_str().and_then(time::timestamp);
                let item = ChapterItem {
                    key: chapter_key(key, &n.to_string()),
                    title,
                    number: Some(n as f32),
                    date_upload,
                };
                list.push((item, format!("r2-data/episodes/{key}/{n}.json")));
            }
            list.sort_by(|a, b| {
                a.0.number
                    .partial_cmp(&b.0.number)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        Route => {
            for ch in value["auxiliary"]["chapters"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .rev()
            {
                let id = slug(ch["slug"].as_str().ok_or(INVALID)?)?;
                let title = ["name", "nameExtend"]
                    .iter()
                    .filter_map(|k| ch[*k].as_str())
                    .filter(|s| !s.trim().is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                let path = if value["data"]["chapter"]["slug"] == id {
                    String::new()
                } else {
                    format!("comics/{key}/{id}")
                };
                let date_upload = ch["publishedAt"].as_str().and_then(time::timestamp);
                list.push((
                    ChapterItem {
                        key: chapter_key(key, id),
                        title,
                        number: None,
                        date_upload,
                    },
                    path,
                ));
            }
        }
    }
    Ok(list)
}
impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        match C::FEED {
            Album => vec![ALBUM_SORT.definition(), TYPE.definition()],
            Episode => vec![EP_SORT.definition(), GENRE.definition()],
            Route => vec![],
        }
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let offset = page.checked_sub(1).ok_or(INVALID)?;
        let (rows, has_next_page) = match C::FEED {
            Album => {
                let sort = match listing {
                    "popular" => "views_alltime",
                    "latest" => "date_desc",
                    _ => ALBUM_SORT.selected(fields)?.unwrap_or("views_alltime"),
                };
                let path = if !q.is_empty() {
                    let kind = TYPE.selected(fields)?.unwrap_or("gallery");
                    format!(
                        "search/v2/?type={kind}&q={}&take=42&page={offset}&orderby={sort}",
                        enc(q)
                    )
                } else if sort == "date_desc" {
                    format!("latest/?page={offset}&take=42")
                } else {
                    format!("popular/?page={offset}&take=42&orderby={sort}")
                };
                let mut result = data::<C>(&format!("api/image/{path}"))?;
                if path.starts_with("popular/") {
                    let next = result.as_array().ok_or(INVALID)?.len() == 42;
                    (result, next)
                } else {
                    let total = result["totalPages"].as_u64().ok_or(INVALID)?;
                    (result["items"].take(), u64::from(page) < total)
                }
            }
            Episode => {
                if page != 1 {
                    return Err(UNSUPPORTED.into());
                }
                let mut result = data::<C>("r2-data/index.json")?;
                let rows = result["comics"].as_array_mut().ok_or(INVALID)?;
                let sort = if listing == "search" {
                    EP_SORT.selected(fields)?.unwrap_or("latest")
                } else {
                    listing
                };
                let tag = if listing == "search" {
                    GENRE.selected(fields)?.unwrap_or("")
                } else {
                    ""
                };
                let query = q.to_lowercase();
                rows.retain(|r| {
                    r["title"]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase().contains(&query))
                        && (tag.is_empty()
                            || names(r, "genres")
                                .iter()
                                .any(|s| s.eq_ignore_ascii_case(tag)))
                });
                match sort {
                    "title" => rows.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str())),
                    "popular" => rows.sort_by_key(|v| {
                        std::cmp::Reverse(v["view_count"].as_u64().unwrap_or_default())
                    }),
                    _ => rows.sort_by_key(|v| {
                        std::cmp::Reverse(
                            v["latest_episode_date"].as_str().and_then(time::timestamp),
                        )
                    }),
                }
                (result["comics"].take(), false)
            }
            Route => {
                let path = match listing {
                    "popular" => format!("manga_list/all?orderby=views&page={page}"),
                    "latest" => format!("manga_list/all?orderby=latest&page={page}"),
                    _ => format!("search_result?keyword={}&page={page}", enc(q)),
                };
                let mut result = data::<C>(&path)?;
                let meta = &mut result["data"];
                let total = meta["total"].as_u64().ok_or(INVALID)?;
                let end = meta["page"]
                    .as_u64()
                    .unwrap_or(1)
                    .saturating_mul(meta["pageSize"].as_u64().unwrap_or(24));
                (meta["items"].take(), end < total)
            }
        };
        let books = rows
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(book::<C>)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let mut value = work::<C>(key)?;
        let row = match C::FEED {
            Album => &value,
            Episode => &value["comic"],
            Route => {
                value["auxiliary"]
                    .as_object_mut()
                    .ok_or(INVALID)?
                    .insert("slug".into(), Value::String(key.to_string()));
                &value["auxiliary"]
            }
        };
        let b = book::<C>(row)?;
        let (description, mut genres) = match C::FEED {
            Album => (
                row["aiDescription"].as_str().map(String::from),
                values(row, "albumType"),
            ),
            Episode => (
                row["description"].as_str().map(String::from),
                names(row, "genres"),
            ),
            Route => (
                row["synopsisHtml"]
                    .as_str()
                    .map(Node::parse)
                    .transpose()?
                    .map(|v| v.text()),
                names(row, "genres"),
            ),
        };
        if C::FEED == Album {
            genres.extend(values(row, "tags"));
        }
        if C::FEED == Route {
            genres.extend(names(row, "tags"));
        }
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: b.author,
            cover_url: b.cover_url,
            description,
            genres,
            status: row["status"]
                .as_str()
                .map(String::from)
                .or_else(|| (C::FEED == Album).then(|| "Completed".into())),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(parts(C::FEED, key, &work::<C>(key)?)?
            .into_iter()
            .map(|v| v.0)
            .collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let mut value = work::<C>(key)?;
        let (_, path) = parts(C::FEED, key, &value)?
            .into_iter()
            .find(|c| c.0.key == part)
            .ok_or(DENIED)?;
        if !path.is_empty() {
            value = data::<C>(&path)?;
        }
        match C::FEED {
            Album => {
                let images = value["images"].as_array_mut().ok_or(INVALID)?;
                images.sort_by_key(|v| v["sort"].as_i64().unwrap_or_default());
                images
                    .iter()
                    .map(|v| album_image(self.site(), v["imageUri"].as_str().ok_or(INVALID)?))
                    .collect()
            }
            Episode => {
                let pages = value["pages"].as_array_mut().ok_or(INVALID)?;
                pages.sort_by_key(|v| v["page_number"].as_u64());
                pages
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        if v["page_number"].as_u64() != Some(i as u64 + 1) {
                            return Err(INVALID.into());
                        }
                        self.site().image(v["image_url"].as_str().ok_or(INVALID)?)
                    })
                    .collect()
            }
            Route => {
                if value["data"]["chapter"]["slug"].as_str() != part.rsplit('/').next() {
                    return Err(DENIED.into());
                }
                value["data"]["pages"]
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .map(|v| self.site().image(v["src"].as_str().ok_or(INVALID)?))
                    .collect()
            }
        }
    }
}
