//! Keiyoushi BlossomScans.kt, Dto.kt and Filters.kt (79b9d048914d, Apache-2.0).
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
use std::{collections::HashSet, marker::PhantomData};

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Trier par",
    options: &[
        ("Popularité", "popularity"),
        ("Favoris", "favorites"),
        ("Récents", "recent"),
        ("Nouvelles séries", "new"),
        ("A - Z", "alphabetical"),
        ("Séries du site", "blossom"),
        ("VIP", "premium"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Statut",
    options: &[
        ("Tous", ""),
        ("En cours", "ongoing"),
        ("Terminé", "completed"),
    ],
};

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn api(site: &Site, path: &str) -> ResultOf<Value> {
    serde_json::from_str(&get(&format!("{}/api/{path}", site.base()))?).map_err(|_| INVALID.into())
}

fn image(site: &Site, url: &str) -> ResultOf<String> {
    if url.starts_with("https://") || url.starts_with('/') {
        site.image(url)
    } else if url.contains(':') || url.is_empty() {
        Err(DENIED.into())
    } else {
        site.image(&format!("/{url}"))
    }
}

fn book(site: &Site, row: &Value) -> ResultOf<BookItem> {
    if !site.nsfw && row["adultContent"] == true {
        return Err(DENIED.into());
    }
    Ok(BookItem {
        key: row["slug"]
            .as_str()
            .filter(|s| token(s))
            .ok_or(INVALID)?
            .into(),
        title: row["title"].as_str().ok_or(INVALID)?.trim().into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["cover"].as_str().and_then(|s| image(site, s).ok()),
    })
}

fn series(site: &Site, key: &str) -> ResultOf<Value> {
    if !token(key) {
        return Err(DENIED.into());
    }
    let row = api(site, &format!("series/{key}"))?;
    if book(site, &row)?.key != key {
        return Err(DENIED.into());
    }
    Ok(row)
}

fn index<'a>(key: &str, data: &'a Value) -> ResultOf<Vec<(ChapterItem, &'a Value)>> {
    let mut rows = vec![];
    let mut seen = HashSet::new();
    for row in data["chapters"].as_array().ok_or(INVALID)?.iter().rev() {
        let id = row["chapterId"]
            .as_str()
            .filter(|s| token(s))
            .ok_or(INVALID)?;
        if !seen.insert(id) {
            return Err(INVALID.into());
        }
        if row
            .get("isPremium")
            .is_some_and(|v| v.as_bool() != Some(false))
        {
            continue;
        }
        let number = row["number"].as_f64().ok_or(INVALID)? as f32;
        if !number.is_finite() {
            return Err(INVALID.into());
        }
        let mut title = format!("Chapitre {number}");
        if let Some(s) = row["title"].as_str().filter(|s| !s.is_empty()) {
            title.push_str(&format!(" - {s}"));
        }
        rows.push((
            ChapterItem {
                key: chapter_key(key, id),
                title,
                number: Some(number),
                date_upload: None,
            },
            row,
        ));
    }
    Ok(rows)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            STATUS.definition(),
            FilterDef::Text {
                id: "genres".into(),
                label: "Genres".into(),
            },
        ]
    }

    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let sort = match listing {
            "latest" => "recent",
            "popular" => "popularity",
            _ => SORT.selected(fields)?.unwrap_or("popularity"),
        };
        let mut path = format!("series?page={page}&limit=36&sort={sort}");
        if !q.is_empty() {
            path.push_str(&format!("&search={}", enc(q)));
        }
        if let Some(status) = STATUS.selected(fields)?.filter(|s| !s.is_empty()) {
            path.push_str(&format!("&status={status}"));
        }
        if let Some(input) = fields
            .iter()
            .find(|v| v.id == "genres" && !v.value.trim().is_empty())
        {
            let available = api(self.site(), "genres")?;
            let mut names = vec![];
            for name in input.value.split(',') {
                let value = available
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|s| s.eq_ignore_ascii_case(name.trim()))
                    .ok_or(INVALID)?;
                names.push(value);
            }
            path.push_str(&format!("&genres={}", enc(&names.join(","))));
        }
        let data = api(self.site(), &path)?;
        let pagination = &data["pagination"];
        if pagination["page"].as_u64() != Some(u64::from(page)) {
            return Err(INVALID.into());
        }
        let mut books = vec![];
        for row in data["data"].as_array().ok_or(INVALID)? {
            if self.site().nsfw || row["adultContent"] != true {
                books.push(book(self.site(), row)?);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) < pagination["totalPages"].as_u64().ok_or(INVALID)?,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = series(self.site(), key)?;
        let item = book(self.site(), &data)?;
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            status: data["status"].as_str().map(String::from),
            description: data["synopsis"].as_str().map(String::from),
            genres: data["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["name"].as_str().map(String::from))
                .collect(),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key, &series(self.site(), key)?)?
            .into_iter()
            .map(|(chapter, _)| chapter)
            .collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let data = series(self.site(), work)?;
        let (_, row) = index(work, &data)?
            .into_iter()
            .find(|(c, _)| c.key == key)
            .ok_or(DENIED)?;
        let pages: Vec<String> =
            serde_json::from_str(row["pages"].as_str().ok_or(INVALID)?).map_err(|_| INVALID)?;
        pages.iter().map(|url| image(self.site(), url)).collect()
    }
}
