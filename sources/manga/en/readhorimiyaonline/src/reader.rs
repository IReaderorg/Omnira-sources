//! Keiyoushi src/en/readhorimiyaonline, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

fn home(key: &str) -> ResultOf<Node> {
    if key != "horimiya" {
        return Err(DENIED.into());
    }
    Node::parse(&get(&format!("{}/", SITE.base()))?)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, _: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let d = self.details("horimiya")?;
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
        let doc = home(key)?;
        let info = doc.select("div.extra-manga-info-left p")?;
        let field = |label: &str| {
            info.iter()
                .find(|n| n.text().to_lowercase().starts_with(label))
                .and_then(|n| n.select_first("span").ok().flatten())
                .map(|n| n.text())
        };
        Ok(BookDetails {
            key: key.into(),
            title: "Horimiya".into(),
            author: field("author(s)"),
            status: field("status"),
            description: doc.select_first("span.desc")?.map(|n| n.text()),
            genres: doc
                .select("span.genre-list-item")?
                .iter()
                .map(Node::text)
                .collect(),
            cover_url: doc
                .select_first("img.manga-thumb")?
                .and_then(|n| links::absolute(&SITE, "", &n.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut chapters = vec![];
        for a in home(key)?.select("div#chapter-list a.chapter-list-item")? {
            let path = links::path(&SITE, "", &a.attr("href").ok_or(INVALID)?)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, &path),
                number: None,
                date_upload: None,
                title: a
                    .select_first("span.chapter-name")?
                    .map(|n| n.text())
                    .unwrap_or_else(|| a.text()),
            });
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let path = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        doc.select("div.images-container img")?
            .iter()
            .map(|n| links::absolute(&SITE, path, &n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
