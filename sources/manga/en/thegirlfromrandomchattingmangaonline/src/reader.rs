//! Keiyoushi src/en/thegirlfromrandomchattingmangaonline, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::{html::Node, utilities::html_rows};

#[derive(Default)]
pub struct Provider;

const KEY: &str = "the-girl-from-random-chatting";
const NAME: &str = "The Girl from Random Chatting";

fn images_in(html: &str, selector: &str, path: &str) -> ResultOf<Vec<String>> {
    // Read noscript text before fragment serialization escapes its fallback markup.
    let fields = [("img", "src"), ("", "")];
    let mut urls = Vec::new();
    for row in html_rows(html, selector, &fields, 512)? {
        let [src, fallback] = row.as_slice() else {
            return Err(INVALID.into());
        };
        let raw = match src {
            Some(value) => value.clone(),
            None => Node::parse(fallback.as_deref().ok_or(INVALID)?)?
                .select_first("img")?
                .and_then(|node| node.attr("src"))
                .ok_or(INVALID)?,
        };
        urls.push(links::absolute(&SITE, path, &raw)?);
    }
    Ok(urls)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 && NAME.to_lowercase().contains(&q.to_lowercase()) {
            let d = self.details(KEY)?;
            books.push(BookItem {
                key: d.key,
                title: d.title,
                author: d.author,
                cover_url: d.cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        if key != KEY {
            return Err(DENIED.into());
        }
        let html = get(&format!("{}/", SITE.base()))?;
        let cover = images_in(
            &html,
            "figure.wp-block-gallery figure.wp-block-image:last-child noscript",
            "",
        )
        .ok()
        .and_then(|urls| urls.into_iter().next());
        Ok(BookDetails {
            key: key.into(),
            title: NAME.into(),
            author: Some("Eun Hyuk, Park".into()),
            status: Some("Completed".into()),
            cover_url: cover,
            description: Some(
                "Joon-Woo discovers that a stranger he met online is in his class.".into(),
            ),
            genres: [
                "Action",
                "Drama",
                "Comedy",
                "Romance",
                "Slice of Life",
                "Shounen",
                "Harem",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        if key != KEY {
            return Err(DENIED.into());
        }
        let body = get(&format!("{}/wp-json/mg/v1/chapters-list", SITE.base()))?;
        let data: Vec<serde_json::Value> = serde_json::from_str(&body).map_err(|_| INVALID)?;
        let mut chapters = vec![];
        for row in data {
            let path = links::path(&SITE, "", row["url"].as_str().ok_or(INVALID)?)?;
            let slug = path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .ok_or(INVALID)?;
            let title = row["title"]
                .as_str()
                .ok_or(INVALID)?
                .split(", ")
                .nth(1)
                .ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, slug),
                title: title.into(),
                date_upload: None,
                number: title
                    .split_whitespace()
                    .nth(1)
                    .and_then(|s| s.parse::<f32>().ok())
                    .filter(|n| n.is_finite()),
            });
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let path = format!("manga/{}", part.split_once("/chapter/").ok_or(DENIED)?.1);
        let html = get(&format!("{}/{path}", SITE.base()))?;
        images_in(&html, "p > noscript", &path)
    }
}
