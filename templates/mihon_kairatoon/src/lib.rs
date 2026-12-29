//! Kairatoon.kt, Dto.kt and Filters.kt (Keiyoushi 79b9d048914d, Apache-2.0).
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En popüler", "popular"),
        ("En yeni bölümler", "newest"),
        ("En yüksek puan", "top_rated"),
        ("En çok yorumlanan", "most_commented"),
        ("Alfabetik", "title"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tümü", ""),
        ("Devam Ediyor", "ongoing"),
        ("Tamamlandı", "completed"),
        ("Mola", "hiatus"),
        ("Sezon Finali", "season_end"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tip",
    options: &[
        ("Tümü", ""),
        ("Manhwa", "manhwa"),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
    ],
};

fn api(site: &Site, endpoint: &str) -> ResultOf<Value> {
    let response = get(&format!("{}/api/{endpoint}", site.base()))?;
    serde_json::from_str(&response).map_err(|_| INVALID.into())
}

fn image(site: &Site, raw: &str) -> ResultOf<String> {
    if raw.starts_with("https://") || raw.starts_with('/') {
        site.image(raw)
    } else if raw.is_empty() || raw.contains(':') {
        Err(DENIED.into())
    } else {
        site.image(&format!("/{raw}"))
    }
}

fn slug(key: &str) -> ResultOf<&str> {
    key.strip_prefix("webtoon/")
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 150
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
        .ok_or_else(|| DENIED.into())
}

fn public(row: &Value) -> bool {
    row["type"]
        .as_str()
        .is_some_and(|s| !s.eq_ignore_ascii_case("novel"))
        && ["is_hidden", "adult_login_required"]
            .iter()
            .all(|k| row.get(*k).is_none_or(|v| v == false))
}

fn item(site: &Site, row: &Value) -> ResultOf<BookItem> {
    if !public(row) {
        return Err(DENIED.into());
    }
    let key = format!("webtoon/{}", row["slug"].as_str().ok_or(INVALID)?);
    slug(&key)?;
    Ok(BookItem {
        key,
        title: row["title"].as_str().ok_or(INVALID)?.trim().into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["cover_image_path"]
            .as_str()
            .and_then(|s| image(site, s).ok()),
    })
}

fn details(site: &Site, key: &str) -> ResultOf<Value> {
    let data = api(site, &format!("webtoons/{}/detail", slug(key)?))?;
    if item(site, &data["webtoon"])?.key != key {
        return Err(DENIED.into());
    }
    Ok(data)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            STATUS.definition(),
            TYPE.definition(),
            FilterDef::Text {
                id: "genre".into(),
                label: "Tür".into(),
            },
        ]
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let sort = match listing {
            "popular" => "popular",
            "latest" => "newest",
            _ => SORT.selected(filters)?.unwrap_or("popular"),
        };
        let mut params = vec![];
        if !query.is_empty() {
            params.push(format!("q={}", enc(query)));
        }
        if let Some(input) = filters
            .iter()
            .find(|f| f.id == "genre" && !f.value.trim().is_empty())
        {
            let data = api(self.site(), "genres")?;
            let mut genres = vec![];
            for name in input.value.split(',') {
                let value = data
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .filter_map(|g| g["name"].as_str())
                    .find(|s| s.to_lowercase() == name.trim().to_lowercase())
                    .ok_or(INVALID)?;
                genres.push(value);
            }
            params.push(format!("genre={}", enc(&genres.join(","))));
        }
        for filter in [STATUS, TYPE] {
            if let Some(v) = filter.selected(filters)?.filter(|s| !s.is_empty()) {
                params.push(format!("{}={}", filter.id, v));
            }
        }
        let mut count = "webtoons/count".to_owned();
        if !params.is_empty() {
            count.push('?');
            count.push_str(&params.join("&"));
        }
        let total = api(self.site(), &count)?["total"].as_u64().ok_or(INVALID)?;
        params.push(format!("sort={sort}&limit=24&page={page}"));
        let data = api(self.site(), &format!("webtoons?{}", params.join("&")))?;
        let books = data
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter(|row| public(row))
            .map(|row| item(self.site(), row))
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) * 24 < total,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = details(self.site(), key)?;
        let row = &data["webtoon"];
        let book = item(self.site(), row)?;
        let mut genres = vec![row["type"].as_str().ok_or(INVALID)?.to_string()];
        for field in ["genres", "tags"] {
            for value in row[field]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !genres.iter().any(|s| s == value) {
                    genres.push(value.into());
                }
            }
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            genres,
            description: row["synopsis"].as_str().map(String::from),
            status: row["status"].as_str().map(String::from),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let data = details(self.site(), key)?;
        let mut seen = std::collections::HashSet::new();
        let mut entries = vec![];
        for row in data["chapters"].as_array().ok_or(INVALID)? {
            let n = row["number"]
                .as_f64()
                .filter(|v| *v >= 0.0 && *v <= 1_000_000.0)
                .ok_or(INVALID)?;
            let id = n.to_string();
            if !seen.insert(id.clone()) {
                return Err(INVALID.into());
            }
            if row
                .get("is_premium_active")
                .is_some_and(|v| v.as_bool() != Some(false))
            {
                continue;
            }
            entries.push(ChapterItem {
                key: chapter_key(key, &id),
                title: row["title"].as_str().ok_or(INVALID)?.into(),
                number: Some(n as f32),
                date_upload: None,
            });
        }
        Ok(entries)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        let id = key.rsplit('/').next().ok_or(DENIED)?;
        let data = api(self.site(), &format!("webtoons/{}/read/{id}", slug(work)?))?;
        data["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| image(self.site(), v.as_str().ok_or(INVALID)?))
            .collect()
    }
}
