//! Public ToonSpace API. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.multi.toonspace",
    name: "ToonSpace",
    lang: "multi",
    kind: "manga",
    direction: "vertical",
    origins: &["https://toon.space", "https://master.toonspace.io"],
    nsfw: true,
    latest: true,
    description: "Localized ToonSpace editions and free episodes.",
};
const LANG: Select<'static> = Select {
    id: "locale",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Français", "fr"),
        ("Español", "es"),
        ("Deutsch", "de"),
        ("Italiano", "it"),
        ("Türkçe", "tr"),
        ("Português", "pt"),
        ("日本語", "ja"),
        ("中文", "zh"),
        ("한국어", "ko"),
        ("العربية", "ar"),
        ("Русский", "ru"),
        ("Українська", "uk"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[("Popular", "viewsCount:desc"), ("New", "releasedAt:desc")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[("All", ""), ("Ongoing", "false"), ("Completed", "true")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Romance", "romance"),
        ("Fantasy", "fantasy"),
        ("Action", "action"),
        ("Drama", "drama"),
        ("Thriller", "thriller"),
        ("Sci-Fi", "sci-fi"),
        ("Mystery", "mystery"),
        ("Horror", "horror"),
        ("Supernatural", "supernatural"),
        ("Superhero", "superhero"),
        ("Comedy", "comedy"),
        ("BL (Boys' Love)", "boys-love"),
        ("GL (Girls' Love)", "girls-love"),
    ],
};
#[derive(Default)]
struct Provider;

fn slug(id: &str) -> ResultOf<&str> {
    safe_path(id)?;
    if id.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn identity(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    if !LANG.options.iter().any(|v| v.1 == lang) {
        return Err(DENIED.into());
    }
    Ok((lang, slug(id)?))
}
fn api(path: &str, lang: &str, args: &[(&str, &str)]) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    let mut url = format!("{}/api/{path}?locale={lang}", SITE.origins[1]);
    for (k, v) in args {
        url.push_str(&format!("&{}={}", enc(k), enc(v)));
    }
    serde_json::from_str(&get(&url)?).map_err(|_| INVALID.into())
}
fn next(data: &Value) -> ResultOf<bool> {
    let pagination = &data["meta"]["pagination"];
    Ok(pagination["page"].as_u64().ok_or(INVALID)?
        < pagination["pageCount"].as_u64().ok_or(INVALID)?)
}
fn item(row: &Value, lang: &str) -> ResultOf<BookItem> {
    let key = format!("{lang}/{}", slug(row["urlSlug"].as_str().ok_or(INVALID)?)?);
    Ok(BookItem {
        key,
        title: row["title"].as_str().ok_or(INVALID)?.into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["image"]["url"]
            .as_str()
            .and_then(|v| SITE.image(v).ok()),
    })
}
fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let (lang, id) = identity(key)?;
    let mut parts = vec![];
    for page in 1..=8 {
        let data = api(
            "episodes",
            lang,
            &[
                ("filters[toon][urlSlug][$eq]", id),
                ("filters[index][$gte]", "0"),
                ("fields[0]", "index"),
                ("fields[1]", "title"),
                ("fields[2]", "releasedAt"),
                ("populate[pages][fields][0]", "url"),
                ("populate[toon][fields][0]", "documentId"),
                ("populate[toon][fields][1]", "title"),
                ("sort[0]", "index:desc"),
                ("pagination[page]", &page.to_string()),
                ("pagination[pageSize]", "100"),
            ],
        )?;
        for ep in data["data"].as_array().ok_or(INVALID)? {
            if !ep["pages"].as_array().is_some_and(|pages| {
                !pages.is_empty() && pages.iter().all(|p| p["url"].is_string())
            }) {
                continue;
            }
            let work = slug(ep["toon"]["documentId"].as_str().ok_or(INVALID)?)?;
            let episode = slug(ep["documentId"].as_str().ok_or(INVALID)?)?;
            let n = ep["index"].as_u64().ok_or(INVALID)?;
            let raw = ep["title"].as_str().ok_or(INVALID)?;
            let prefix = format!("{} - ", ep["toon"]["title"].as_str().ok_or(INVALID)?);
            let title = raw.strip_prefix(&prefix).unwrap_or(raw).to_string();
            let date_upload = ep["releasedAt"].as_str().and_then(time::timestamp);
            let chapter = ChapterItem {
                key: chapter_key(key, &format!("{work}/{episode}/{n}")),
                title,
                number: Some(n as f32),
                date_upload,
            };
            parts.push((chapter, episode.to_string()));
        }
        if !next(&data)? {
            parts.reverse();
            return Ok(parts);
        }
    }
    Err(LIMIT.into())
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        identity(key).map(|v| v.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            LANG.definition(),
            SORT.definition(),
            STATUS.definition(),
            GENRE.definition(),
        ]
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
        let lang = LANG.selected(fields)?.unwrap_or("en");
        let mut books = vec![];
        if listing == "latest" {
            if page != 1 {
                return Err(UNSUPPORTED.into());
            }
            let data = api(
                "episodes",
                lang,
                &[
                    ("fields[0]", "index"),
                    ("populate[toon][fields][0]", "title"),
                    ("populate[toon][fields][1]", "urlSlug"),
                    ("populate[toon][populate][image][fields][0]", "url"),
                    ("sort[0]", "releasedAt:desc"),
                    ("pagination[pageSize]", "100"),
                ],
            )?;
            let mut seen = std::collections::BTreeSet::new();
            for entry in data["data"].as_array().ok_or(INVALID)? {
                if entry["toon"].is_null() {
                    continue;
                }
                let book = item(&entry["toon"], lang)?;
                if seen.insert(book.key.clone()) {
                    books.push(book);
                }
            }
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let page = page.to_string();
        let mut params = vec![
            ("fields[0]", "title"),
            ("fields[1]", "urlSlug"),
            ("populate[image][fields][0]", "url"),
            ("pagination[page]", page.as_str()),
            ("pagination[pageSize]", "24"),
        ];
        let mut sort = "viewsCount:desc";
        if listing == "search" {
            if !q.is_empty() {
                params.push(("filters[title][$containsi]", q));
            }
            if let Some(v) = STATUS.selected(fields)?.filter(|v| !v.is_empty()) {
                params.push(("filters[isComplete][$eq]", v));
            }
            if let Some(v) = GENRE.selected(fields)?.filter(|v| !v.is_empty()) {
                params.push(("filters[genres][type][$eq]", v));
            }
            sort = SORT.selected(fields)?.unwrap_or(sort);
        }
        params.push(("sort[0]", sort));
        let result = api("toons", lang, &params)?;
        for row in result["data"].as_array().ok_or(INVALID)? {
            if row["episodesCount"].as_u64() != Some(0) {
                books.push(item(row, lang)?);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: next(&result)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, id) = identity(key)?;
        let data = api(
            "toons",
            lang,
            &[
                ("filters[urlSlug][$eq]", id),
                ("populate[image][fields][0]", "url"),
                ("populate[genres][fields][0]", "type"),
            ],
        )?;
        let row = data["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|v| v["urlSlug"] == id)
            .ok_or(DENIED)?;
        let b = item(row, lang)?;
        let genres = row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["type"].as_str())
            .map(|s| {
                GENRE
                    .options
                    .iter()
                    .find(|o| o.1 == s)
                    .map(|o| o.0)
                    .unwrap_or(s)
                    .to_string()
            })
            .collect();
        let status = row["isComplete"].as_bool().map(|v| {
            if v {
                "Completed".into()
            } else {
                "Ongoing".into()
            }
        });
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: b.author,
            cover_url: b.cover_url,
            genres,
            status,
            description: row["description"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, episode) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let data = api(
            &format!("episodes/{episode}"),
            self.language(key),
            &[("populate[pages][fields][0]", "url")],
        )?;
        data["data"]["pages"]
            .as_array()
            .ok_or(DENIED)?
            .iter()
            .map(|v| SITE.image(v["url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
