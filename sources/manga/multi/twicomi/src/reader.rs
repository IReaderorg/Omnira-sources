//! Twicomi.kt and Dto.kt. Only public posts from the current author index.
//! The library key never contains image URLs or serialized post contents.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    simple::encode_query_component as encode,
    templates::{
        catalog::Select,
        media::{Edition, illustrated::review_origin},
    },
};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Provider;
const ART: &str = "https://pbs.twimg.com";
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Search for",
    options: &[("Tweet", "manga"), ("Author", "author")],
};
const MANGA: Select<'static> = Select {
    id: "tweet-sort",
    label: "Sort (Tweet)",
    options: &[
        ("Date", "create_time"),
        ("Retweets", "retweet_count"),
        ("Likes", "good_count"),
    ],
};
const AUTHOR: Select<'static> = Select {
    id: "author-sort",
    label: "Sort (Author)",
    options: &[
        ("Followers", "follower_count"),
        ("Tweets", "manga_tweet_count"),
        ("Recently tweeted", "latest_manga_tweet_time"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order",
    options: &[("Descending", "desc"), ("Ascending", "asc")],
};

fn handle(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 32 || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn post_id(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 22 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn work_key(key: &str) -> ResultOf<(&str, Option<&str>)> {
    if let Some(s) = key.strip_prefix("author/") {
        return Ok((handle(s)?, None));
    }
    let (s, id) = key
        .strip_prefix("manga/")
        .and_then(|v| v.split_once('/'))
        .ok_or(DENIED)?;
    Ok((handle(s)?, Some(post_id(id)?)))
}

fn api(path: &str) -> ResultOf<Value> {
    let body = ajax(&SITE, &format!("/api/v2/{path}"))?;
    let mut data: Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
    if !data["response"].is_object() {
        return Err(INVALID.into());
    }
    Ok(data["response"].take())
}
fn field<'a>(obj: &'a Value, key: &str) -> ResultOf<&'a str> {
    obj[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| INVALID.into())
}

// Accept only literal paths. No query rewriting or inferred fallback host.
fn media(raw: &str, profile: bool) -> ResultOf<String> {
    let (base, path) = if let Some(path) = raw.strip_prefix(ART) {
        (ART, path)
    } else {
        (SITE.base(), raw.strip_prefix(SITE.base()).ok_or(DENIED)?)
    };
    let prefix = if profile {
        "/profile_images/"
    } else {
        "/media/"
    };
    let name = path.strip_prefix(prefix).ok_or(DENIED)?;
    safe_path(name)?;
    if name.split('/').any(|part| {
        part.is_empty()
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    }) {
        return Err(DENIED.into());
    }
    Ok(format!("{base}{path}"))
}
fn images(tweet: &Value) -> ResultOf<Vec<String>> {
    let rows = tweet["attach_image_urls"].as_array().ok_or(INVALID)?;
    if rows.is_empty() || rows.len() > 64 {
        return Err(UNSUPPORTED.into());
    }
    let urls = rows
        .iter()
        .map(|v| media(v.as_str().ok_or(INVALID)?, false))
        .collect::<ResultOf<Vec<_>>>()?;
    if urls
        .iter()
        .any(|v| v.starts_with(ART) != urls[0].starts_with(ART))
    {
        return Err(DENIED.into());
    }
    Ok(urls)
}

fn item(row: &Value, author: bool) -> ResultOf<BookItem> {
    let a = &row["author"];
    let slug = handle(field(a, "screen_name")?)?;
    let name = field(a, "name")?;
    if author {
        return Ok(BookItem {
            key: format!("author/{slug}"),
            title: name.into(),
            author: Some(slug.into()),
            cover_url: a["profile_image"]
                .as_str()
                .and_then(|v| media(v, true).ok()),
        });
    }
    let tweet = &row["tweet"];
    let id = post_id(field(tweet, "tweet_id")?)?;
    let title = field(tweet, "tweet_text")?
        .trim()
        .lines()
        .next()
        .ok_or(INVALID)?
        .trim();
    Ok(BookItem {
        key: format!("manga/{slug}/{id}"),
        title: title.into(),
        author: Some(format!("{name} (@{slug})")),
        cover_url: images(tweet)?.into_iter().next(),
    })
}

struct Entry {
    chapter: ChapterItem,
    row: Value,
}

fn tokyo(raw: &str) -> Option<i64> {
    let (date, clock) = raw.split_once(' ')?;
    time::timestamp(&format!("{date}T{clock}+09:00"))
}

fn entries(key: &str, desired: Option<&str>) -> ResultOf<Vec<Entry>> {
    let (slug, only) = work_key(key)?;
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    let mut total = None;
    for page in 1..=4 {
        let mut res = api(&format!(
            "author/manga/list?screen_name={slug}&order_by=create_time&order=asc&page_no={page}&page_limit=500"
        ))?;
        let count = res["total_count"].as_u64().ok_or(INVALID)?;
        if *total.get_or_insert(count) != count {
            return Err(INVALID.into());
        }
        let rows = res["manga_list"].as_array_mut().ok_or(INVALID)?;
        if rows.len() > 500 || rows.is_empty() && count > 0 {
            return Err(INVALID.into());
        }
        for (i, row) in rows.iter_mut().enumerate() {
            if field(&row["author"], "screen_name")? != slug {
                return Err(DENIED.into());
            }
            let tweet = &row["tweet"];
            let id = post_id(field(tweet, "tweet_id")?)?;
            if only.is_some_and(|wanted| wanted != id) {
                continue;
            }
            let chapter = chapter_key(key, id);
            if desired.is_some_and(|wanted| wanted != chapter) {
                continue;
            }
            if !seen.insert(chapter.clone()) {
                return Err(INVALID.into());
            }
            let book = match item(row, false) {
                Ok(book) => book,
                Err(e)
                    if only.is_none()
                        && desired.is_none()
                        && matches!(e.as_str(), UNSUPPORTED | DENIED) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            };
            let chapter = ChapterItem {
                key: chapter,
                title: if only.is_some() {
                    "Tweet".into()
                } else {
                    book.title
                },
                number: Some(if only.is_some() {
                    1.0
                } else {
                    ((page - 1) * 500 + i as u64 + 1) as f32
                }),
                date_upload: tweet["tweet_create_time"].as_str().and_then(tokyo),
            };
            out.push(Entry {
                chapter,
                row: row.take(),
            });
            if only.is_some() || desired.is_some() {
                return Ok(out);
            }
        }
        if page * 500 >= count {
            if only.is_some() || desired.is_some() {
                return Err(DENIED.into());
            }
            out.reverse();
            return Ok(out);
        }
    }
    Err(LIMIT.into())
}

fn current(key: &str, part: &str) -> ResultOf<(ChapterItem, Vec<String>)> {
    let (work, id) = part.split_once("/chapter/").ok_or(DENIED)?;
    let (_, only) = work_key(key)?;
    if work != key || only.is_some_and(|one| one != id) {
        return Err(DENIED.into());
    }
    post_id(id)?;
    let entry = entries(key, Some(part))?.pop().ok_or(DENIED)?;
    Ok((entry.chapter, images(&entry.row["tweet"])?))
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            TYPE.definition(),
            MANGA.definition(),
            AUTHOR.definition(),
            ORDER.definition(),
        ]
    }
    fn browse(
        &self,
        mode: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let (path, author, limit) = match mode {
            "popular" => (
                format!("manga/featured/list?page_no={page}&page_limit=24"),
                false,
                24,
            ),
            "latest" => (
                format!("manga/list?order_by=create_time&page_no={page}&page_limit=24"),
                false,
                24,
            ),
            "search" => {
                let kind = TYPE.selected(filters)?.unwrap_or("manga");
                let author = kind == "author";
                let sort = if author {
                    AUTHOR.selected(filters)?.unwrap_or("follower_count")
                } else {
                    MANGA.selected(filters)?.unwrap_or("create_time")
                };
                let order = ORDER.selected(filters)?.unwrap_or("desc");
                let query = if q.is_empty() {
                    String::new()
                } else {
                    format!("&query={}", encode(q))
                };
                (
                    format!(
                        "{kind}/list?order_by={sort}&order={order}{query}&page_no={page}&page_limit=12"
                    ),
                    author,
                    12,
                )
            }
            _ => return Err(UNSUPPORTED.into()),
        };
        let result = api(&path)?;
        let count = result["total_count"].as_u64().ok_or(INVALID)?;
        let rows = result[if author { "author_list" } else { "manga_list" }]
            .as_array()
            .ok_or(INVALID)?;
        let mut books = vec![];
        let mut seen = BTreeSet::new();
        for row in rows {
            if let Ok(book) = item(row, author)
                && seen.insert(book.key.clone())
            {
                books.push(book);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) * limit < count,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (slug, only) = work_key(key)?;
        let entry = if only.is_some() {
            entries(key, None)?.pop().ok_or(DENIED)?.row
        } else {
            let mut res = api(&format!(
                "author/manga/list?screen_name={slug}&order_by=create_time&order=asc&page_no=1&page_limit=500"
            ))?;
            let row = res["manga_list"]
                .as_array_mut()
                .and_then(|l| l.first_mut())
                .ok_or(DENIED)?;
            if field(&row["author"], "screen_name")? != slug {
                return Err(DENIED.into());
            }
            row.take()
        };
        let card = item(&entry, only.is_none())?;
        let tweet = &entry["tweet"];
        let description = if only.is_some() {
            tweet["tweet_text"].as_str()
        } else {
            entry["author"]["description"].as_str()
        }
        .map(String::from);
        let mut genres = vec![];
        if only.is_some() {
            for k in ["hash_tags", "tags"] {
                for tag in tweet[k]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    if !tag.is_empty() && !genres.iter().any(|s| s == tag) {
                        genres.push(tag.to_owned());
                    }
                }
            }
        }
        Ok(BookDetails {
            key: card.key,
            title: card.title,
            author: card.author,
            cover_url: card.cover_url,
            description,
            genres,
            status: only.map(|_| "Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(entries(key, None)?.into_iter().map(|e| e.chapter).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        current(key, part)?
            .1
            .iter()
            .map(|url| SITE.image(url))
            .collect()
    }
}

pub(super) fn selected(req: &Request, key: &str) -> Result<Page, Failure> {
    let (chapter, urls) = current(&req.work_key, key).map_err(|e| match e.as_str() {
        DENIED => Failure::Permission,
        INVALID | LIMIT => Failure::InvalidResponse,
        UNSUPPORTED => Failure::Unsupported,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.removed" => Failure::Removed,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    })?;
    let review = urls.first().is_some_and(|v| v.starts_with(ART));
    let edition = Edition {
        direction: Some(SITE.direction),
        language: Some(SITE.lang),
        ..Edition::manga()
    };
    let mut part = edition.part(key, &chapter.title, edition.numbered_images(0, urls)?);
    part.number = chapter.number.map(|n| n.to_string());
    let page = edition.work(&req.work_key, SITE.name, vec![part]).into();
    if review {
        review_origin(req, page, ART)
    } else {
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamp_uses_local_tokyo_clock() {
        assert_eq!(tokyo("2024-01-01 09:00:00"), Some(1704067200000));
    }
    #[test]
    fn post_keys_and_media_are_distinct() {
        assert!(work_key("manga/demo/5?url=1").is_err());
        assert!(work_key("author/../demo").is_err());
        assert!(media("https://pbs.twimg.com/profile_images/icon.png", false).is_err());
        assert!(media("https://pbs.twimg.com/media/01?token=1", false).is_err());
        assert!(!SITE.origins.contains(&ART));
    }
    #[test]
    fn external_artwork_is_not_a_catalog_origin() -> ResultOf<()> {
        let row = serde_json::json!({
          "author":{"screen_name":"sample","name":"Studio","profile_image":"https://pbs.twimg.com/profile_images/9/p.png"},
          "tweet":{"tweet_id":"1","tweet_text":"Page","attach_image_urls":["https://pbs.twimg.com/media/post.png"]}
        });
        assert_eq!(
            item(&row, false)?.cover_url.as_deref(),
            Some("https://pbs.twimg.com/media/post.png")
        );
        assert_eq!(
            item(&row, true)?.cover_url.as_deref(),
            Some("https://pbs.twimg.com/profile_images/9/p.png")
        );
        assert!(SITE.image("https://pbs.twimg.com/media/post.png").is_err());
        Ok(())
    }
}
