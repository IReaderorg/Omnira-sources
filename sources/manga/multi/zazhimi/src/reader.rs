//! Zazhimi.kt, Filters.kt and Dto.kt. No client impersonation or account state.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::templates::catalog::Select;
use serde_json::Value;
use std::fmt::Write;

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "分类",
    options: &[
        ("女装服饰", "6"),
        ("美妆美发", "8"),
        ("时尚男士", "9"),
        ("娱乐明星", "10"),
        ("手工制作", "127"),
        ("居家生活", "168"),
    ],
};

#[derive(Default)]
pub struct Provider {
    listed: std::cell::RefCell<Option<(String, Vec<String>)>>,
}

fn numeric(value: &str) -> ResultOf<&str> {
    if value.is_empty() || value.len() > 20 || !value.bytes().all(|c| c.is_ascii_digit()) {
        return Err(DENIED.into());
    }
    Ok(value)
}

// The provider matches GBK bytes, not UTF-8. Never substitute an unmatched character.
fn keyword(query: &str) -> ResultOf<String> {
    let q = query.replace('\'', "_");
    let (bytes, _, errors) = encoding_rs::GBK.encode(&q);
    if errors {
        return Err(UNSUPPORTED.into());
    }
    let mut out = String::with_capacity(bytes.len() * 3);
    for byte in bytes.iter() {
        write!(&mut out, "%{byte:02X}").map_err(|_| INVALID)?;
    }
    Ok(out)
}

fn api(path: &str) -> ResultOf<Value> {
    let body = get(&format!("{}/api/{path}", SITE.base()))?;
    serde_json::from_str(&body).map_err(|_| INVALID.into())
}

fn image(raw: &str) -> ResultOf<String> {
    if !raw
        .strip_prefix(SITE.origins[1])
        .is_some_and(|path| path.starts_with('/'))
    {
        return Err(DENIED.into());
    }
    SITE.image(raw)
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let id = numeric(row["magId"].as_str().ok_or(INVALID)?)?;
    let cover_url = row["magCover"]
        .as_str()
        .and_then(|s| image(s).ok())
        .or_else(|| {
            let date = row["magDate"].as_str()?.trim_start_matches('/');
            if date.is_empty() || date.contains(['?', '#']) {
                return None;
            }
            image(&format!("{}/aazzmpic-l/{date}001.jpg", SITE.origins[1])).ok()
        });
    Ok(BookItem {
        key: format!("issue/{id}"),
        title: row["magName"].as_str().ok_or(INVALID)?.into(),
        author: None,
        cover_url,
    })
}

fn issue(key: &str) -> ResultOf<(BookDetails, Vec<String>)> {
    let id = numeric(key.strip_prefix("issue/").ok_or(DENIED)?)?;
    let data = api(&format!("show.php?a={id}"))?;
    let content = data["content"].as_array().ok_or(INVALID)?;
    let first = content.first().ok_or(INVALID)?;
    let title = first["magName"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?;
    let mut images = vec![];
    for page in content {
        if page["magName"].as_str() != Some(title)
            || page.get("magId").is_some_and(|v| v.as_str() != Some(id))
        {
            return Err(DENIED.into());
        }
        images.push(image(page["magPic"].as_str().ok_or(INVALID)?)?);
    }
    let details = BookDetails {
        key: key.into(),
        title: title.into(),
        author: first["typeName"].as_str().map(String::from),
        description: None,
        status: Some("Completed".into()),
        genres: vec![],
        cover_url: images.first().cloned(),
    };
    Ok((details, images))
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            CATEGORY.definition(),
            FilterDef::Text {
                id: "brand".into(),
                label: "品牌编号（可选）".into(),
            },
        ]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let popular = listing == "popular";
        let path = if popular {
            format!("index.php?p={page}&s=20")
        } else if !q.is_empty() {
            format!("search.php?p={page}&s=20&k={}", keyword(q)?)
        } else {
            let category = CATEGORY.selected(filters)?.unwrap_or("6");
            let brand = filters
                .iter()
                .find(|f| f.id == "brand")
                .map_or("", |f| f.value.trim());
            if !brand.is_empty() {
                numeric(brand)?;
            }
            format!("lists.php?p={page}&s=20&c={category}&m={brand}")
        };
        let data = api(&path)?;
        if popular && data["status"] == "100" {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let field = if popular { "new" } else { "magazine" };
        let books = data[field]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(card)
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            has_next_page: !books.is_empty(),
            books,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        Ok(issue(key)?.0)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, images) = issue(key)?;
        let chapter = chapter_key(key, "full");
        self.listed.replace(Some((chapter.clone(), images)));
        Ok(vec![ChapterItem {
            key: chapter,
            title: "全本".into(),
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if chapter_key(work, "full") != key {
            return Err(DENIED.into());
        }
        Ok(issue(work)?.1)
    }
    fn listed_pages(
        &self,
        _: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let (key, urls) = self.listed.take().ok_or(DENIED)?;
        if key != chapter.key {
            return Err(DENIED.into());
        }
        Ok(urls.into_iter().map(|url| (url, None)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_keyword_bytes() -> ResultOf<()> {
        assert_eq!(keyword("中文'")?, "%D6%D0%CE%C4%5F");
        assert!(keyword("🌱").is_err());
        Ok(())
    }
    #[test]
    fn issue_id_stays_a_single_numeric_component() {
        for bad in ["", "1%2f", "1/2", "4&b=5", " 12"] {
            assert!(numeric(bad).is_err());
        }
    }
}
