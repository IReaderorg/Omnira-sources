//! Keiyoushi src/all/swordmangas, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use mihon_flight::Models;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("Español", "es"), ("English", "en")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Most popular", "popular"),
        ("Newest", "newest"),
        ("Oldest", "oldest"),
        ("A-Z", "az"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("academia", "academia"),
        ("accion", "accion"),
        ("acción", "acción"),
        ("apasionado", "apasionado"),
        ("apocaliptico", "apocaliptico"),
        ("artes marciales", "artes marciales"),
        ("aventura", "aventura"),
        ("batalla", "batalla"),
        ("comedia", "comedia"),
        ("comida", "comida"),
        ("deporte", "deporte"),
        ("deportes", "deportes"),
        ("drama", "drama"),
        ("drama historico", "drama historico"),
        ("exorcismo", "exorcismo"),
        ("fantasia", "fantasia"),
        ("Fantasia", "Fantasia"),
        ("Fantasía", "Fantasía"),
        ("guerra", "guerra"),
        ("medicina", "medicina"),
        ("murim", "murim"),
        ("musica", "musica"),
        ("ocultismo", "ocultismo"),
        ("oficina", "oficina"),
        ("reencarnacion", "reencarnacion"),
        ("rival", "rival"),
        ("romance", "romance"),
        ("school life", "school life"),
        ("sistema", "sistema"),
        ("superheroe", "superheroe"),
        ("venganza", "venganza"),
        ("vida escolar", "vida escolar"),
    ],
};
fn prefix(lang: &str) -> ResultOf<&'static str> {
    match lang {
        "es" => Ok("esp"),
        "en" => Ok("en"),
        _ => Err(DENIED.into()),
    }
}
fn identity(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    safe_path(id)?;
    if id.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok((prefix(lang)?, id))
}
fn model(path: &str) -> ResultOf<Models> {
    Models::document(&Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?)
}
fn series(key: &str) -> ResultOf<Value> {
    let (locale, id) = identity(key)?;
    model(&format!("{locale}/series/{id}"))?
        .select(|v| v.get("sortedChapters").is_some() && v["serie"]["slug"] == id)
}
fn localized<'a>(lang: &str, row: &'a Value, name: &str) -> Option<&'a str> {
    if lang == "en"
        && let Some(v) = row.get(format!("{name}_en")).and_then(Value::as_str)
    {
        return Some(v);
    }
    row[name].as_str()
}
fn item(lang: &str, row: &Value) -> ResultOf<BookItem> {
    let key = format!("{lang}/{}", row["slug"].as_str().ok_or(INVALID)?);
    identity(&key)?;
    Ok(BookItem {
        key,
        title: localized(lang, row, "title").ok_or(INVALID)?.into(),
        author: None,
        cover_url: row["cover"].as_str().and_then(|s| SITE.image(s).ok()),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition(), SORT.definition(), GENRE.definition()]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANG.selected(fields)?.unwrap_or("es");
        let locale = prefix(lang)?;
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
            let path = path.strip_prefix(&format!("{locale}/")).unwrap_or(path);
            let pieces = path.split('/').collect::<Vec<_>>();
            let name = match pieces.as_slice() {
                ["series", name] => *name,
                ["read", name, n]
                    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'.') =>
                {
                    *name
                }
                _ => return Err(DENIED.into()),
            };
            let details = self.details(&format!("{lang}/{name}"))?;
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
        if page == 0 {
            return Err(INVALID.into());
        }
        if listing == "latest" {
            let result = model(&format!("{locale}?page={page}"))?.select(|v| {
                v.get("currentPage").is_some()
                    && v.get("items").is_some()
                    && v.get("totalPages").is_some()
            })?;
            let books = result["items"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| item(lang, v))
                .collect::<ResultOf<_>>()?;
            return Ok(BookPage {
                books,
                has_next_page: result["currentPage"].as_u64().ok_or(INVALID)?
                    < result["totalPages"].as_u64().ok_or(INVALID)?,
            });
        }
        let sort = if listing == "popular" {
            "popular"
        } else {
            SORT.selected(fields)?.unwrap_or("popular")
        };
        let mut route = format!("{locale}/library?sort={sort}");
        if listing == "search"
            && let Some(g) = GENRE.selected(fields)?.filter(|g| !g.is_empty())
        {
            route.push_str(&format!("&genre={}", enc(g)));
        }
        let mut books = vec![];
        let query = q.to_lowercase();
        if !query.is_empty() && page > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        for n in 0..8 {
            let current = if query.is_empty() { page } else { n + 1 };
            let url = format!("{}/{route}&page={current}", SITE.base());
            let doc = Node::parse(&get(&url)?)?;
            for card in doc.select("a[href*='/series/']:has(img[alt])")? {
                let a = card.select_first("img")?.ok_or(INVALID)?;
                let title = a.attr("alt").ok_or(INVALID)?;
                if !title.to_lowercase().contains(&query) {
                    continue;
                }
                let p = links::path(&SITE, &route, &card.attr("href").ok_or(INVALID)?)?;
                let Some(slug) = p
                    .trim_end_matches('/')
                    .strip_prefix(&format!("{locale}/series/"))
                else {
                    continue;
                };
                let key = format!("{lang}/{slug}");
                identity(&key)?;
                let cover_url = a.attr("src").and_then(|s| SITE.image(&s).ok());
                books.push(BookItem {
                    key,
                    title,
                    cover_url,
                    author: None,
                });
            }
            let next = current.checked_add(1).ok_or(LIMIT)?;
            let wanted = format!("page={next}");
            let has_next_page = doc
                .select("a[href*='page=']")?
                .into_iter()
                .filter_map(|link| link.attr("href"))
                .any(|href| {
                    let Some((path, params)) = href.split_once('?') else {
                        return false;
                    };
                    (path.is_empty()
                        || path == format!("/{locale}/library")
                        || path == format!("{}/{locale}/library", SITE.base()))
                        && params.split('&').any(|p| p == wanted)
                });
            if !has_next_page || query.is_empty() {
                return Ok(BookPage {
                    books,
                    has_next_page,
                });
            }
        }
        Err(LIMIT.into())
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = series(key)?;
        let row = &data["serie"];
        let book = item(self.language(key), row)?;
        let mut genres = vec![];
        if let Some(kind) = row["type"].as_str() {
            genres.push(kind.into());
        }
        genres.extend(
            row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from),
        );
        Ok(BookDetails {
            key: key.into(),
            title: book.title,
            cover_url: book.cover_url,
            author: None,
            genres,
            description: localized(self.language(key), row, "synopsis").map(String::from),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let data = series(key)?;
        let mut chapters = vec![];
        for c in data["sortedChapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .rev()
        {
            if c.get("is_paid_chapter").is_some_and(|v| v != false)
                || c.get("can_read").is_some_and(|v| v != true)
            {
                continue;
            }
            let n = c["number"].as_f64().ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, &n.to_string()),
                title: c["title"].as_str().ok_or(INVALID)?.into(),
                number: Some(n as f32),
                date_upload: None,
            });
        }
        Ok(chapters)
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
    let (locale, id) = identity(key)?;
    let n = part.rsplit('/').next().ok_or(DENIED)?;
    let data = model(&format!("{locale}/read/{id}/{n}"))?
        .select(|v| v.get("initialChapterData").is_some())?;
    let lang = if locale == "en" { "ENG" } else { "ESP" };
    data["initialChapterData"][lang]
        .as_array()
        .ok_or(DENIED)?
        .iter()
        .map(|v| SITE.image(v.as_str().ok_or(INVALID)?))
        .collect()
}
