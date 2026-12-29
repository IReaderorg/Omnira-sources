//! Keiyoushi src/en/darklegacycomics, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

const SPECIALS: [&str; 3] = ["Looking For Group", "Rover", "Fan Comic"];

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        for key in ["archive", "specials"] {
            let d = self.details(key)?;
            if page == 1 && d.title.to_lowercase().contains(&q.to_lowercase()) {
                books.push(BookItem {
                    key: d.key,
                    title: d.title,
                    author: d.author,
                    cover_url: d.cover_url,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (title, status) = match key {
            "archive" => ("Dark Legacy Comics", "Ongoing"),
            "specials" => ("Dark Legacy Comics Specials", "Completed"),
            _ => return Err(DENIED.into()),
        };
        Ok(BookDetails {
            key: key.into(),
            title: title.into(),
            status: Some(status.into()),
            author: Some("Arad Kedar (Keydar)".into()),
            genres: vec![],
            description: None,
            cover_url: Some("https://images2.imgbox.com/5d/d8/BVxRdljH_o.png".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        if key == "specials" {
            return Ok(SPECIALS
                .iter()
                .enumerate()
                .map(|(i, title)| ChapterItem {
                    key: chapter_key(key, &(i + 1).to_string()),
                    number: Some((i + 1) as f32),
                    title: (*title).into(),
                    date_upload: Some(1399926480000),
                })
                .collect());
        }
        let doc = Node::parse(&get(&format!("{}/archive", SITE.base()))?)?;
        let mut chapters = vec![];
        for row in doc.select(".archive_link")? {
            let id = row.select_first(".index")?.ok_or(INVALID)?.text();
            let n = id.parse::<u32>().map_err(|_| INVALID)?;
            let title = row.select_first(".name")?.ok_or(INVALID)?.text();
            chapters.push(ChapterItem {
                key: chapter_key(key, &id),
                title: format!("#{id}: {title}"),
                number: Some(n as f32),
                date_upload: None,
            });
        }
        chapters.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let path = if key == "specials" {
            format!("specials/{id}")
        } else {
            id.into()
        };
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        doc.select(".comic > img")?
            .iter()
            .map(|img| links::absolute(&SITE, &path, &img.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
