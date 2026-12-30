//! Hyakuro public Strapi reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.hyakuro",
    name: "Hyakuro Translations",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    origins: &["https://hyakuro.net"],
    nsfw: true,
    latest: true,
    description: "Hyakuro translated works and one-shots.",
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "Ongoing"),
        ("Completed", "Completed"),
        ("Dropped", "Dropped"),
        ("Oneshot", "Oneshot"),
    ],
};
const CATEGORIES: &[&str] = &[
    "Action",
    "Adventure",
    "Comedy",
    "Doujinshi",
    "Drama",
    "Fantasy",
    "Gender Bender",
    "Harem",
    "Historical",
    "Horror",
    "Josei",
    "Martial Arts",
    "Mecha",
    "Mystery",
    "Psychological",
    "Romance",
    "School Life",
    "Sci-fi",
    "Seinen",
    "Shoujo",
    "Shoujo Ai",
    "Shounen",
    "Shounen Ai",
    "Slice of Life",
    "Sports",
    "Supernatural",
    "Tragedy",
    "Webtoon",
    "Yaoi",
    "Yuri",
];
#[derive(Default)]
struct Provider;
fn api(args: &str) -> ResultOf<Value> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    let raw = get(&format!("{}/backend/api/mangas?{args}", SITE.base()))?;
    serde_json::from_str(&raw).map_err(|_| INVALID.into())
}
fn allowed(row: &Value) -> bool {
    row["Categories"].as_array().is_some_and(|v| {
        v.iter()
            .all(|x| x.as_str().is_some_and(|s| CATEGORIES.contains(&s)))
    })
}
fn work(key: &str, art: bool) -> ResultOf<Value> {
    safe_path(key)?;
    if key.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    let populate = if art {
        "populate%5BChapters%5D%5Bpopulate%5D=*"
    } else {
        "populate=Cover%2CChapters"
    };
    let mut data = api(&format!(
        "filters%5Bslug%5D%5B%24eq%5D={}&{populate}",
        enc(key)
    ))?;
    let row = data["data"]
        .as_array_mut()
        .ok_or(INVALID)?
        .iter_mut()
        .find(|v| v["attributes"]["slug"] == key)
        .ok_or(DENIED)?;
    if !allowed(&row["attributes"]) {
        return Err(DENIED.into());
    }
    Ok(row["attributes"].take())
}
fn media(path: &str) -> ResultOf<String> {
    if !path.starts_with('/') || path.starts_with("//") {
        return Err(DENIED.into());
    }
    SITE.image(&format!("/backend{path}"))
}
fn item(row: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: row["slug"].as_str().ok_or(INVALID)?.into(),
        title: row["Title"].as_str().ok_or(INVALID)?.into(),
        author: row["Author"].as_str().map(String::from),
        cover_url: row["Cover"]["data"]["attributes"]["url"]
            .as_str()
            .and_then(|s| media(s).ok()),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut f = vec![STATUS.definition()];
        for name in CATEGORIES {
            f.push(FilterDef::Toggle {
                id: format!("category-{}", name.to_ascii_lowercase().replace(' ', "-")),
                label: (*name).into(),
                default: false,
            });
        }
        f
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
        let page = format!("pagination%5Bpage%5D={page}");
        let mut args = match listing {
            "popular" => format!("populate=Cover%2CChapters&sort=Title%3Aasc&{page}"),
            "latest" => format!("populate=Cover%2CChapters&sort=updatedAt%3Adesc&{page}"),
            _ => format!("{page}&populate=Cover%2CChapters&sort=updatedAt%3Adesc"),
        };
        if listing == "search" {
            if !q.is_empty() {
                args.push_str(&format!("&filters%5BTitle%5D%5B%24containsi%5D={}", enc(q)));
            }
            match STATUS.selected(fields)?.unwrap_or("") {
                "Oneshot" => args.push_str("&filters%5BOneshot%5D%5B%24eq%5D=true"),
                "" => {}
                s => args.push_str(&format!("&filters%5BStatus%5D%5B%24eq%5D={s}")),
            }
            let mut index = 0;
            for category in CATEGORIES {
                let id = format!(
                    "category-{}",
                    category.to_ascii_lowercase().replace(' ', "-")
                );
                if fields.iter().any(|f| f.id == id && f.value == "true") {
                    index += 1;
                    let field = enc(&format!("filters[$and][{index}][Categories][$containsi]"));
                    args.push_str(&format!("&{field}={}", enc(category)));
                }
            }
        }
        let response = api(&args)?;
        let meta = &response["meta"]["pagination"];
        let has_next_page =
            meta["page"].as_u64().ok_or(INVALID)? < meta["pageCount"].as_u64().ok_or(INVALID)?;
        let books = response["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| &v["attributes"])
            .filter(|row| allowed(row))
            .map(item)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = work(key, false)?;
        let book = item(&row)?;
        let mut genres: Vec<_> = row["Categories"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
        for flag in ["Longstrip", "Oneshot"] {
            if row[flag] == true {
                genres.push(flag.into());
            }
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            author: book.author,
            genres,
            status: row["Status"].as_str().map(String::from),
            description: row["Synopsis"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = work(key, false)?;
        let mut parts = vec![];
        for c in row["Chapters"].as_array().ok_or(INVALID)? {
            let id = c["id"].as_u64().ok_or(INVALID)?;
            let n = c["Chapter"].as_f64().ok_or(INVALID)?;
            let mut title = if row["Oneshot"] == true {
                "Oneshot".into()
            } else {
                format!("Chapter {n}")
            };
            if let Some(t) = c["Title"].as_str() {
                title.push_str(&format!(" - {t}"));
            }
            let date_upload = c["TranslatedOn"]
                .as_str()
                .or_else(|| row["publishedAt"].as_str())
                .and_then(|s| {
                    if s.len() == 10 {
                        time::timestamp(&format!("{s}T00:00:00Z"))
                    } else {
                        time::timestamp(s)
                    }
                });
            parts.push(ChapterItem {
                key: chapter_key(key, &id.to_string()),
                title,
                number: Some(n as f32),
                date_upload,
            });
        }
        parts.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(parts)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let row = work(key, true)?;
        let id = part
            .strip_prefix(&chapter_key(key, ""))
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or(DENIED)?;
        let chapter = row["Chapters"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|c| c["id"] == id)
            .ok_or(DENIED)?;
        let mut urls = chapter["Pages"]["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| media(p["attributes"]["url"].as_str().ok_or(INVALID)?))
            .collect::<ResultOf<Vec<_>>>()?;
        urls.sort();
        Ok(urls)
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
