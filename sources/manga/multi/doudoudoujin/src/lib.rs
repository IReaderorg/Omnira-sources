//! DouDouDoujin. See NOTICE.
use mihon_illustrated::*;
use mihon_route::{slug, turbo};
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
static SITE: Site = Site {
    id: "org.omnira.multi.doudoudoujin",
    name: "DouDouDoujin",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: false,
    origins: &["https://doudoudoujin.com"],
    description: "DouDouDoujin series and numbered chapter pages.",
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("BL", "bl"),
        ("R18", "r18"),
        ("Shojo", "shojo"),
        ("Shonen", "shonen"),
        ("TL", "tl"),
    ],
};
#[derive(Default)]
struct Provider;
fn fetch(path: &str) -> ResultOf<Value> {
    turbo(&get(&format!("{}/{path}", SITE.base()))?, None)
}
fn series(key: &str) -> ResultOf<Value> {
    let v = fetch(&format!("series/{}.data", slug(key)?))?;
    if v["series"]["slug"] != key {
        return Err(DENIED.into());
    }
    Ok(v)
}
fn item(v: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: slug(v["slug"].as_str().ok_or(INVALID)?)?.into(),
        title: v["title"].as_str().ok_or(INVALID)?.into(),
        author: v["author"].as_str().map(String::from),
        cover_url: v["thumbnailUrl"].as_str().and_then(|s| SITE.image(s).ok()),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![GENRE.definition()]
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
        if let Some(url) = q.strip_prefix("https://doudoudoujin.com/series/") {
            let data = series(url.trim_end_matches('/'))?;
            return Ok(BookPage {
                books: vec![item(&data["series"])?],
                has_next_page: false,
            });
        }
        let mut url = format!("series.data?page={page}");
        if !q.is_empty() {
            url.push_str(&format!("&q={}", enc(q)));
        }
        if listing == "search"
            && let Some(g) = GENRE.selected(fields)?.filter(|s| !s.is_empty())
        {
            url.push_str(&format!("&genre={g}"));
        }
        let v = fetch(&url)?;
        let books = v["series"]["items"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(item)
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: v["page"].as_u64().ok_or(INVALID)?
                < v["totalPages"].as_u64().ok_or(INVALID)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = series(key)?;
        let v = &data["series"];
        let b = item(v)?;
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: b.author,
            cover_url: b.cover_url,
            status: v["status"].as_str().map(String::from),
            description: v["description"].as_str().map(String::from),
            genres: v["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| g["name"].as_str().map(String::from))
                .collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let v = series(key)?;
        let mut out = vec![];
        for row in v["mangas"].as_array().ok_or(INVALID)? {
            let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
            let lang = row["language"].as_str().ok_or(INVALID)?;
            let title = format!("{} [{lang}]", row["title"].as_str().ok_or(INVALID)?);
            out.push(ChapterItem {
                key: chapter_key(key, id),
                title,
                number: row["chapterNumber"].as_f64().map(|v| v as f32),
                date_upload: row["publishDate"].as_str().and_then(time::timestamp),
            });
        }
        out.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let mut v = fetch(&format!("mangas/{id}.data"))?;
        let pages = v["manga"]["pages"].as_array_mut().ok_or(INVALID)?;
        if !pages.iter().all(|v| v["pageNumber"].is_u64()) {
            return Err(INVALID.into());
        }
        pages.sort_by_key(|p| p["pageNumber"].as_u64());
        pages
            .iter()
            .map(|p| SITE.image(p["imageUrl"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
