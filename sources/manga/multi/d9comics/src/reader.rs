//! Keiyoushi src/all/d9comics, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::templates::catalog::Select;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("Español", "es"), ("English", "en"), ("Português", "pt")],
};

fn list(name: &str) -> ResultOf<Vec<Value>> {
    let mut data: Value =
        serde_json::from_str(&get(&format!("{}/api/{name}", SITE.base()))?).map_err(|_| INVALID)?;
    data[name]
        .as_array_mut()
        .map(std::mem::take)
        .ok_or_else(|| INVALID.into())
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
}

fn localized(v: &Value, lang: &str) -> Option<String> {
    let languages = v.as_object()?;
    [lang, "es"]
        .into_iter()
        .filter_map(|code| languages.get(code))
        .chain(languages.values())
        .filter_map(Value::as_str)
        .find(|s| !s.trim().is_empty())
        .map(String::from)
}

struct Entry {
    details: BookDetails,
    date: String,
    chapters: Vec<(ChapterItem, String)>,
}

fn catalog(lang: &str) -> ResultOf<Vec<Entry>> {
    if !LANG.options.iter().any(|(_, code)| *code == lang) {
        return Err(DENIED.into());
    }
    let mut series = list("series")?;
    series.sort_by_key(|s| s["displayOrder"].as_i64().unwrap_or_default());
    let mut groups = HashMap::new();
    let mut works = vec![];
    for s in series {
        let id = s["id"].as_str().ok_or(INVALID)?;
        safe_path(id)?;
        if id.contains(['/', ':', '?']) {
            return Err(INVALID.into());
        }
        let authors = strings(&s["authors"]);
        let details = BookDetails {
            key: format!("{lang}/series/{id}"),
            title: localized(&s["titles"], lang).ok_or(INVALID)?,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres: strings(&s["tags"]),
            cover_url: s["cover"]
                .as_str()
                .and_then(|v| links::absolute(&SITE, "", v).ok()),
            status: s["status"].as_str().map(String::from),
            description: localized(&s["descriptions"], lang),
        };
        groups.insert(id.to_string(), works.len());
        works.push(Entry {
            details,
            date: String::new(),
            chapters: vec![],
        });
    }
    let mut seen = HashSet::new();
    for issue in list("comics")? {
        if issue["lang"] != lang
            || issue.get("hidden").is_some_and(|v| v != false)
            || issue.get("private").is_some_and(|v| v != false)
        {
            continue;
        }
        let route = links::path(&SITE, "", issue["url"].as_str().ok_or(INVALID)?)?;
        if !route.starts_with(&format!("comics-online-{lang}/")) || !seen.insert(route.clone()) {
            continue;
        }
        let title = issue["title"].as_str().ok_or(INVALID)?;
        let index = if let Some(index) = issue["seriesId"].as_str().and_then(|id| groups.get(id)) {
            *index
        } else {
            let authors = strings(&issue["authors"]);
            let details = BookDetails {
                key: format!("{lang}/single/{route}"),
                title: title.into(),
                genres: strings(&issue["tags"]),
                cover_url: issue["cover"]
                    .as_str()
                    .and_then(|v| links::absolute(&SITE, "", v).ok()),
                author: (!authors.is_empty()).then(|| authors.join(", ")),
                description: None,
                status: Some("Completed".into()),
            };
            works.push(Entry {
                details,
                date: String::new(),
                chapters: vec![],
            });
            works.len() - 1
        };
        let entry = &mut works[index];
        let date = issue["date"].as_str().unwrap_or_default();
        if date > entry.date.as_str() {
            entry.date = date.into();
        }
        let chapter = ChapterItem {
            key: chapter_key(&entry.details.key, &route),
            title: title.into(),
            number: issue["issueNumber"].as_i64().map(|n| n as f32),
            date_upload: None,
        };
        entry.chapters.push((chapter, route));
    }
    works.retain(|entry| !entry.chapters.is_empty());
    for entry in &mut works {
        entry.chapters.sort_by(|a, b| {
            a.0.number
                .unwrap_or_default()
                .total_cmp(&b.0.number.unwrap_or_default())
        });
    }
    Ok(works)
}

fn work(key: &str) -> ResultOf<Entry> {
    catalog(key.split_once('/').ok_or(DENIED)?.0)?
        .into_iter()
        .find(|w| w.details.key == key)
        .ok_or_else(|| DENIED.into())
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        match key.split('/').next() {
            Some("pt") => "pt-BR",
            Some(l) => l,
            None => SITE.lang,
        }
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition()]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let lang = LANG.selected(fields)?.unwrap_or("es");
            let mut query = q;
            let mut items = if q.contains("://") {
                let path = q
                    .strip_prefix("https://www.d9comics.com/")
                    .or_else(|| q.strip_prefix("https://d9comics.com/"))
                    .ok_or(DENIED)?;
                let (path, params) = path
                    .split_once('?')
                    .map_or((path, None), |(p, q)| (p, Some(q)));
                safe_path(path)?;
                if params.is_some_and(|p| p != format!("lang={lang}")) {
                    return Err(DENIED.into());
                }
                let (section, file) = path.split_once('/').ok_or(DENIED)?;
                if file.is_empty()
                    || file.contains('/')
                    || (section != "series" && section != format!("comics-online-{lang}"))
                {
                    return Err(DENIED.into());
                }
                let series_key = format!(
                    "{lang}/series/{}",
                    file.strip_suffix(".html").unwrap_or(file)
                );
                query = "";
                catalog(lang)?
                    .into_iter()
                    .filter(|e| {
                        if section == "series" {
                            e.details.key == series_key
                        } else {
                            e.chapters.iter().any(|(_, route)| route == path)
                        }
                    })
                    .collect()
            } else {
                catalog(lang)?
            };
            if listing == "latest" {
                items.sort_by(|a, b| b.date.cmp(&a.date));
            }
            for entry in items {
                let d = entry.details;
                if d.title.to_lowercase().contains(&query.to_lowercase()) {
                    books.push(BookItem {
                        key: d.key,
                        title: d.title,
                        author: d.author,
                        cover_url: d.cover_url,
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
        Ok(work(key)?.details)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(work(key)?.chapters.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, route) = work(key)?
            .chapters
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        issue_pages(&route)
    }

    fn listed_pages(
        &self,
        key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = {
            let route = row.key.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
            issue_pages(route)?
        };
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn issue_pages(route: &str) -> ResultOf<Vec<String>> {
    let doc = Node::parse(&get(&format!("{}/{route}", SITE.base()))?)?;
    for script in doc.select("script")? {
        let html = script.outer_html();
        let Some((_, raw)) = html.split_once("window.DB={Comic:") else {
            continue;
        };
        let json = raw.split_once("};").ok_or(INVALID)?.0;
        let comic: Value = serde_json::from_str(json).map_err(|_| INVALID)?;
        return comic["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| links::absolute(&SITE, "", v.as_str().ok_or(INVALID)?))
            .collect();
    }
    Err(DENIED.into())
}
