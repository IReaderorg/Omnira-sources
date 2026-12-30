//! LOLUniverse.kt and its DTOs (Keiyoushi 79b9d048914d, Apache-2.0).
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::templates::catalog::Select;
use serde_json::Value;

#[derive(Default)]
pub struct Provider;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("en", "en_us"),
        ("de", "de_de"),
        ("es", "es_es"),
        ("fr", "fr_fr"),
        ("it", "it_it"),
        ("pl", "pl_pl"),
        ("el", "el_gr"),
        ("ro", "ro_ro"),
        ("hu", "hu_hu"),
        ("cs", "cs_cz"),
        ("es-419", "es_mx"),
        ("pt-BR", "pt_br"),
        ("ja", "ja_jp"),
        ("ru", "ru_ru"),
        ("tr", "tr_tr"),
        ("ko", "ko_kr"),
    ],
};

fn locale(work: &str) -> ResultOf<(&'static str, &'static str)> {
    let code = work.split('/').next().ok_or(DENIED)?;
    LANGUAGE
        .options
        .iter()
        .copied()
        .find(|(_, s)| *s == code)
        .ok_or_else(|| DENIED.into())
}

fn fetch(url: &str) -> ResultOf<Value> {
    serde_json::from_str(&get(url)?).map_err(|_| INVALID.into())
}

fn asset(index: &str, raw: &str) -> ResultOf<String> {
    let url = if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with('/') {
        let origin = index.split('/').nth(2).ok_or(INVALID)?;
        format!("https://{origin}{raw}")
    } else if raw.contains(':') {
        raw.to_owned()
    } else {
        safe_path(raw)?;
        format!("{}/{raw}", index.rsplit_once('/').ok_or(INVALID)?.0)
    };
    SITE.image(&url)
}

fn route<'a>(row: &'a Value, code: &str) -> ResultOf<&'a str> {
    let url = row["url"].as_str().ok_or(INVALID)?;
    let path = if let Some((prefix, path)) = url.split_once("/comic/") {
        let prefix = prefix.strip_prefix(SITE.base()).unwrap_or(prefix);
        if !prefix.is_empty() && prefix.strip_prefix('/') != Some(code) {
            return Err(DENIED.into());
        }
        path
    } else {
        url
    }
    .trim_end_matches('/');
    if path.is_empty()
        || path.len() > 180
        || path.split('/').any(|s| {
            s.is_empty()
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
    {
        return Err(INVALID.into());
    }
    Ok(path)
}

fn works(code: &str) -> ResultOf<Vec<BookDetails>> {
    let index = format!("{}/v1/{code}/comics/index.json", SITE.origins[1]);
    let data = fetch(&index)?;
    let mut books = vec![];
    for section in ["series", "one-shots"] {
        for row in data["sections"][section]["data"]
            .as_array()
            .ok_or(INVALID)?
        {
            let Some(title) = row["title"].as_str() else {
                continue;
            };
            let path = route(row, code)?;
            let genres = if let Some(subtitle) = row["subtitle"].as_str() {
                vec![subtitle.into()]
            } else {
                row["featured-champions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v["name"].as_str().map(String::from))
                    .collect()
            };
            books.push(BookDetails {
                key: format!("{code}/{path}"),
                title: title.into(),
                author: None,
                status: None,
                genres,
                cover_url: row["background"]["uri"]
                    .as_str()
                    .and_then(|s| asset(&index, s).ok()),
                description: row["description"]
                    .as_str()
                    .map(|s| s.replace("<p>", "").replace("</p>", "\n")),
            });
        }
    }
    Ok(books)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, work: &'a str) -> &'a str {
        locale(work).map(|p| p.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition()]
    }

    fn browse(&self, _: &str, q: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let code = LANGUAGE.selected(filters)?.unwrap_or("en_us");
            let q = q.to_lowercase();
            for row in works(code)? {
                if row.title.to_lowercase().contains(&q)
                    || row.genres.iter().any(|g| g.to_lowercase().contains(&q))
                {
                    books.push(BookItem {
                        key: row.key,
                        title: row.title,
                        cover_url: row.cover_url,
                        author: None,
                    });
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (_, code) = locale(key)?;
        works(code)?
            .into_iter()
            .find(|v| v.key == key)
            .ok_or_else(|| DENIED.into())
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        let (code, series) = key.split_once('/').ok_or(DENIED)?;
        if series.contains('/') {
            return Ok(vec![ChapterItem {
                key: chapter_key(key, series),
                title: "One Shot".into(),
                number: Some(0.0),
                date_upload: None,
            }]);
        }
        let data = fetch(&format!(
            "{}/v1/{code}/comics/{series}/index.json",
            SITE.origins[1]
        ))?;
        let mut chapters = vec![];
        for row in data["issues"].as_array().ok_or(INVALID)? {
            let path = route(row, code)?;
            if !path.starts_with(&format!("{series}/")) {
                return Err(DENIED.into());
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, path),
                title: row["title"].as_str().ok_or(INVALID)?.into(),
                number: row["index"]
                    .as_f64()
                    .map(|n| n as f32)
                    .filter(|n| n.is_finite()),
                date_upload: None,
            });
        }
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        read_pages(work, key)
    }

    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(read_pages(work, &chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn read_pages(work: &str, key: &str) -> ResultOf<Vec<String>> {
    let (_, code) = locale(work)?;
    let path = key.split_once("/chapter/").ok_or(DENIED)?.1;
    let index = format!("{}/comics/{code}/{path}/index.json", SITE.origins[2]);
    let row = fetch(&index)?;
    let mut images = vec![];
    for spread in row["desktop-pages"].as_array().ok_or(INVALID)? {
        for image in spread.as_array().ok_or(INVALID)? {
            images.push(asset(&index, image["uri"].as_str().ok_or(INVALID)?)?);
        }
    }
    Ok(images)
}
