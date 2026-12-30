//! ComicsTracker.kt and Dto.kt. Only follow the folder returned by this edition.
use super::SITE;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as encode};
use serde_json::Value;

#[derive(Default)]
pub struct Provider {
    folder: std::cell::RefCell<Option<(String, String)>>,
}

fn valid_id(id: &str) -> ResultOf<&str> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

fn cover(id: &str) -> String {
    format!("{}/api/image-proxy/french-editions/{id}?w=800", SITE.base())
}

fn model(path: &str, field: &str) -> ResultOf<Value> {
    let doc = Node::parse(&get(&format!("{}{path}", SITE.base()))?)?;
    Models::document(&doc)?.select(|v| v.get(field).is_some())
}

fn edition(key: &str) -> ResultOf<Value> {
    let id = valid_id(key.strip_prefix("comics/").ok_or(DENIED)?)?;
    let data = model(&format!("/{key}"), "edition")?;
    if data["edition"]["id"].as_str() != Some(id) {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn folder(key: &str) -> ResultOf<String> {
    let data = edition(key)?;
    let folder = data["edition"]["link"].as_str().ok_or(INVALID)?;
    if folder.trim_end_matches('/').is_empty()
        || folder.starts_with('/')
        || folder.contains(['?', '#', '\\', '%'])
        || folder.chars().any(char::is_control)
        || folder.split('/').any(|p| matches!(p, "." | ".."))
    {
        return Err(DENIED.into());
    }
    Ok(folder.to_owned())
}

// Never derive or cache the provider's signed query. Require a fresh list on every open.
fn pages(folder: &str) -> ResultOf<Vec<String>> {
    let url = format!(
        "{}/api/r2-proxy/list?prefix64={}",
        SITE.base(),
        URL_SAFE_NO_PAD.encode(folder)
    );
    let list = response(&url)?;
    let query = list
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("x-pages-query"))
        .map(|(_, value)| value.as_str())
        .ok_or(DENIED)?;
    let files: Vec<String> = serde_json::from_str(&list.body).map_err(|_| INVALID)?;
    page_urls(folder, query, &files)
}

fn page_urls(folder: &str, query: &str, files: &[String]) -> ResultOf<Vec<String>> {
    let mut scope = None;
    let mut expiry = None;
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').ok_or(DENIED)?;
        if value.is_empty() {
            return Err(DENIED.into());
        }
        match name {
            "p" if scope.replace(value).is_some() => return Err(DENIED.into()),
            "e" if expiry.replace(value).is_some() => return Err(DENIED.into()),
            _ => {}
        }
    }
    let scope = scope.ok_or(DENIED)?;
    if (scope != folder && scope != encode(folder))
        || expiry
            .and_then(|e| e.parse::<u64>().ok())
            .is_none_or(|e| e == 0)
        || query.contains(['#', '?', '\\'])
        || query.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(DENIED.into());
    }
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    let mut pages = Vec::new();
    for file in files {
        if !file.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp"
            )
        }) {
            continue;
        }
        if !file.starts_with(&prefix)
            || file.contains(['\\', '%'])
            || file.chars().any(char::is_control)
            || file.split('/').any(|p| matches!(p, "" | "." | ".."))
        {
            return Err(DENIED.into());
        }
        let path = file.split('/').map(encode).collect::<Vec<_>>().join("/");
        pages.push(SITE.image(&format!("{}/{path}?{query}", SITE.origins[1]))?);
    }
    if pages.is_empty() {
        return Err(INVALID.into());
    }
    Ok(pages)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        _: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let index = page.checked_sub(1).ok_or(INVALID)?;
        let (data, field, has_next_page) = if listing == "search" && !query.is_empty() {
            let url = format!(
                "{}/api/search?q={}&scope=vf&page={index}&limit=60",
                SITE.base(),
                encode(query)
            );
            let data: Value = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
            let next = data["has_more"].as_bool().ok_or(INVALID)?;
            (data, "items", next)
        } else if index > 0 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        } else if listing == "popular" {
            (model("/", "topEngagement")?, "topEngagement", false)
        } else {
            (model("/recent", "editions")?, "editions", false)
        };
        let mut books = Vec::new();
        for row in data[field].as_array().ok_or(INVALID)? {
            let id = valid_id(row["id"].as_str().ok_or(INVALID)?)?;
            books.push(BookItem {
                key: format!("comics/{id}"),
                title: row["french_title"].as_str().ok_or(INVALID)?.into(),
                author: None,
                cover_url: Some(cover(id)),
            });
        }
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = edition(key)?;
        let row = &data["edition"];
        let genres = data["breadcrumbs"][0][0]["label"]
            .as_str()
            .and_then(|v| v.split(" · ").next())
            .map(String::from)
            .into_iter()
            .collect();
        let mut desc = row["labels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect::<Vec<_>>();
        for (field, label) in [("isbn", "ISBN"), ("release_date", "Sortie")] {
            if let Some(v) = row[field].as_str() {
                desc.push(format!("{label} {v}"));
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: row["french_title"].as_str().ok_or(INVALID)?.into(),
            author: None,
            status: Some("Completed".into()),
            description: (!desc.is_empty()).then(|| desc.join("\n")),
            genres,
            cover_url: Some(cover(row["id"].as_str().ok_or(INVALID)?)),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let folder = folder(key)?;
        self.folder.replace(Some((key.into(), folder)));
        Ok(vec![ChapterItem {
            key: chapter_key(key, "edition"),
            title: "Édition".into(),
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if key != chapter_key(work, "edition") {
            return Err(DENIED.into());
        }
        pages(&folder(work)?)
    }
    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let (key, folder) = self.folder.take().ok_or(DENIED)?;
        if key != work || chapter.key != chapter_key(work, "edition") {
            return Err(DENIED.into());
        }
        Ok(pages(&folder)?.into_iter().map(|s| (s, None)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keep_order_and_folder() -> ResultOf<()> {
        let q = "p=abc%2F&e=4102444800&s=synthetic";
        let urls = page_urls(
            "abc/",
            q,
            &[
                "abc/2.jpg".into(),
                "abc/note.txt".into(),
                "abc/1 A.webp".into(),
            ],
        )?;
        assert_eq!(
            urls,
            [
                format!("{}/abc/2.jpg?{q}", SITE.origins[1]),
                format!("{}/abc/1%20A.webp?{q}", SITE.origins[1])
            ]
        );
        for bad in ["abc2/file.jpg", "abc/../file.jpg", "abc/%2e%2e/file.png"] {
            assert!(page_urls("abc/", q, &[bad.into()]).is_err());
        }
        assert!(page_urls("other/", q, &["other/test.webp".into()]).is_err());
        Ok(())
    }
}
