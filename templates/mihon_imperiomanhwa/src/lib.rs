//! Keiyoushi ImperioManhwa.kt and DTOs (79b9d048914d, Apache-2.0).
//! Public Inertia data only. A preview followed by sealed pages is unsupported.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const FILTERS: &[Select<'static>] = &[
    Select {
        id: "orden",
        label: "Orden",
        options: &[
            ("Vistas", "vistas"),
            ("Reciente", "reciente"),
            ("Nuevas", "nuevas"),
            ("Valoradas", "valoradas"),
            ("Seguidas", "seguidas"),
            ("Alfabético", "alfabetico"),
        ],
    },
    Select {
        id: "tipo",
        label: "Tipo",
        options: &[
            ("Todos", ""),
            ("Manga", "manga"),
            ("Manhwa", "manhwa"),
            ("Manhua", "manhua"),
            ("Webtoon", "webtoon"),
        ],
    },
    Select {
        id: "estado",
        label: "Estado",
        options: &[
            ("Todos", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
            ("Hiatus", "hiatus"),
            ("Cancelled", "cancelled"),
        ],
    },
];

fn props(site: &Site, path: &str) -> ResultOf<Value> {
    let doc = Node::parse(&get(&format!("{}{path}", site.base()))?)?;
    let script = doc
        .select_first("script[data-page='app']")?
        .ok_or(INVALID)?;
    let mut page: Value = serde_json::from_str(&script.text()).map_err(|_| INVALID)?;
    if page["component"] == "Reader/Locked" {
        return Err(DENIED.into());
    }
    if !page["props"].is_object() {
        return Err(INVALID.into());
    }
    Ok(page["props"].take())
}

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn slug(key: &str) -> ResultOf<&str> {
    key.strip_prefix("manga/")
        .filter(|s| token(s))
        .ok_or_else(|| DENIED.into())
}

fn book(site: &Site, row: &Value) -> ResultOf<BookItem> {
    let url = row["url"].as_str().ok_or(INVALID)?;
    let key = url
        .strip_prefix(site.base())
        .unwrap_or(url)
        .strip_prefix('/')
        .ok_or(DENIED)?
        .trim_end_matches('/');
    slug(key)?;
    let cover_url = row["cover_canonical"]
        .as_str()
        .or_else(|| row["cover"].as_str())
        .and_then(|s| site.image(s).ok());
    Ok(BookItem {
        key: key.into(),
        title: row["title"].as_str().ok_or(INVALID)?.into(),
        cover_url,
        author: None,
    })
}

fn series(site: &Site, key: &str) -> ResultOf<Value> {
    slug(key)?;
    let data = props(site, &format!("/{key}/"))?;
    if book(site, &data["series"])?.key != key {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn names(group: &Value) -> Vec<String> {
    group
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(String::from))
        .collect()
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        let mut fields: Vec<_> = FILTERS.iter().map(Select::definition).collect();
        for (id, label) in [("genero", "Género"), ("seccion", "Sección")] {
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
        let mut path = if page > 1 {
            format!("/manga/page/{page}/")
        } else {
            "/manga/".into()
        };
        let mut params = vec![];
        if !q.is_empty() {
            path = if self.site().lang == "es" {
                "/buscar/".into()
            } else {
                "/search/".into()
            };
            params.push(format!("q={}", enc(q)));
            if page > 1 {
                params.push(format!("page={page}"));
            }
        } else if listing == "popular" {
            params.push("orden=vistas".into());
        } else if listing == "search" {
            for filter in FILTERS {
                if let Some(value) = filter.selected(fields)?.filter(|s| !s.is_empty()) {
                    params.push(format!("{}={value}", filter.id));
                }
            }
            let mut home = None;
            for field in fields
                .iter()
                .filter(|v| matches!(v.id.as_str(), "genero" | "seccion") && !v.value.is_empty())
            {
                if home.is_none() {
                    home = Some(props(self.site(), "/")?);
                }
                let data = home.as_ref().ok_or(INVALID)?;
                let (rows, name, value) = if field.id == "genero" {
                    (&data["genres"], "name", "slug")
                } else {
                    (&data["content"]["sections"], "label", "code")
                };
                let option = rows
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .find(|v| {
                        v[name]
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(&field.value))
                    })
                    .ok_or(INVALID)?;
                params.push(format!(
                    "{}={}",
                    field.id,
                    enc(option[value].as_str().ok_or(INVALID)?)
                ));
            }
        }
        if !params.is_empty() {
            path.push('?');
            path.push_str(&params.join("&"));
        }
        let data = props(self.site(), &path)?;
        let books = data["series"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|row| book(self.site(), row))
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            books,
            has_next_page: data["pagination"]["next"].is_string(),
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = series(self.site(), key)?;
        let row = &data["series"];
        let item = book(self.site(), row)?;
        let mut genres = names(&row["genres"]);
        genres.extend(names(&row["tags"]));
        let authors = names(&row["authors"]);
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            cover_url: item.cover_url,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            description: row["synopsis"].as_str().map(String::from),
            status: row["status"].as_str().map(String::from),
            genres,
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let data = series(self.site(), key)?;
        let all: Value;
        let rows = if data["chapters_pagination"]["last"]
            .as_u64()
            .ok_or(INVALID)?
            > 1
        {
            let raw = data["paths"]["chapters"].as_str().ok_or(INVALID)?;
            let path = if raw.starts_with('/') {
                raw.into()
            } else {
                format!("/{key}/{raw}")
            };
            safe_path(&path)?;
            if !path.starts_with(&format!("/{key}/")) || path.contains('?') {
                return Err(DENIED.into());
            }
            all = serde_json::from_str(&get(&format!("{}{path}.json", self.site().base()))?)
                .map_err(|_| INVALID)?;
            &all["items"]
        } else {
            &data["chapters"]
        };
        let mut chapters = vec![];
        for row in rows.as_array().ok_or(INVALID)?.iter().rev() {
            if row["locked"].as_bool() != Some(false) {
                continue;
            }
            let id = row["slug"].as_str().filter(|s| token(s)).ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, id),
                title: row["label"].as_str().ok_or(INVALID)?.into(),
                number: None,
                date_upload: None,
            });
        }
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|row| row.key == key) {
            return Err(DENIED.into());
        }
        let id = key.rsplit('/').next().ok_or(DENIED)?;
        let data = props(self.site(), &format!("/{work}/{id}/"))?;
        if data["series"]["slug"].as_str() != Some(slug(work)?) {
            return Err(DENIED.into());
        }
        if !data["dims"].as_array().ok_or(INVALID)?.is_empty() {
            return Err(UNSUPPORTED.into());
        }
        let mut pages = vec![];
        for row in data["pages"].as_array().ok_or(INVALID)? {
            let raw = row["src"]
                .as_str()
                .or_else(|| {
                    row["srcset"]
                        .as_str()?
                        .rsplit(", ")
                        .next()?
                        .split_whitespace()
                        .next()
                })
                .ok_or(INVALID)?;
            pages.push((row["n"].as_u64().ok_or(INVALID)?, self.site().image(raw)?));
        }
        pages.sort_by_key(|pair| pair.0);
        if pages
            .iter()
            .enumerate()
            .any(|(i, (n, _))| *n != i as u64 + 1)
        {
            return Err(INVALID.into());
        }
        Ok(pages.into_iter().map(|(_, url)| url).collect())
    }
}
