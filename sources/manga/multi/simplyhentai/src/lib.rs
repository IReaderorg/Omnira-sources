//! Simply Hentai v3. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.simplyhentai",
    name: "Simply Hentai",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &[
        "https://www.simply-hentai.com",
        "https://api.simply-hentai.com",
    ],
    description: "Simply Hentai v3 language listings and album pages.",
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Japanese", "ja"),
        ("Chinese", "zh"),
        ("Korean", "ko"),
        ("Spanish", "es"),
        ("Russian", "ru"),
        ("French", "fr"),
        ("German", "de"),
        ("Italian", "it"),
        ("Polish", "pl"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Sort by",
    options: &[
        ("Relevance", ""),
        ("Upload Date", "upload-date"),
        ("Popularity", "popularity"),
    ],
};
const FILTERS: &[(&str, &str)] = &[
    ("series_title", "Series"),
    ("tags", "Tags"),
    ("artists", "Artists"),
    ("translators", "Translators"),
    ("characters", "Characters"),
    ("blacklist", "Blacklist"),
];
fn api(path: &str) -> ResultOf<Value> {
    let api = Site {
        origins: &SITE.origins[1..],
        ..SITE
    };
    serde_json::from_str(&ajax(&api, &format!("/v3/{path}"))?).map_err(|_| INVALID.into())
}
fn split(key: &str) -> ResultOf<(&str, &str, &str)> {
    safe_path(key)?;
    let mut fields = key.split('/');
    let lang = fields.next().ok_or(DENIED)?;
    let series = fields.next().ok_or(DENIED)?;
    let slug = fields.next().ok_or(DENIED)?;
    if !LANG.options.iter().any(|v| v.1 == lang)
        || series.is_empty()
        || slug.is_empty()
        || key.contains(['?', ':'])
        || fields.next().is_some()
    {
        return Err(DENIED.into());
    }
    Ok((lang, series, slug))
}
fn album(key: &str) -> ResultOf<Value> {
    let (_, series, slug) = split(key)?;
    let mut data = api(&format!("manga/{slug}"))?;
    let item = data["data"].take();
    if item["series"]["slug"] != series || item["slug"] != slug {
        return Err(DENIED.into());
    }
    Ok(item)
}
fn item(lang: &str, v: &Value) -> ResultOf<BookItem> {
    let key = format!(
        "{lang}/{}/{}",
        v["series"]["slug"].as_str().ok_or(INVALID)?,
        v["slug"].as_str().ok_or(INVALID)?
    );
    split(&key)?;
    Ok(BookItem {
        key,
        title: v["title"].as_str().ok_or(INVALID)?.into(),
        author: None,
        cover_url: v["preview"]["sizes"]["thumb"]
            .as_str()
            .and_then(|v| SITE.image(v).ok()),
    })
}
fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["title"].as_str().map(String::from))
        .collect()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut filters = vec![LANG.definition(), ORDER.definition()];
        filters.extend(FILTERS.iter().map(|&(id, label)| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        }));
        filters
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let lang = LANG.selected(f)?.unwrap_or("en");
        let name = LANG.options.iter().find(|v| v.1 == lang).ok_or(INVALID)?.0;
        for prefix in [
            "https://www.simply-hentai.com/",
            "https://simply-hentai.com/",
            "https://doujin.sexy/",
            "https://www.doujin.sexy/",
        ] {
            if let Some(path) = q.strip_prefix(prefix) {
                let key = format!(
                    "{lang}/{}",
                    path.split('/').take(2).collect::<Vec<_>>().join("/")
                );
                return Ok(BookPage {
                    books: vec![item(lang, &album(&key)?)?],
                    has_next_page: false,
                });
            }
        }
        let search = list == "search";
        let path = if search {
            let blacklist = f
                .iter()
                .find(|v| v.id == "blacklist")
                .map_or("", |v| v.value.as_str());
            let mut p = format!(
                "search/complex?query={}&page={page}&blacklist={}&filter%5Blanguage%5D%5B0%5D={name}&sort={}",
                enc(q),
                enc(blacklist),
                ORDER.selected(f)?.unwrap_or("")
            );
            for &(k, _) in FILTERS.iter().filter(|v| v.0 != "blacklist") {
                let Some(raw) = f.iter().find(|v| v.id == k) else {
                    continue;
                };
                let parts = if k == "series_title" {
                    vec![raw.value.as_str()]
                } else {
                    raw.value.split(',').collect()
                };
                for (i, s) in parts
                    .into_iter()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .enumerate()
                {
                    p.push_str(&format!("&filter%5B{k}%5D%5B{i}%5D={}", enc(s)));
                }
            }
            p
        } else {
            format!(
                "tag/{}?type=language&page={page}{}",
                name.to_lowercase(),
                if list == "latest" { "&sort=newest" } else { "" }
            )
        };
        let data = api(&path)?;
        let rows = if search {
            &data["data"]
        } else {
            &data["data"]["albums"]
        };
        let books = rows
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| item(lang, if search { &v["object"] } else { v }))
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            books,
            has_next_page: !data["pagination"]["next"].is_null(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let v = album(key)?;
        let b = item(self.language(key), &v)?;
        let authors = names(&v["artists"]);
        let mut lines = vec![];
        if let Some(s) = v["description"].as_str() {
            lines.push(s.into());
        }
        if let Some(s) = v["series"]["title"].as_str() {
            lines.push(format!("Series: {s}"));
        }
        for field in ["characters", "translators"] {
            let values = names(&v[field]);
            if !values.is_empty() {
                lines.push(format!("{field}: {}", values.join(", ")));
            }
        }
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            cover_url: b.cover_url,
            genres: names(&v["tags"]),
            status: None,
            description: (!lines.is_empty()).then(|| lines.join("\n\n")),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let v = album(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "all-pages"),
            title: "Chapter".into(),
            number: None,
            date_upload: v["created_at"].as_str().and_then(time::timestamp),
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "all-pages") {
            return Err(DENIED.into());
        }
        let (_, _, slug) = split(key)?;
        album(key)?;
        let pages = api(&format!("manga/{slug}/pages"))?;
        let mut out = std::collections::BTreeMap::new();
        for p in pages["data"]["pages"].as_array().ok_or(INVALID)? {
            let n = p["page_num"].as_u64().ok_or(INVALID)?;
            let url = SITE.image(p["sizes"]["full"].as_str().ok_or(INVALID)?)?;
            if out.insert(n, url).is_some() {
                return Err(INVALID.into());
            }
        }
        Ok(out.into_values().collect())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
