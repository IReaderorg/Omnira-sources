//! Keiyoushi src/all/karhscans, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("العربية", "ar"), ("English", "en")],
};

fn api(route: &str) -> ResultOf<Value> {
    let data = get(&format!("{}/api/{route}", SITE.base()))?;
    serde_json::from_str(&data).map_err(|_| INVALID.into())
}

fn id(value: &str) -> ResultOf<&str> {
    if value.is_empty()
        || value.len() > 100
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}

fn parse(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, series) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(lang, "ar" | "en") {
        return Err(DENIED.into());
    }
    Ok((lang, id(series)?))
}

fn item(lang: &str, row: &Value, latest: bool) -> ResultOf<BookItem> {
    let (key, title, image) = if latest {
        ("mangaId", "mangaTitle", "mangaCover")
    } else {
        ("id", "title", "coverImage")
    };
    let series = id(row[key].as_str().ok_or(INVALID)?)?;
    Ok(BookItem {
        key: format!("{lang}/{series}"),
        title: row[title].as_str().ok_or(INVALID)?.into(),
        author: None,
        cover_url: row[image].as_str().and_then(|s| SITE.image(s).ok()),
    })
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition()]
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        parse(key).map(|v| v.0).unwrap_or(SITE.lang)
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANG.selected(fields)?.unwrap_or("ar");
        if listing == "search" && q.contains("://") {
            if page > 1 {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            let path = q
                .strip_prefix(SITE.base())
                .and_then(|v| v.strip_prefix('/'))
                .ok_or(DENIED)?
                .trim_end_matches('/');
            safe_path(path)?;
            if path.contains('?') {
                return Err(DENIED.into());
            }
            let components = path.split('/').collect::<Vec<_>>();
            let name = match components.as_slice() {
                [language, name] if *language == lang => id(name)?,
                [language, name, number]
                    if *language == lang
                        && !number.is_empty()
                        && number.bytes().all(|b| b.is_ascii_digit() || b == b'.') =>
                {
                    id(name)?
                }
                _ => return Err(DENIED.into()),
            };
            let page = get(&format!("{}/{lang}/{name}", SITE.base()))?;
            let section = omnira_source_sdk::host::html::Node::parse(&page)?
                .select_first("#mangaChaptersSection")?
                .ok_or(INVALID)?;
            let raw = section.attr("data-manga-id").ok_or(INVALID)?;
            let details = self.details(&format!("{lang}/{}", id(&raw)?))?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: details.key,
                    title: details.title,
                    cover_url: details.cover_url,
                    author: details.author,
                }],
                has_next_page: false,
            });
        }
        let latest = listing == "latest";
        let route = if latest {
            format!("chapters?page={page}&limit=100")
        } else {
            format!(
                "manga?contentLocale={lang}&search={}&page={page}&limit=100",
                enc(q)
            )
        };
        let result = api(&route)?;
        let mut books = vec![];
        let mut seen = std::collections::HashSet::new();
        for row in result["data"].as_array().ok_or(INVALID)? {
            if (latest && row["mangaContentLocale"] != lang)
                || (!latest && row.get("contentLocale").is_some_and(|v| v != lang))
            {
                continue;
            }
            let book = item(lang, row, latest)?;
            if seen.insert(book.key.clone()) {
                books.push(book);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: !latest && result["pagination"]["hasNext"] == true,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, series) = parse(key)?;
        let data = api(&format!("manga/{series}"))?;
        let row = &data["data"];
        let book = item(lang, row, false)?;
        if book.key != key || row.get("contentLocale").is_some_and(|v| v != lang) {
            return Err(DENIED.into());
        }
        let field = if lang == "ar" { "name" } else { "nameEn" };
        Ok(BookDetails {
            key: key.into(),
            title: book.title,
            cover_url: book.cover_url,
            author: None,
            genres: row["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v[field].as_str().map(String::from))
                .collect(),
            description: row["description"].as_str().map(String::from),
            status: row["releaseStatus"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (lang, series) = parse(key)?;
        let label = if lang == "ar" {
            "الفصل"
        } else {
            "Chapter"
        };
        let mut chapters = vec![];
        let mut seen = std::collections::HashSet::new();
        for page in 1..=8 {
            let result = api(&format!(
                "manga/{series}/chapters?sort=newest&page={page}&limit=100"
            ))?;
            for row in result["data"].as_array().ok_or(INVALID)? {
                if row.get("mangaContentLocale").is_some_and(|v| v != lang)
                    || row.get("mangaId").is_some_and(|v| v != series)
                {
                    continue;
                }
                let chapter = id(row["id"].as_str().ok_or(INVALID)?)?;
                if !seen.insert(chapter.to_string()) {
                    return Err(INVALID.into());
                }
                let number = row["chapterNumber"].as_f64().ok_or(INVALID)?;
                let mut title = format!("{label} {number}");
                if let Some(t) = row["title"].as_str().filter(|s| !s.is_empty()) {
                    title.push_str(&format!(": {t}"));
                }
                chapters.push(ChapterItem {
                    key: chapter_key(key, chapter),
                    title,
                    number: Some(number as f32),
                    date_upload: None,
                });
            }
            if !result["pagination"]["hasNext"].as_bool().ok_or(INVALID)? {
                chapters.reverse();
                return Ok(chapters);
            }
        }
        Err(LIMIT.into())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        pages(part)
    }

    fn listed_pages(
        &self,
        _key: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(pages(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

// The legacy reader checks membership above. Illustrated resolution already
// has an exact chapter from the current index, including its access checks.
fn pages(part: &str) -> ResultOf<Vec<String>> {
    let chapter = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let result = api(&format!("chapters/{chapter}/pages"))?;
    result["data"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|row| SITE.image(row["imageUrl"].as_str().ok_or(INVALID)?))
        .collect()
}
