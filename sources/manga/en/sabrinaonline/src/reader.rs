//! Keiyoushi src/en/sabrinaonline, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

const WORK: &str = "sabrina";
const AUTHOR: &str = "Eric W. Schwartz";

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 && SITE.name.to_lowercase().contains(&q.to_lowercase()) {
            books.push(BookItem {
                key: WORK.into(),
                title: SITE.name.into(),
                author: Some(AUTHOR.into()),
                cover_url: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        if key != WORK {
            return Err(DENIED.into());
        }
        Ok(BookDetails {
            key: key.into(),
            title: SITE.name.into(),
            author: Some(AUTHOR.into()),
            cover_url: None,
            status: None,
            genres: vec![],
            description: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        let doc = Node::parse(&get(&format!("{}/archive.html", SITE.base()))?)?;
        let mut chapters = vec![];
        for pair in doc.select("center table tr")?.chunks(2) {
            let labels = if pair.len() == 2 {
                pair[0].select("td")?
            } else {
                vec![]
            };
            for (i, td) in pair.last().ok_or(INVALID)?.select("td")?.iter().enumerate() {
                let year = labels
                    .get(i)
                    .map(Node::text)
                    .filter(|s| s.starts_with(|c: char| c.is_ascii_digit()));
                for a in td.select("a")? {
                    let title = a.text();
                    if title.is_empty() {
                        continue;
                    }
                    let path = links::path(&SITE, "archive.html", &a.attr("href").ok_or(INVALID)?)?;
                    chapters.push(ChapterItem {
                        key: chapter_key(key, &path),
                        number: None,
                        date_upload: None,
                        title: if let Some(y) = &year {
                            format!("{y} {title}")
                        } else {
                            title
                        },
                    });
                }
            }
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let path = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut originals = std::collections::HashMap::new();
        for anchor in doc.select("center a[href]")? {
            if let Some(img) = anchor.select_first("img[src]")? {
                originals.insert(
                    img.attr("src").ok_or(INVALID)?,
                    anchor.attr("href").ok_or(INVALID)?,
                );
            }
        }
        let mut pages = vec![];
        for img in doc.select("center img[src]")? {
            let src = img.attr("src").ok_or(INVALID)?;
            if src.contains("strips/") || src.contains("pages/") {
                pages.push(links::absolute(
                    &SITE,
                    path,
                    originals.get(&src).unwrap_or(&src),
                )?);
            }
        }
        Ok(pages)
    }
}
