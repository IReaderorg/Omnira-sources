//! Keiyoushi src/all/airibox, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::simple::encode_query_component as enc;

fn post(key: &str) -> ResultOf<Node> {
    safe_path(key)?;
    if !SITE.nsfw || key.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&get(&format!("{}/{key}/", SITE.base()))?)?;
    if doc.select_first("h1.wp-block-post-title")?.is_none() {
        return Err(INVALID.into());
    }
    Ok(doc)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, listing: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if !SITE.nsfw || page == 0 {
            return Err(DENIED.into());
        }
        let mut path = if page == 1 {
            String::new()
        } else {
            format!("page/{page}/")
        };
        if listing == "search" {
            path.push_str(&format!("?s={}", enc(q)));
        }
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut books = vec![];
        for row in doc.select("li.wp-block-post")? {
            let Some(a) = row.select_first("h2.wp-block-post-title a")? else {
                continue;
            };
            let raw = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            let key = raw.trim_end_matches('/');
            if key.contains('/') {
                return Err(DENIED.into());
            }
            books.push(BookItem {
                key: key.into(),
                title: a.text(),
                author: None,
                cover_url: row
                    .select_first(".wp-block-post-content img")?
                    .and_then(|n| links::absolute(&SITE, &path, &n.attr("src")?).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc
                .select_first("a.wp-block-query-pagination-next")?
                .is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = post(key)?;
        let images = doc.select(".wp-block-post-content img")?;
        Ok(BookDetails {
            key: key.into(),
            title: doc
                .select_first("h1.wp-block-post-title")?
                .ok_or(INVALID)?
                .text(),
            author: None,
            genres: vec![],
            description: Some(format!("{} photos", images.len())),
            cover_url: images
                .first()
                .and_then(|i| links::absolute(&SITE, &format!("{key}/"), &i.attr("src")?).ok()),
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = post(key)?;
        if doc.select_first(".wp-block-post-content img")?.is_none() {
            return Ok(vec![]);
        }
        Ok(vec![ChapterItem {
            key: chapter_key(key, "single"),
            title: "Chapter".into(),
            number: None,
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if chapter_key(key, "single") != part {
            return Err(DENIED.into());
        }
        post(key)?
            .select(".wp-block-post-content img")?
            .iter()
            .map(|n| links::absolute(&SITE, &format!("{key}/"), &n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
