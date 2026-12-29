//! Keiyoushi lib-multisrc/guya (79b9d048914d), Apache-2.0.
//! Edition and group keys survive changes to filenames and scanlator labels.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::{html::Node, settings},
    simple::encode_query_component,
};
use serde_json::{Map, Value};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
    fn language(_: &str) -> &'static str {
        Self::site().lang
    }
    const LANGUAGES: &'static [&'static str] = &[];
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !matches!(s, "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn field<'a>(row: &'a Value, key: &str) -> ResultOf<&'a str> {
    row[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}

fn object(row: &Value) -> ResultOf<&Map<String, Value>> {
    row.as_object().ok_or_else(|| INVALID.into())
}

fn segment(s: &str) -> ResultOf<String> {
    if s.is_empty()
        || s.len() > 255
        || matches!(s, "." | "..")
        || s.contains(['/', '\\', '%'])
        || s.chars().any(char::is_control)
    {
        return Err(DENIED.into());
    }
    Ok(encode_query_component(s))
}

fn load(site: &Site, path: &str) -> ResultOf<Value> {
    let data = get(&format!("{}/api/{path}/", site.base()))?;
    serde_json::from_str(&data).map_err(|_| INVALID.into())
}

fn series(site: &Site, work: &str) -> ResultOf<Value> {
    let slug = work
        .strip_prefix("series/")
        .filter(|s| token(s))
        .ok_or(DENIED)?;
    let row = load(site, work)?;
    if field(&row, "slug")? != slug {
        return Err(DENIED.into());
    }
    Ok(row)
}

fn cover(site: &Site, row: &Value) -> Option<String> {
    let raw = row["cover"].as_str().filter(|s| !s.is_empty())?;
    if raw.starts_with("https://") || raw.starts_with('/') {
        site.image(raw).ok()
    } else {
        site.image(&format!("/{raw}")).ok()
    }
}

fn groups<'a>(
    series: &'a Value,
    chapter: &'a Value,
    preferred: Option<&str>,
) -> ResultOf<Vec<&'a str>> {
    let available = object(&chapter["groups"])?;
    let sort = chapter["preferred_sort"]
        .as_array()
        .or_else(|| series["preferred_sort"].as_array());
    let Some(sort) = sort else {
        return Ok(available.keys().map(String::as_str).collect());
    };
    let best = preferred
        .into_iter()
        .chain(sort.iter().filter_map(Value::as_str))
        .find_map(|id| available.get_key_value(id).map(|(k, _)| k))
        .or_else(|| available.keys().next())
        .ok_or(INVALID)?;
    Ok(vec![best])
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn language<'a>(&self, key: &'a str) -> &'a str {
        C::language(key)
    }

    fn filters(&self) -> Vec<FilterDef> {
        if C::LANGUAGES.is_empty() {
            return vec![];
        }
        vec![FilterDef::Select {
            id: "language".into(),
            label: "Language".into(),
            options: C::LANGUAGES.iter().map(|s| (*s).into()).collect(),
        }]
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let lang = filters
                .iter()
                .find(|f| f.id == "language")
                .map(|f| f.value.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| C::LANGUAGES.first().copied().unwrap_or(self.site().lang));
            if !C::LANGUAGES.is_empty() && !C::LANGUAGES.contains(&lang) {
                return Err(INVALID.into());
            }
            let data = load(self.site(), "get_all_series")?;
            let mut rows: Vec<_> = object(&data)?.iter().collect();
            if listing == "latest" {
                rows.sort_by_key(|(_, r)| std::cmp::Reverse(r["last_updated"].as_i64()));
            }
            let text = query.to_lowercase();
            for (title, row) in rows {
                let slug = field(row, "slug")?;
                if !token(slug) || C::language(slug) != lang {
                    continue;
                }
                let found = match query.strip_prefix("slug:") {
                    Some(id) => slug == id,
                    None => title.to_lowercase().contains(&text),
                };
                if found {
                    books.push(BookItem {
                        key: format!("series/{slug}"),
                        title: title.clone(),
                        author: row["author"].as_str().map(String::from),
                        cover_url: cover(self.site(), row),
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
        let row = series(self.site(), key)?;
        let description = match row["description"].as_str() {
            Some(raw) if raw.contains('<') => Some(Node::parse(raw)?.text()),
            text => text.map(String::from),
        };
        Ok(BookDetails {
            key: key.into(),
            title: field(&row, "title")?.into(),
            description,
            author: row["author"].as_str().map(String::from),
            cover_url: cover(self.site(), &row),
            status: None,
            genres: vec![],
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = series(self.site(), key)?;
        let preference = settings::get("SCANLATOR_PREFERENCE");
        let mut items = vec![];
        for (num, ch) in object(&row["chapters"])? {
            let number = num
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(INVALID)?;
            if !token(num) {
                return Err(INVALID.into());
            }
            for group in groups(&row, ch, preference.as_deref())? {
                if !token(group) {
                    return Err(INVALID.into());
                }
                let label = row["groups"][group].as_str().unwrap_or(group);
                let title = ch["title"].as_str().ok_or(INVALID)?;
                items.push(ChapterItem {
                    key: chapter_key(key, &format!("{num}/{group}")),
                    title: format!("{num} - {title} [{label}]"),
                    number: Some(number),
                    date_upload: ch["release_date"][group]
                        .as_i64()
                        .and_then(|s| s.checked_mul(1000)),
                });
            }
        }
        items.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(items)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let (_, part) = key.split_once("/chapter/").ok_or(DENIED)?;
        let (num, group) = part.split_once('/').ok_or(DENIED)?;
        if !token(num) || !token(group) {
            return Err(DENIED.into());
        }
        let row = series(self.site(), work)?;
        let ch = &row["chapters"][num];
        let pages = ch["groups"][group].as_array().ok_or(DENIED)?;
        let folder = segment(field(ch, "folder")?)?;
        let slug = field(&row, "slug")?;
        pages
            .iter()
            .map(|item| {
                let file = segment(item.as_str().ok_or(INVALID)?)?;
                Ok(format!(
                    "/media/manga/{slug}/chapters/{folder}/{group}/{file}"
                ))
            })
            .collect()
    }
}
