//! Pornhwa18. See NOTICE.
use mihon_illustrated::*;
use mihon_route::{qwik, slug};
use omnira_source_sdk::simple::encode_query_component as enc;
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.pornhwa18",
    name: "Pornhwa18",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: true,
    latest: true,
    origins: &["https://pornhwa18.com", "https://manhwa18.com"],
    description: "Pornhwa18 series, chapter index and numbered pages.",
};
#[derive(Default)]
struct Provider;
fn fetch(path: &str) -> ResultOf<Value> {
    qwik(&get(&format!("{}/{path}", SITE.base()))?)
}
fn series(key: &str) -> ResultOf<Value> {
    let v = fetch(&format!("comic/{}/q-data.json", slug(key)?))?;
    if v["slug"] != key {
        return Err(DENIED.into());
    }
    Ok(v)
}
fn item(v: &Value) -> ResultOf<BookItem> {
    let cover_url = v["poster"].as_str().and_then(|p| {
        SITE.image(&p.replace("/188.165.221.196/", "/manhwa18.com/"))
            .ok()
    });
    Ok(BookItem {
        key: slug(v["slug"].as_str().ok_or(INVALID)?)?.into(),
        title: v["title"].as_str().ok_or(INVALID)?.into(),
        author: None,
        cover_url,
    })
}
fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let v = series(key)?;
    let mut chapters = vec![];
    for row in v["chapters"].as_array().ok_or(INVALID)?.iter().rev() {
        let n = row["chapter"].as_f64().ok_or(INVALID)?;
        let id = row["id"].as_u64().ok_or(INVALID)?.to_string();
        chapters.push((
            ChapterItem {
                key: chapter_key(key, &id),
                title: format!("Chapter {n}"),
                number: Some(n as f32),
                date_upload: row["created_at"].as_str().and_then(time::timestamp),
            },
            n.to_string(),
        ));
    }
    Ok(chapters)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, listing: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let start = (page.checked_sub(1).ok_or(INVALID)? as usize)
            .checked_mul(18)
            .ok_or(LIMIT)?;
        if let Some(path) = q.strip_prefix("https://pornhwa18.com/comic/") {
            return Ok(BookPage {
                books: vec![item(&series(path.split('/').next().ok_or(INVALID)?)?)?],
                has_next_page: false,
            });
        }
        if matches!(q, "." | "..") {
            return Err(DENIED.into());
        }
        let base = match listing {
            "popular" => "popular/".into(),
            "latest" => String::new(),
            _ => format!("search/{}/", enc(q)),
        };
        let args = if page > 1 {
            format!("?page={page}")
        } else {
            String::new()
        };
        let data = fetch(&format!("{base}q-data.json{args}"))?;
        let rows = data.as_array().ok_or(INVALID)?;
        let books = rows
            .iter()
            .skip(start)
            .take(18)
            .filter(|v| v["slug"].as_str().is_some_and(|v| !v.trim().is_empty()))
            .map(item)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: rows.len().saturating_sub(start) >= 18,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let v = series(key)?;
        let b = item(&v)?;
        let mut genres: Vec<_> = v["type"].as_str().map(String::from).into_iter().collect();
        let mut authors = vec![];
        for row in v["taxonomy_relation"].as_array().into_iter().flatten() {
            let tax = &row["taxonomy"];
            let Some(name) = tax["name"].as_str() else {
                continue;
            };
            match tax["type"].as_str() {
                Some("author") => authors.push(name),
                Some("genre") => genres.push(name.into()),
                _ => {}
            }
        }
        let status = match v["status"].as_str() {
            Some("on-going") => Some("Ongoing"),
            Some("end") => Some("Completed"),
            Some("on-hold") => Some("Hiatus"),
            _ => None,
        };
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            cover_url: b.cover_url,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            status: status.map(String::from),
            genres,
            description: v["synopsis"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, n) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let row = fetch(&format!("comic/{key}/chapter-{n}/q-data.json"))?;
        let series = &row["data"];
        let ch = &series["chapters"][0];
        if series["slug"] != key
            || chapter_key(key, &ch["id"].as_u64().ok_or(INVALID)?.to_string()) != part
        {
            return Err(DENIED.into());
        }
        let mut pages = std::collections::BTreeMap::new();
        for (k, v) in ch["images"].as_object().ok_or(INVALID)? {
            let i = k.parse::<u32>().map_err(|_| INVALID)?;
            if pages
                .insert(i, SITE.image(v["src"].as_str().ok_or(INVALID)?)?)
                .is_some()
            {
                return Err(INVALID.into());
            }
        }
        Ok(pages.into_values().collect())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
