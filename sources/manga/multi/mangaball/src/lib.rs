//! Manga Ball localized reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
mod filters;
use filters::{LANG, aliases};

static SITE: Site = Site {
    id: "org.omnira.multi.mangaball",
    name: "Manga Ball",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &[
        "https://mangaball.net",
        "https://bulbasaur.poke-black-and-white.net",
    ],
    description: "Manga Ball search, translations and public chapter pages.",
};
#[derive(Default)]
struct Provider;
fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn identity(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    if !LANG.options.iter().any(|v| v.1 == lang) {
        return Err(DENIED.into());
    }
    Ok((lang, slug(id)?))
}
fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}
fn api(path: &str) -> ResultOf<Value> {
    json(&get(&format!("{}/api/v1/{path}", SITE.base()))?)
}
fn detail(id: &str) -> ResultOf<Value> {
    let mut data = api(&format!("title/detail/{}", slug(id)?))?;
    let row = data["data"].take();
    if row["slug"] != id && row["id"] != id {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn chapter(id: &str) -> ResultOf<Value> {
    let mut data = api(&format!("chapter-detail?chapter_id={}", enc(slug(id)?)))?;
    Ok(data["data"]["chapter"].take())
}
fn item(lang: &str, row: &Value) -> ResultOf<BookItem> {
    let image = &row["image"];
    let cover_url = image["cover"]["path"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|p| {
            let p = p.replace('\\', "/");
            if p.starts_with("http") {
                SITE.image(&p).ok()
            } else {
                SITE.image(&format!(
                    "{}/covers/{}",
                    SITE.origins[1],
                    p.trim_start_matches('/')
                ))
                .ok()
            }
        })
        .or_else(|| {
            [
                "file",
                "cdn_mangadex",
                "cdn_mangaupdate",
                "cdn_mangaupdates",
            ]
            .iter()
            .find_map(|k| SITE.image(image[*k].as_str()?).ok())
        });
    let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
    let author = names(&row["author"]).join(", ");
    Ok(BookItem {
        key: format!("{lang}/{id}"),
        title: row["name"].as_str().ok_or(INVALID)?.into(),
        cover_url,
        author: (!author.is_empty()).then_some(author),
    })
}
fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(String::from))
        .collect()
}
fn index(key: &str) -> ResultOf<(String, Vec<ChapterItem>)> {
    let (lang, slug_id) = identity(key)?;
    let d = detail(slug_id)?;
    let title_id = slug(d["id"].as_str().ok_or(INVALID)?)?;
    let body = serde_json::json!({"title_id":title_id}).to_string();
    let data = json(&json_lookup(
        &SITE,
        "/api/v1/chapter/chapter-listing-by-title-id",
        &body,
    )?)?;
    let mut out = vec![];
    for row in data["data"].as_array().ok_or(INVALID)? {
        if !aliases(lang).split(',').any(|s| row["lang"] == s) {
            continue;
        }
        let id = slug(row["id"].as_str().ok_or(INVALID)?)?;
        let number = row["number"].as_f64();
        let mut title = String::new();
        if let Some(v) = row["volume"].as_f64().filter(|n| *n > 0.) {
            title.push_str(&format!("Vol. {v} "));
        }
        let name = row["name"].as_str().unwrap_or("").trim();
        if let Some(n) = number
            && !name.contains(&n.to_string())
        {
            title.push_str(&format!("Ch. {n} "));
        }
        title.push_str(name);
        if title.trim().is_empty() {
            title.push_str("Chapter");
        }
        if let Some(group) = row["group"]["name"].as_str().filter(|s| !s.is_empty()) {
            title.push_str(&format!(" [{group}]"));
        }
        let date_upload = row["created_at"]
            .as_str()
            .and_then(|s| time::timestamp(s).or_else(|| time::timestamp(&format!("{s}Z"))));
        out.push(ChapterItem {
            key: chapter_key(key, id),
            title: title.trim().into(),
            number: number.map(|v| v as f32),
            date_upload,
        });
    }
    out.reverse();
    Ok((title_id.into(), out))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        identity(key).map(|v| v.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        filters::filters()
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
        if let Some(p) = q
            .strip_prefix("https://mangaball.net/")
            .or_else(|| q.strip_prefix("https://mangaball.com/"))
        {
            let (kind, id) = p.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
            let row = match kind {
                "title-detail" => detail(id)?,
                "chapter-detail" => detail(chapter(id)?["title_id"].as_str().ok_or(DENIED)?)?,
                _ => return Err(DENIED.into()),
            };
            books.push(item(lang, &row)?);
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let data = api(&filters::query(lang, listing, page, q, fields)?)?;
        for row in data["data"].as_array().ok_or(INVALID)? {
            if row["slug"].is_string() && row["name"].is_string() {
                books.push(item(lang, row)?);
            }
        }
        let pages = &data["pagination"];
        let has_next_page = pages["page"].as_u64().ok_or(INVALID)?
            < pages["total_pages"].as_u64().ok_or(INVALID)?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, id) = identity(key)?;
        let row = detail(id)?;
        let b = item(lang, &row)?;
        let description = row["description"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n\n");
        Ok(BookDetails {
            key: key.into(),
            title: b.title,
            author: b.author,
            cover_url: b.cover_url,
            description: Some(description),
            genres: names(&row["tags"]),
            status: row["status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.1)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (title, chapters) = index(key)?;
        if !chapters.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let row = chapter(part.split_once("/chapter/").ok_or(DENIED)?.1)?;
        if row["title_id"].as_str().is_some_and(|t| t != title) {
            return Err(DENIED.into());
        }
        row["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| {
                let url = SITE.image(v.as_str().ok_or(INVALID)?)?;
                if !url.starts_with(&format!("{}/", SITE.base())) {
                    return Err(DENIED.into());
                }
                Ok(url)
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
