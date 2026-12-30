//! Gallery Epic bilingual Next.js galleries. See NOTICE.
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.galleryepic",
    name: "Gallery Epic",
    lang: "multi",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: true,
    origins: &["https://galleryepic.com", "https://static.galleryepic.xyz"],
    description: "Chinese and English cosplay and album galleries.",
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("English", "en"), ("中文", "zh")],
};
const CONTENT: Select<'static> = Select {
    id: "content",
    label: "Content",
    options: &[("Cosplay", "cosplay"), ("Album", "album")],
};
fn field<'a>(f: &'a [FilterValue], id: &str) -> Option<&'a str> {
    f.iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .filter(|s| !s.is_empty())
}
fn doc(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&SITE.image(&format!("/{path}"))?)?)
}
fn valid(key: &str) -> bool {
    let mut p = key.split('/');
    matches!(p.next(), Some("zh" | "en"))
        && matches!(p.next(), Some("cosplay" | "album"))
        && p.next().is_some_and(|v| v.parse::<u32>().is_ok())
        && p.next().is_none()
}
fn gallery(key: &str) -> ResultOf<Value> {
    if !valid(key) {
        return Err(DENIED.into());
    }
    Models::document(&doc(key)?)?.select(|v| v.get("images").is_some() && v.get("cover").is_some())
}
fn image(raw: &str) -> ResultOf<String> {
    if raw.is_empty() || raw.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    SITE.image(&format!("https://static.galleryepic.xyz/image/{raw}"))
}
fn localized_name<'a>(v: &'a Value, id: &str, zh: bool) -> Option<&'a str> {
    if zh {
        v[id].as_str()
    } else {
        v.get(format!("{id}English"))?.as_str()
    }
}
fn person(lang: &str, kind: &str, q: &str, page: u32) -> ResultOf<Option<String>> {
    let path = format!("{lang}/{kind}s/1?{kind}Name={}", enc(q));
    let cards = doc(&path)?.select(&format!("a[href^='/{lang}/{kind}/']"))?;
    let mut selected = cards.first();
    for n in &cards {
        if n.select_first("h3")?.is_some_and(|e| e.text() == q) {
            selected = Some(n);
            break;
        }
    }
    let Some(a) = selected else { return Ok(None) };
    let href = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
    Ok(Some(format!(
        "{}/{page}",
        href.rsplit_once('/').ok_or(INVALID)?.0
    )))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            LANG.definition(),
            CONTENT.definition(),
            FilterDef::Text {
                id: "coser".into(),
                label: "Cosplayer".into(),
            },
            FilterDef::Text {
                id: "model".into(),
                label: "Model".into(),
            },
            FilterDef::Text {
                id: "series".into(),
                label: "Series ID".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let lang = LANG.selected(f)?.unwrap_or("en");
        let q = q.trim();
        if let Some(key) = q
            .strip_prefix("https://galleryepic.com/")
            .or_else(|| q.strip_prefix("https://www.galleryepic.com/"))
        {
            let b = self.details(key)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let kind = if list == "search" {
            CONTENT.selected(f)?.unwrap_or("cosplay")
        } else {
            "cosplay"
        };
        let actor = if kind == "album" { "model" } else { "coser" };
        let mut path = format!("{lang}/{kind}s/{page}");
        let mut selector = "a[data-slot='pagination-link']".to_string();
        let mut series = false;
        if let Some(name) = (!q.is_empty()).then_some(q).or_else(|| field(f, actor)) {
            let Some(p) = person(lang, actor, name, page)? else {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            };
            path = p;
        } else if kind == "cosplay"
            && let Some(id) = field(f, "series")
        {
            let id = id.parse::<u32>().map_err(|_| INVALID)?;
            path = format!("{lang}/parody/{id}");
            selector = format!("a[href^='/{path}/']");
            if page > 1 {
                path.push_str(&format!("/{page}"));
            }
            series = true;
        }
        let d = doc(&path)?;
        let mut books = vec![];
        for a in d.select(&format!("a[href^='/{lang}/{kind}/']"))? {
            let key = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            if !valid(&key) {
                continue;
            }
            let img = a.select_first("img")?;
            if img.is_none() && !series {
                continue;
            }
            let title = if series {
                a.text()
            } else {
                let h = if kind == "album" {
                    a.select_first("h3")?.map(|v| v.text())
                } else {
                    None
                };
                h.or_else(|| img.as_ref()?.attr("alt")).ok_or(INVALID)?
            };
            let cover_url = img
                .and_then(|n| n.attr("src"))
                .and_then(|v| links::absolute(&SITE, &path, &v).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        let has_next_page = d
            .select(&selector)?
            .iter()
            .filter_map(|a| a.attr("href"))
            .any(|href| {
                href.rsplit('/')
                    .next()
                    .and_then(|s| s.parse::<u32>().ok())
                    .is_some_and(|n| n > page)
            });
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let v = gallery(key)?;
        let zh = key.starts_with("zh/");
        let mut genres = vec![];
        let (title, author) = if key.contains("/cosplay/") {
            let row = &v["charactersAndCosers"][0];
            let person = localized_name(&row["coser"], "name", zh).ok_or(INVALID)?;
            let c = &row["character"];
            let name = localized_name(c, "character", zh).ok_or(INVALID)?;
            let mut title = format!("{person} – {name} Cosplay");
            if let Some(parody) = localized_name(&c["parody"], "parody", zh) {
                title.push_str(&format!(" ({parody})"));
                genres.push(parody.into());
            }
            genres.push(name.into());
            (title, Some(person.into()))
        } else {
            let names = v["models"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .filter_map(|m| localized_name(&m["model"], "name", zh))
                .filter(|s| *s != "-")
                .collect::<Vec<_>>();
            if let Some(series) = localized_name(&v["serie"], "serie", zh).filter(|s| *s != "-") {
                genres.push(series.into());
            }
            (
                localized_name(&v, "title", zh).ok_or(INVALID)?.to_owned(),
                (!names.is_empty()).then(|| names.join(", ")),
            )
        };
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            genres,
            status: Some("Completed".into()),
            description: None,
            cover_url: Some(image(v["cover"].as_str().ok_or(INVALID)?)?),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let v = gallery(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter".into(),
            number: Some(1.),
            date_upload: v["createdAt"].as_str().and_then(time::timestamp),
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "1") {
            return Err(DENIED.into());
        }
        gallery(key)?["images"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|s| image(s.as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
