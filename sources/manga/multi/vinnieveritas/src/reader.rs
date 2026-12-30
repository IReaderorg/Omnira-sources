//! Keiyoushi src/all/vinnieVeritas, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

fn title(key: &str) -> ResultOf<&'static str> {
    match key {
        "en" => Ok("CCC: The city of opportunities"),
        "es" => Ok("CCC: La ciudad de las oportunidades"),
        _ => Err(DENIED.into()),
    }
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        if key == "es" { "es" } else { "en" }
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        for lang in ["en", "es"] {
            let d = self.details(lang)?;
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
        let name = title(key)?;
        let suffix = if key == "en" { "E" } else { "" };
        let description = if key == "en" {
            "Lucio Vasalle finds his way around CCC."
        } else {
            "Las aventuras de Lucio Vasalle al llegar a CCC."
        };
        Ok(BookDetails {
            key: key.into(),
            title: name.into(),
            author: Some("Vinnie Veritas".into()),
            cover_url: Some(format!("{}/comics/CCCr000{suffix}.jpg", SITE.base())),
            genres: vec!["webcomic".into()],
            status: Some("Ongoing".into()),
            description: Some(description.into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        title(key)?;
        let doc = Node::parse(&get(&format!("{}/archiveIndex.php", SITE.base()))?)?;
        let mut chapters = vec![];
        for a in doc.select(".cccLeftInd .cccArchiveEntry[onclick]")? {
            let action = a.attr("onclick").ok_or(INVALID)?;
            let id = action
                .split_once("changeToComic(\"")
                .and_then(|(_, s)| s.split_once("\")"))
                .map(|v| v.0)
                .ok_or(INVALID)?;
            if id.is_empty()
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err(DENIED.into());
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, id),
                title: a.text(),
                number: None,
                date_upload: None,
            });
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        pages(key, part)
    }

    fn listed_pages(
        &self,
        key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = pages(key, &row.key)?;
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn pages(key: &str, part: &str) -> ResultOf<Vec<String>> {
    let path = format!("{}.php", part.split_once("/chapter/").ok_or(DENIED)?.1);
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    doc.select(&format!("img.cccComic.crazylan-{key}"))?
        .iter()
        .map(|img| links::absolute(&SITE, &path, &img.attr("src").ok_or(INVALID)?))
        .collect()
}
