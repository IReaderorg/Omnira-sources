//! Keiyoushi Komiko.kt / Dto.kt, 79b9d048914d, Apache-2.0.
//! Display only the publisher's free sample. Never request purchased content.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
    const VERSION: &'static str;
    const EBOOK: bool;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const SORT: Select<'static> = Select {
    id: "tri",
    label: "Trier par",
    options: &[
        ("Popularité", "0"),
        ("Titre", "1"),
        ("Date de parution", "2"),
    ],
};
const MODE: Select<'static> = Select {
    id: "mode",
    label: "Genres cochés",
    options: &[("Au moins un", ""), ("Tous", "et")],
};

fn request<C: Config>(route: &str) -> ResultOf<Value> {
    let raw = get(&format!("{}/{}/{route}", C::site().origins[1], C::VERSION))?;
    let data = raw
        .strip_prefix(")]}',\n")
        .or_else(|| raw.strip_prefix(")]}',\r\n"))
        .unwrap_or(&raw);
    serde_json::from_str(data).map_err(|_| INVALID.into())
}

fn genre(row: &Value) -> Option<&str> {
    let s = row["genre"].as_str()?;
    Some(
        s.rsplit_once(" (")
            .filter(|(_, n)| {
                n.strip_suffix(')')
                    .is_some_and(|v| v.parse::<u32>().is_ok())
            })
            .map(|p| p.0)
            .unwrap_or(s),
    )
}

fn catalogue<C: Config>(
    page: u32,
    query: &str,
    filters: &[FilterValue],
    sort: &str,
) -> ResultOf<Value> {
    let ebook = if C::EBOOK { "&ebook=1" } else { "" };
    let mut url = "catalogue/?type=manga".to_owned();
    if let Some(input) = filters
        .iter()
        .find(|f| f.id == "genres" && !f.value.trim().is_empty())
    {
        let available = request::<C>(&format!(
            "catalogue/?type=manga&q=&init=true&tri=0&pageSize=1&pageIndex=0{ebook}"
        ))?;
        let mut ids = vec![];
        for label in input.value.split(',') {
            let row = available["genres"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .find(|row| {
                    genre(row).is_some_and(|v| v.to_lowercase() == label.trim().to_lowercase())
                })
                .ok_or(INVALID)?;
            ids.push(row["id_genre"].as_u64().ok_or(INVALID)?.to_string());
        }
        url.push_str(&format!("&genres={}", enc(&ids.join(", "))));
        if MODE.selected(filters)? == Some("et") {
            url.push_str("&genres_mode=et");
        }
    }
    url.push_str(&format!(
        "&q={}&init=false&tri={sort}&pageSize=48&pageIndex={}{ebook}",
        enc(query),
        page.checked_sub(1).ok_or(INVALID)?
    ));
    request::<C>(&url)
}

fn item(site: &Site, row: &Value, image: &str) -> ResultOf<BookItem> {
    let seo = row["seo"]
        .as_str()
        .filter(|s| !s.is_empty() && !s.contains(['/', '?']))
        .ok_or(INVALID)?;
    safe_path(seo)?;
    let id = row["ref"].as_u64().ok_or(INVALID)?;
    Ok(BookItem {
        key: format!("{seo}/{id}"),
        title: row["titre"].as_str().ok_or(INVALID)?.into(),
        cover_url: row["images"][image][0]
            .as_str()
            .and_then(|s| site.image(s).ok()),
        author: None,
    })
}

fn product<C: Config>(key: &str) -> ResultOf<Value> {
    let (_, id) = key.split_once('/').ok_or(DENIED)?;
    let number = id.parse::<u64>().map_err(|_| DENIED)?;
    let mut response = request::<C>(&format!("produit/?id={number}"))?;
    let row = response
        .get_mut("produit")
        .filter(|v| v.is_object())
        .ok_or("source.removed")?
        .take();
    if item(C::site(), &row, "img_grande")?.key != key {
        return Err(DENIED.into());
    }
    Ok(row)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            MODE.definition(),
            FilterDef::Text {
                id: "genres".into(),
                label: "Genres".into(),
            },
        ]
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let sort = match listing {
            "latest" => "2",
            "popular" => "0",
            _ => SORT.selected(fields)?.unwrap_or("0"),
        };
        let data = catalogue::<C>(page, query, fields, sort)?;
        let books = data["produits"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|row| item(self.site(), row, "img_mobile_400"))
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) * 48 < data["nb"].as_u64().ok_or(INVALID)?,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = product::<C>(key)?;
        let book = item(self.site(), &row, "img_grande")?;
        let mut credits = vec![];
        for id in ["auteur", "scenariste"] {
            if let Some(s) = row["manga"][id].as_str().filter(|s| !s.trim().is_empty())
                && !credits.contains(&s)
            {
                credits.push(s);
            }
        }
        let notes: Vec<_> = ["description", "type_licence", "age"]
            .iter()
            .filter_map(|k| row[*k].as_str())
            .collect();
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            status: None,
            author: (!credits.is_empty()).then(|| credits.join(", ")),
            description: (!notes.is_empty()).then(|| notes.join("\n")),
            genres: row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(genre)
                .map(String::from)
                .collect(),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = product::<C>(key)?;
        if row["extraits"].as_array().ok_or(INVALID)?.is_empty() {
            return Ok(vec![]);
        }
        Ok(vec![ChapterItem {
            key: chapter_key(key, &row["ref"].to_string()),
            title: "Extrait".into(),
            number: None,
            date_upload: None,
        }])
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let row = product::<C>(work)?;
        let pages = row["extraits"].as_array().ok_or(INVALID)?;
        if pages.is_empty() || key != chapter_key(work, &row["ref"].to_string()) {
            return Err(DENIED.into());
        }
        pages
            .iter()
            .map(|v| {
                v["full"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| INVALID.into())
            })
            .collect()
    }
}
