//! Keiyoushi src/all/kaktustoon, 79b9d048914d, Apache-2.0. See NOTICE.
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
    options: &[("Español", "es"), ("Português", "pt-BR"), ("Türkçe", "tr")],
};

fn api(lang: &str, path: &str) -> ResultOf<Value> {
    let code = if lang == "pt-BR" { "pt" } else { lang };
    let url = format!("{}/api/public/series{path}?lang={code}", SITE.base());
    serde_json::from_str(&get(&url)?).map_err(|_| INVALID.into())
}
fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn series(key: &str) -> ResultOf<Value> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(lang, "es" | "pt-BR" | "tr") {
        return Err(DENIED.into());
    }
    let row = api(lang, &format!("/{}", slug(id)?))?;
    if row["slug"] != id {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn cover(url: &str) -> Option<String> {
    let url = SITE.image(url).ok()?;
    let mut params: Vec<_> = url
        .split_once('?')
        .map(|v| v.1.split('&').filter(|s| !s.starts_with("w=")).collect())
        .unwrap_or_default();
    params.push("w=640");
    Some(format!("{}?{}", url.split('?').next()?, params.join("&")))
}
fn norm(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'ı' | 'í' | 'ì' | 'î' | 'ï' => 'i',
            'ç' => 'c',
            'ã' | 'á' | 'à' | 'â' | 'ä' => 'a',
            'ö' | 'õ' | 'ó' | 'ô' | 'ò' => 'o',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            'ñ' => 'n',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'ş' => 's',
            'ğ' => 'g',
            _ => c,
        })
        .collect()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition()]
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let mut books = vec![];
        let lang = LANG.selected(filters)?.unwrap_or("es");
        if listing == "search" && query.contains("://") {
            let prefix = match lang {
                "tr" => "/anime/",
                "pt-BR" => "/pt/anime/",
                _ => "/es/anime/",
            };
            let path = query
                .strip_prefix(SITE.base())
                .and_then(|url| url.strip_prefix(prefix))
                .ok_or(DENIED)?;
            let mut parts = path.trim_end_matches('/').split('/');
            let id = slug(parts.next().ok_or(DENIED)?)?;
            if let Some(chapter) = parts.next() {
                slug(chapter)?;
            }
            if parts.next().is_some() {
                return Err(DENIED.into());
            }
            let d = self.details(&format!("{lang}/{id}"))?;
            books.push(BookItem {
                key: d.key,
                title: d.title,
                cover_url: d.cover_url,
                author: d.author,
            });
        } else if listing == "popular" {
            let path = match lang {
                "tr" => "/",
                "pt-BR" => "/pt",
                _ => "/es",
            };
            let doc = Node::parse(&get(&format!("{}{path}", SITE.base()))?)?;
            let cards = doc
                .select_first("div:has(> div > svg.lucide-flame) + div")?
                .ok_or(INVALID)?;
            for a in cards.select("h3 a")? {
                let href = links::path(&SITE, path, &a.attr("href").ok_or(INVALID)?)?;
                let id = slug(href.rsplit('/').next().ok_or(INVALID)?)?;
                books.push(BookItem {
                    key: format!("{lang}/{id}"),
                    title: a.text(),
                    author: None,
                    cover_url: None,
                });
            }
        } else {
            let q = norm(query);
            let rows = api(lang, "")?;
            for row in rows.as_array().ok_or(INVALID)? {
                let title = row["name"].as_str().ok_or(INVALID)?;
                if !norm(title).contains(&q)
                    && !["search_names", "alt_names"].iter().any(|k| {
                        row[*k].as_array().is_some_and(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .any(|s| norm(s).contains(&q))
                        })
                    })
                {
                    continue;
                }
                let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
                books.push(BookItem {
                    key: format!("{lang}/{id}"),
                    title: title.into(),
                    author: None,
                    cover_url: row["cover_url"].as_str().and_then(cover),
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = series(key)?;
        Ok(BookDetails {
            key: key.into(),
            title: row["name"].as_str().ok_or(INVALID)?.into(),
            author: None,
            description: row["description"].as_str().map(String::from),
            genres: vec![],
            status: None,
            cover_url: row["cover_url"].as_str().and_then(cover),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let label = if self.language(key) == "tr" {
            "Bölüm"
        } else {
            "Capítulo"
        };
        series(key)?["chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|c| {
                let id = slug(c["slug"].as_str().ok_or(INVALID)?)?;
                let n = c["number"].as_str().ok_or(INVALID)?;
                Ok(ChapterItem {
                    key: chapter_key(key, id),
                    title: format!("{label} {n}"),
                    number: n.parse::<f32>().ok().filter(|n| n.is_finite()),
                    date_upload: None,
                })
            })
            .collect()
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        pages(key, part)
    }

    fn listed_pages(
        &self,
        key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = pages(key, &row.key)?;
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn pages(key: &str, part: &str) -> ResultOf<Vec<String>> {
    let (lang, work) = key.split_once('/').ok_or(DENIED)?;
    let chapter = part.rsplit('/').next().ok_or(INVALID)?;
    let result = api(lang, &format!("/{work}/chapters/{chapter}"))?;
    let id = slug(result["id"].as_str().ok_or(INVALID)?)?;
    let mut urls = vec![];
    for page in result["pages"].as_array().ok_or(INVALID)? {
        let n = page["index"].as_u64().ok_or(INVALID)?;
        let media = &page["media"];
        let variant = if media["tr"].is_null() { "src" } else { "tr" };
        let image = &media[variant];
        let v = enc(image["ver"].as_str().ok_or(INVALID)?);
        let count = if image["tiles"].is_null() {
            0
        } else {
            image["tiles"]["count"].as_u64().ok_or(INVALID)?
        };
        if count.max(1) > 512u64.saturating_sub(urls.len() as u64) {
            return Err(LIMIT.into());
        }
        if count == 0 {
            urls.push(SITE.image(&format!("/media/chapters/{id}/{variant}/{n}?v={v}"))?);
        }
        for i in 0..count {
            urls.push(SITE.image(&format!(
                "/media/chapters/{id}/tile/{variant}/{n}/{i}?v={v}&b=w"
            ))?);
        }
    }
    Ok(urls)
}
