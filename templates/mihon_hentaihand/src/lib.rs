//! Keiyoushi lib-multisrc/hentaihand 79b9d048914d, Apache-2.0.
//! The two registered variants both use single chapters without login.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
use std::marker::PhantomData;

pub trait Config: Default {
    const LANGS: &'static [(&'static str, &'static [u32])];
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort By",
    options: &[
        ("Upload Date", "uploaded_at"),
        ("Title", "title"),
        ("Pages", "pages"),
        ("Favorites", "favorites"),
        ("Popularity", "popularity"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order By",
    options: &[("Descending", "desc"), ("Ascending", "asc")],
};
const DURATION: Select<'static> = Select {
    id: "duration",
    label: "Duration",
    options: &[
        ("Today", "day"),
        ("This Week", "week"),
        ("This Month", "month"),
        ("This Year", "year"),
        ("All Time", "all"),
    ],
};
const TERMS: &[(&str, &str)] = &[
    ("categories", "Categories"),
    ("tags", "Tags"),
    ("artists", "Artists"),
    ("groups", "Groups"),
    ("characters", "Characters"),
    ("parodies", "Parodies"),
    ("languages", "Other Languages"),
];
const ATTRIBUTES: &[(&str, &str)] = &[
    ("Translated", "translated"),
    ("Speechless", "speechless"),
    ("Rewritten", "rewritten"),
];
const STATUSES: &[(&str, &str)] = &[
    ("Ongoing", "ongoing"),
    ("Complete", "complete"),
    ("On Hold", "onhold"),
    ("Canceled", "canceled"),
];

fn field<'a>(fields: &'a [FilterValue], id: &str) -> &'a str {
    fields
        .iter()
        .find(|f| f.id == id)
        .map(|f| f.value.trim())
        .unwrap_or("")
}

fn slug(raw: &str) -> ResultOf<&str> {
    safe_path(raw)?;
    if raw.contains(['/', ':', '?']) || raw.len() > 190 {
        return Err(DENIED.into());
    }
    Ok(raw)
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(String::from))
        .collect()
}

impl<C: Config> Family<C> {
    fn api(&self, path: &str) -> ResultOf<Value> {
        if !self.site().nsfw {
            return Err(DENIED.into());
        }
        let body = get(&format!("{}/api/{path}", self.site().base()))?;
        serde_json::from_str(&body).map_err(|_| INVALID.into())
    }

    fn lookup(&self, uri: &str, term: &str) -> ResultOf<Option<u64>> {
        let data = self.api(&format!("{uri}?q={}", enc(term)))?;
        let matches = data["data"].as_array().ok_or(INVALID)?;
        Ok(matches
            .iter()
            .find(|v| {
                v["name"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(term))
            })
            .and_then(|v| v["id"].as_u64()))
    }

