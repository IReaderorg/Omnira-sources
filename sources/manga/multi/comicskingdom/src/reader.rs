//! Keiyoushi src/all/comicskingdom, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("English", "en"), ("Español", "es")],
};
const MODE: Select<'static> = Select {
    id: "mode",
    label: "Chapter grouping",
    options: &[("100 strips", "batch"), ("Individual dates", "day")],
};
const ORDER: Select<'static> = Select {
    id: "orderby",
    label: "Order by",
    options: &[
        ("author", "author"),
        ("date", "date"),
        ("id", "id"),
        ("include", "include"),
        ("modified", "modified"),
        ("parent", "parent"),
        ("relevance", "relevance"),
        ("title", "title"),
        ("rand", "rand"),
    ],
};
const GENRES: &[(&str, &str)] = &[
    ("Action", "action"),
    ("Adventure", "adventure"),
    ("Classic", "classic"),
    ("Comedy", "comedy"),
    ("Crime", "crime"),
    ("Fantasy", "fantasy"),
    ("Gag Cartoons", "gag-cartoons"),
    ("Mystery", "mystery"),
    ("New Arrivals", "new-arrivals"),
    ("Non-Fiction", "non-fiction"),
    ("OffBeat", "offbeat"),
    ("Political Cartoons", "political-cartoons"),
    ("Romance", "romance"),
    ("Sci-Fi", "sci-fi"),
    ("Slice Of Life", "slice-of-life"),
    ("Superhero", "superhero"),
    ("Vintage", "vintage"),
];
fn base(kind: &str, id: &str, lang: &str) -> String {
    let (count, fields) = if kind == "ck_feature" {
        (20, "id,link,title,content,meta,yoast_head")
    } else {
        (100, "id,date,assets,link")
    };
    let mut url = format!(
        "{}/wp-json/wp/v2/{kind}{id}?per_page={count}&_fields={}",
        SITE.base(),
        enc(fields)
    );
    if kind == "ck_feature" {
        url.push_str(if lang == "es" {
            "&ck_language=spanish"
        } else {
            "&ck_language=english"
        });
    }
    url
}
fn name(row: &Value) -> ResultOf<&str> {
    let raw = row["link"].as_str().ok_or(INVALID)?;
    let slug = raw
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .ok_or(INVALID)?;
    safe_path(slug)?;
    if slug.contains(['?', ':']) {
        return Err(INVALID.into());
    }
    Ok(slug)
}
fn identity(key: &str) -> ResultOf<(&str, &str, u64, &str)> {
    let mut pieces = key.split('/');
    let lang = pieces.next().ok_or(DENIED)?;
    let mode = pieces.next().ok_or(DENIED)?;
    let id = pieces
        .next()
        .ok_or(DENIED)?
        .parse::<u64>()
        .map_err(|_| DENIED)?;
    let slug = pieces.next().ok_or(DENIED)?;
    if !matches!(lang, "en" | "es") || !matches!(mode, "batch" | "day") || pieces.next().is_some() {
        return Err(DENIED.into());
    }
    safe_path(slug)?;
    Ok((lang, mode, id, slug))
}
fn feature(key: &str) -> ResultOf<Value> {
    let (lang, _, id, slug) = identity(key)?;
    let url = base("ck_feature", &format!("/{id}"), lang);
    let data: Value =
        serde_json::from_str(&get(&format!("{url}&slug={}", enc(slug)))?).map_err(|_| INVALID)?;
    if data["id"] != id || name(&data)? != slug {
        return Err(DENIED.into());
    }
    Ok(data)
}
fn thumbnail(row: &Value) -> Option<String> {
    let s = row["yoast_head"]
        .as_str()?
        .split_once("\"thumbnailUrl\":\"")?
        .1
        .split('"')
        .next()?;
    SITE.image(&s.replace("\\/", "/")).ok()
}
fn feed(key: &str, page: u64) -> ResultOf<(Vec<Value>, u64)> {
    let (_, mode, _, slug) = identity(key)?;
    let order = if mode == "batch" {
        "orderBy=date&order=asc"
    } else {
        "order=desc"
    };
    let url = format!(
        "{}&{order}&ck_feature={}&page={page}",
        base("ck_comic", "", ""),
        enc(slug)
    );
    let data = response(&url)?;
    let rows: Vec<Value> = serde_json::from_str(&data.body).map_err(|_| INVALID)?;
    let count = data
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("x-wp-total"))
        .and_then(|v| v.1.parse().ok());
    let total = match count {
        Some(n) => n,
        None if page == 1 && rows.len() < 100 => rows.len() as u64,
        None => return Err(INVALID.into()),
    };
    if total > 100_000 || rows.len() > 100 {
        return Err(LIMIT.into());
    }
    Ok((rows, total))
}
fn image(row: &Value) -> ResultOf<String> {
    SITE.image(row["assets"]["single"]["url"].as_str().ok_or(DENIED)?)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut defs = vec![LANG.definition(), MODE.definition(), ORDER.definition()];
        for (label, slug) in GENRES {
            defs.push(FilterDef::Select {
                id: format!("genre-{slug}"),
                label: (*label).into(),
                options: vec!["Any".into(), "Include".into(), "Exclude".into()],
            });
        }
        defs
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let lang = LANG.selected(fields)?.unwrap_or("en");
        let mode = MODE.selected(fields)?.unwrap_or("batch");
        let mut url = base("ck_feature", "", lang);
        if listing == "search" {
            url.push_str(&format!(
                "&search={}&page={page}&orderby={}",
                enc(q),
                ORDER.selected(fields)?.unwrap_or("author")
            ));
            for (flag, param) in [("Include", "ck_genre"), ("Exclude", "ck_genre_exclude")] {
                let slugs = GENRES
                    .iter()
                    .filter_map(|(_, s)| {
                        fields
                            .iter()
                            .any(|f| f.id == format!("genre-{s}") && f.value == flag)
                            .then_some(*s)
                    })
                    .collect::<Vec<_>>();
                if !slugs.is_empty() {
                    url.push_str(&format!("&{param}={}", enc(&slugs.join(","))));
                }
            }
        } else {
            let sort = if listing == "popular" {
                "relevance"
            } else {
                "modified"
            };
            url.push_str(&format!("&orderBy={sort}&page={page}"));
        }
        let list: Vec<Value> = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
        let mut books = vec![];
        for row in list {
            let key = format!(
                "{lang}/{mode}/{}/{}",
                row["id"].as_u64().ok_or(INVALID)?,
                name(&row)?
            );
            let title = row["title"]["rendered"]
                .as_str()
                .ok_or(INVALID)?
                .to_string();
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: thumbnail(&row),
            });
        }
        Ok(BookPage {
            has_next_page: books.len() == 20,
            books,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = feature(key)?;
        let author = row["meta"]["ck_byline_on_app"]
            .as_str()
            .map(|s| s.split_once("By").map_or(s, |p| p.1).trim().to_string());
        let description = Node::parse(row["content"]["rendered"].as_str().ok_or(INVALID)?)?.text();
        Ok(BookDetails {
            key: key.into(),
            title: row["title"]["rendered"].as_str().ok_or(INVALID)?.into(),
            author,
            cover_url: thumbnail(&row),
            description: Some(description),
            genres: vec![],
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        feature(key)?;
        let (first, total) = feed(key, 1)?;
        let pages = total.div_ceil(100);
        let mut chapters = vec![];
        if identity(key)?.1 == "batch" {
            for i in 0..pages {
                let title = format!("{}-{}", i * 100 + 1, total.min((i + 1) * 100));
                chapters.push(ChapterItem {
                    key: chapter_key(key, &(i + 1).to_string()),
                    title,
                    number: Some(i as f32 / 100.0),
                    date_upload: None,
                });
            }
        } else {
            if pages > 8 {
                return Err(LIMIT.into());
            }
            let mut entries = first;
            for page in 2..=pages {
                entries.extend(feed(key, page)?.0);
            }
            for (i, row) in entries.iter().rev().enumerate() {
                if row["assets"].is_null() {
                    continue;
                }
                let id = row["id"].as_u64().ok_or(INVALID)?;
                let title = row["date"]
                    .as_str()
                    .ok_or(INVALID)?
                    .split('T')
                    .next()
                    .ok_or(INVALID)?
                    .into();
                chapters.push(ChapterItem {
                    key: chapter_key(key, &id.to_string()),
                    title,
                    number: Some((i + 1) as f32 / 100.0),
                    date_upload: None,
                });
            }
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        feature(key)?;
        let id = part
            .strip_prefix(&chapter_key(key, ""))
            .ok_or(DENIED)?
            .parse::<u64>()
            .map_err(|_| DENIED)?;
        let (first, total) = feed(key, 1)?;
        let pages = total.div_ceil(100);
        if identity(key)?.1 == "batch" {
            if id == 0 || id > pages {
                return Err(DENIED.into());
            }
            let rows = if id == 1 { first } else { feed(key, id)?.0 };
            return rows.iter().map(image).collect();
        }
        if pages > 8 {
            return Err(LIMIT.into());
        }
        let mut rows = first;
        for page in 1..=pages {
            if page > 1 {
                rows = feed(key, page)?.0;
            }
            if let Some(row) = rows
                .iter()
                .find(|r| r["id"] == id && !r["assets"].is_null())
            {
                let link = row["link"].as_str().ok_or(INVALID)?;
                let slug = link.strip_prefix(SITE.base()).unwrap_or(link);
                let url = format!(
                    "{}&slug={}",
                    base("ck_comic", &format!("/{id}"), ""),
                    enc(slug)
                );
                let chapter: Value = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
                if chapter["id"] != id {
                    return Err(DENIED.into());
                }
                return Ok(vec![image(&chapter)?]);
            }
        }
        Err(DENIED.into())
    }
}
