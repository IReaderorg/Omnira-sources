//! CrunchyScanSt.kt, Dto.kt and Filters.kt, Keiyoushi 79b9d048914d (Apache-2.0).
//! Read only already public pages. No challenge submission or session retries.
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

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Trier par",
    options: &[
        ("Populaire", "populaire"),
        ("Tendance", "tendance"),
        ("Nouveautés", "nouveautes"),
        ("Note", "note"),
        ("A-Z", "az"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Statut",
    options: &[
        ("Tous", ""),
        ("En cours", "En Cours"),
        ("Terminé", "Terminé"),
        ("En pause", "En Pause"),
        ("Abandonné", "Abandonné"),
    ],
};
const TYPES: &[&str] = &[
    "Manga",
    "Manhwa",
    "Manhua",
    "Comics",
    "BD",
    "Global-Manga",
    "Novel",
    "Artbook",
    "Guidebook",
    "Anime-Comics",
    "Fanfiction",
];
const GENRES: &[&str] = &[
    "Fantastique",
    "Action",
    "Aventure",
    "Drame",
    "Romance",
    "Comédie",
    "Science-Fiction",
    "Slice of Life",
    "Fantasy",
    "School-Life",
    "Surnaturel",
    "Historique",
    "Mystère",
    "Thriller",
    "Horreur",
    "Psychologique",
    "Mature",
    "Tragique",
    "Ecchi",
    "Histoires courtes",
    "Polar",
    "Erotique",
    "Sport",
    "Biographique",
    "Shônen-aï",
    "Shôjo-aï",
    "Isekai",
    "Nekketsu",
    "Documentaire",
    "Yonkoma",
];

fn document(site: &Site, route: &str) -> ResultOf<Node> {
    let doc = Node::parse(&get(&format!("{}/{route}", site.base()))?)?;
    if doc.select_first(".cf-turnstile")?.is_some() {
        return Err("source.verification".into());
    }
    Ok(doc)
}

fn field(node: &Node, selector: &str) -> ResultOf<String> {
    Ok(node.select_first(selector)?.ok_or(INVALID)?.text())
}

fn slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() < 128
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn series(work: &str) -> ResultOf<()> {
    let (kind, id) = work.split_once('/').ok_or(DENIED)?;
    if !slug(kind) || !slug(id) {
        return Err(DENIED.into());
    }
    Ok(())
}

fn path(site: &Site, node: &Node) -> ResultOf<String> {
    let href = node.attr("href").ok_or(INVALID)?;
    let href = href.strip_prefix(site.base()).unwrap_or(&href);
    Ok(href
        .strip_prefix('/')
        .ok_or(DENIED)?
        .trim_end_matches('/')
        .into())
}

fn metadata(doc: &Node) -> ResultOf<(Option<String>, Vec<String>)> {
    let Some(script) = doc.select_first("script[type='application/ld+json']")? else {
        return Ok((None, vec![]));
    };
    let data: Value = serde_json::from_str(&script.text()).map_err(|_| INVALID)?;
    for node in data["@graph"].as_array().into_iter().flatten() {
        if !node["@id"].as_str().is_some_and(|s| s.ends_with("#book")) {
            continue;
        }
        let genres = match &node["genre"] {
            Value::Array(items) => items
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
            Value::String(s) => vec![s.clone()],
            _ => vec![],
        };
        return Ok((node["description"].as_str().map(String::from), genres));
    }
    Ok((None, vec![]))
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
                id: "type".into(),
                label: "Types (séparés par des virgules)".into(),
            },
            FilterDef::Text {
                id: "genre".into(),
                label: "Genres (séparés par des virgules)".into(),
            },
        ]
    }

    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if !(1..=10000).contains(&page) {
            return Err(LIMIT.into());
        }
        let mut params = vec![];
        if !q.is_empty() {
            params.push(format!("q={}", enc(q)));
        }
        let sort = match listing {
            "popular" => Some("populaire"),
            "latest" => Some("nouveautes"),
            _ => SORT.selected(filters)?,
        };
        if let Some(sort) = sort {
            params.push(format!("sort={sort}"));
        }
        if listing == "search" {
            if let Some(status) = STATUS.selected(filters)?.filter(|v| !v.is_empty()) {
                params.push(format!("status={}", enc(status)));
            }
            for (id, choices) in [("type", TYPES), ("genre", GENRES)] {
                for field in filters.iter().filter(|f| f.id == id) {
                    for input in field
                        .value
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        let value = choices
                            .iter()
                            .find(|v| v.eq_ignore_ascii_case(input))
                            .ok_or(INVALID)?;
                        params.push(format!("{id}={}", enc(value)));
                    }
                }
            }
        }
        if page > 1 {
            params.push(format!("page={page}"));
        }
        let mut route = "catalogue".to_owned();
        if !params.is_empty() {
            route.push('?');
            route.push_str(&params.join("&"));
        }
        let doc = document(self.site(), &route)?;
        let mut books = vec![];
        for node in doc.select("a[data-card-slug]")? {
            let key = path(self.site(), &node)?;
            series(&key)?;
            let cover_url = node
                .select_first("img")?
                .and_then(|img| img.attr("src"))
                .and_then(|s| self.site().image(&s).ok());
            books.push(BookItem {
                key,
                title: field(&node, "h3")?,
                author: None,
                cover_url,
            });
        }
        let has_next_page = doc
            .select_first(&format!("a[href*='page={}']", page + 1))?
            .is_some();
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        series(key)?;
        let doc = document(self.site(), key)?;
        let (description, mut genres) = metadata(&doc)?;
        let mut author = None;
        let mut status = None;
        for (term, value) in doc.select("dt")?.iter().zip(doc.select("dd")?) {
            match term.text().trim() {
                "Auteur" => author = Some(value.text()),
                "Statut" => status = Some(value.text()),
                "Type" => genres.insert(0, value.text()),
                _ => {}
            }
        }
        let cover_url = doc
            .select_first("meta[property='og:image']")?
            .and_then(|v| v.attr("content"))
            .and_then(|s| self.site().image(&s).ok());
        Ok(BookDetails {
            key: key.into(),
            title: field(&doc, "h1")?,
            cover_url,
            author,
            status,
            description,
            genres,
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        series(key)?;
        let doc = document(self.site(), key)?;
        let mut chapters = vec![];
        for row in doc.select("a[data-chapter-slug]")? {
            let href = path(self.site(), &row)?;
            let id = href
                .strip_suffix("/1")
                .and_then(|s| s.strip_prefix(key))
                .and_then(|s| s.strip_prefix('/'))
                .filter(|s| slug(s))
                .ok_or(DENIED)?;
            let title = field(&row, "[data-ch-num]")?;
            let number = if title.starts_with("Chapitre") {
                row.attr("data-chapter-slug")
                    .and_then(|s| s.parse::<f32>().ok())
                    .filter(|n| n.is_finite())
            } else {
                None
            };
            chapters.push(ChapterItem {
                key: chapter_key(key, id),
                title,
                number,
                date_upload: None,
            });
        }
        chapters.reverse();
        Ok(chapters)
    }

    fn images(&self, work: &str, chapter: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == chapter) {
            return Err(DENIED.into());
        }
        let (_, id) = chapter.rsplit_once("/chapter/").ok_or(DENIED)?;
        let route = format!("{work}/{id}");
        let mut doc = document(self.site(), &format!("{route}/1"))?;
        let history: Value =
            serde_json::from_str(&field(&doc, "script#reader-history")?).map_err(|_| INVALID)?;
        let count = history["pages"].as_u64().ok_or(INVALID)?;
        if count > 8 {
            return Err(LIMIT.into());
        }
        let mut images = vec![];
        for index in 1..=count {
            if index > 1 {
                doc = document(self.site(), &format!("{route}/{index}"))?;
            }
            let image = doc
                .select_first("img[data-page-img]")?
                .and_then(|n| n.attr("src"))
                .ok_or(INVALID)?;
            images.push(self.site().image(&image)?);
        }
        Ok(images)
    }
}
