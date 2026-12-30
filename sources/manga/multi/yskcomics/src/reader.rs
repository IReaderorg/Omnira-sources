//! Keiyoushi src/all/yskcomics, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{
    host::http, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("العربية", "ar"), ("English", "en")],
};

fn api(lang: &str, path: &str) -> ResultOf<Value> {
    if !matches!(lang, "ar" | "en") {
        return Err(DENIED.into());
    }
    let base = if path.starts_with("v1/search-comics-home?") {
        SITE.origins[1]
    } else {
        SITE.base()
    };
    let url = format!("{base}/api/{path}");
    let mut request = HostHttpRequest::get(&url);
    request.allow_redirects = false;
    request.use_cookies = false;
    request.headers.insert("x-localization".into(), lang.into());
    let response = http::request(&request)?;
    if response.final_url != url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => {
            let mut data: Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
            data.get_mut("data")
                .map(Value::take)
                .ok_or_else(|| INVALID.into())
        }
        200 => Err(LIMIT.into()),
        401 | 403 => Err(DENIED.into()),
        404 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['/', ':', '?']) || s.len() > 190 {
        return Err(DENIED.into());
    }
    Ok(s)
}

fn item(lang: &str, row: &Value) -> ResultOf<BookItem> {
    let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
    Ok(BookItem {
        key: format!("{lang}/{id}"),
        title: row["full_name"].as_str().ok_or(INVALID)?.into(),
        author: row["writer"]["name"]
            .as_str()
            .or_else(|| row["writer"].as_str())
            .map(String::from),
        cover_url: row["image"].as_str().and_then(|v| SITE.image(v).ok()),
    })
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition()]
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or(SITE.lang)
    }
    fn browse(&self, listing: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let lang = LANG.selected(f)?.unwrap_or("ar");
        if listing == "search" && q.contains("://") {
            if page > 1 {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            let path = q
                .strip_prefix(SITE.base())
                .and_then(|v| v.strip_prefix('/'))
                .ok_or(DENIED)?
                .trim_end_matches('/');
            safe_path(path)?;
            if path.contains('?') {
                return Err(DENIED.into());
            }
            let name = path.strip_prefix(&format!("{lang}/comic/")).ok_or(DENIED)?;
            let details = self.details(&format!("{lang}/{}", slug(name)?))?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: details.key,
                    title: details.title,
                    cover_url: details.cover_url,
                    author: details.author,
                }],
                has_next_page: false,
            });
        }
        if listing != "latest" && page != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let path = match listing {
            "popular" => "home/best-comics".into(),
            "latest" => format!("home/latest-comics?page={page}"),
            "search" if q.chars().count() >= 3 => format!("v1/search-comics-home?name={}", enc(q)),
            _ => return Err("source.invalid".into()),
        };
        let data = api(lang, &path)?;
        let rows = if listing == "latest" {
            &data["data_messages"]
        } else {
            &data
        };
        let books = rows
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|row| item(lang, row))
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: listing == "latest"
                && data["meta"]["link_next"]
                    .as_str()
                    .is_some_and(|link| !link.trim().is_empty()),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, name) = key.split_once('/').ok_or(DENIED)?;
        let row = api(lang, &format!("comic/{}", slug(name)?))?;
        let book = item(lang, &row)?;
        if key != book.key {
            return Err(DENIED.into());
        }
        Ok(BookDetails {
            key: key.into(),
            title: book.title,
            cover_url: book.cover_url,
            author: book.author,
            genres: row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| g["name"].as_str().map(String::from))
                .collect(),
            description: row["description"]
                .as_str()
                .map(Node::parse)
                .transpose()?
                .map(|v| v.text()),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (lang, name) = key.split_once('/').ok_or(DENIED)?;
        let mut chapters = vec![];
        let mut seen = std::collections::HashSet::new();
        for page in 1..=8 {
            let data = api(lang, &format!("comic/chapter/{}?page={page}", slug(name)?))?;
            for c in data["data_messages"].as_array().ok_or(INVALID)? {
                let id = slug(c["slug"].as_str().ok_or(INVALID)?)?;
                let rank = c["rank"].as_str().ok_or(INVALID)?;
                if !seen.insert(id.to_string()) {
                    return Err(INVALID.into());
                }
                chapters.push(ChapterItem {
                    key: chapter_key(key, id),
                    title: format!("#{rank}"),
                    date_upload: None,
                    number: rank.parse::<f32>().ok().filter(|n| n.is_finite()),
                });
            }
            if data["meta"]["link_next"].is_null()
                || data["meta"]["link_next"]
                    .as_str()
                    .is_some_and(|link| link.trim().is_empty())
            {
                chapters.reverse();
                return Ok(chapters);
            }
        }
        Err(LIMIT.into())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        pages(key, part)
    }

    fn listed_pages(
        &self,
        key: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(pages(key, &chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

// The legacy reader checks membership above. Illustrated resolution already
// has an exact chapter from the current index, including its access checks.
fn pages(key: &str, part: &str) -> ResultOf<Vec<String>> {
    let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let (lang, _) = key.split_once('/').ok_or(DENIED)?;
    let data = api(lang, &format!("chapters/images/{id}"))?;
    data.as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|v| SITE.image(v.as_str().ok_or(INVALID)?))
        .collect()
}