    fn search(&self, q: &str, fields: &[FilterValue], params: &mut Vec<String>) -> ResultOf<()> {
        let mut resolved = false;
        if !q.is_empty() && TERMS.iter().all(|(name, _)| field(fields, name).is_empty()) {
            for uri in ["tags", "artists", "characters"] {
                if let Some(id) = self.lookup(uri, q)? {
                    params.push(format!("{uri}%5B0%5D={id}"));
                    resolved = true;
                    break;
                }
            }
        }
        if !q.is_empty() && !resolved {
            params.push(format!("q={}", enc(q)));
        }
        for select in [SORT, ORDER, DURATION] {
            let value = select.selected(fields)?.unwrap_or(select.options[0].1);
            params.push(format!("{}={value}", select.id));
        }
        let mut budget = 6;
        for (name, _) in TERMS {
            for (i, label) in field(fields, name)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .enumerate()
            {
                if budget == 0 {
                    return Err(LIMIT.into());
                }
                budget -= 1;
                let id = self.lookup(name, label)?.ok_or(INVALID)?;
                params.push(format!("{name}%5B{i}%5D={id}"));
            }
        }
        for (key, options) in [("attributes", ATTRIBUTES), ("statuses", STATUSES)] {
            for item in field(fields, key)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let (_, value) = options
                    .iter()
                    .find(|(label, _)| label.eq_ignore_ascii_case(item))
                    .ok_or(INVALID)?;
                params.push(format!("{key}={value}"));
            }
        }
        Ok(())
    }

    fn item(&self, lang: &str, row: &Value) -> ResultOf<BookItem> {
        let name = slug(row["slug"].as_str().ok_or(INVALID)?)?;
        let mut authors = names(&row["authors"]);
        if authors.is_empty() {
            authors = names(&row["artists"]);
        }
        Ok(BookItem {
            key: format!("{lang}/{name}"),
            title: row["title"].as_str().ok_or(INVALID)?.into(),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            cover_url: row["image_url"]
                .as_str()
                .and_then(|v| self.site().image(v).ok()),
        })
    }
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        match key.split_once('/') {
            Some(("all", _)) | None => SITE_LANGUAGE,
            Some((l, _)) => l,
        }
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut fields = vec![
            Select {
                id: "lang",
                label: "Language",
                options: C::LANGS,
            }
            .definition(),
            SORT.definition(),
            ORDER.definition(),
            DURATION.definition(),
        ];
        for (id, label) in TERMS.iter().copied().chain([
            (
                "attributes",
                "Attributes (Translated, Speechless, Rewritten)",
            ),
            ("statuses", "Status (Ongoing, Complete, On Hold, Canceled)"),
        ]) {
            fields.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        fields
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
        let code = field(fields, "lang");
        let lang = if code.is_empty() { "all" } else { code };
        let (_, ids) = C::LANGS.iter().find(|(l, _)| *l == lang).ok_or(INVALID)?;
        let mut params = vec![format!("page={page}")];
        match listing {
            "popular" | "latest" => {
                let order = if listing == "popular" {
                    "popularity"
                } else {
                    "uploaded_at"
                };
                params.push(format!("sort={order}&order=desc&duration=all"));
            }
            "search" => self.search(q, fields, &mut params)?,
            _ => return Err(UNSUPPORTED.into()),
        }
        for (i, id) in ids.iter().enumerate() {
            params.push(format!("languages%5B-{}%5D={id}", i + 1));
        }
        let result = self.api(&format!("comics?{}", params.join("&")))?;
        let books = result["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| self.item(lang, v))
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: result["next_page_url"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, name) = key.split_once('/').ok_or(DENIED)?;
        if !C::LANGS.iter().any(|(code, _)| *code == lang) {
            return Err(DENIED.into());
        }
        let row = self.api(&format!("comics/{}", slug(name)?))?;
        let item = self.item(lang, &row)?;
        if item.key != key {
            return Err(DENIED.into());
        }
        let mut genres = names(&row["tags"]);
        genres.extend(names(&row["relationships"]));
        if let Some(category) = row["category"]["name"].as_str() {
            genres.push(category.into());
        }
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            cover_url: item.cover_url,
            author: item.author,
            genres,
            description: row["description"].as_str().map(String::from),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "single"),
            title: "Chapter".into(),
            number: None,
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if chapter_key(key, "single") != part {
            return Err(DENIED.into());
        }
        self.details(key)?;
        let name = key.split_once('/').ok_or(DENIED)?.1;
        let data = self.api(&format!("comics/{name}/images"))?;
        let mut pages = std::collections::BTreeMap::new();
        for row in data["images"].as_array().ok_or(INVALID)? {
            let n = row["page"].as_u64().ok_or(INVALID)?;
            let url = self
                .site()
                .image(row["source_url"].as_str().ok_or(INVALID)?)?;
            if pages.insert(n, url).is_some() {
                return Err(INVALID.into());
            }
        }
        Ok(pages.into_values().collect())
    }
}

const SITE_LANGUAGE: &str = "multi";
