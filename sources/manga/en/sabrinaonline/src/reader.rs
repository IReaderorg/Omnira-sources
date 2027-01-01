//! Keiyoushi src/en/sabrinaonline, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

const WORK: &str = "sabrina";
const AUTHOR: &str = "Eric W. Schwartz";

fn is_year(value: &str) -> bool {
    value.len() == 4 && value.bytes().all(|b| b.is_ascii_digit())
}

fn dated_year(path: &str) -> Option<&str> {
    let (year, quarter) = path.strip_suffix(".html")?.split_once('-')?;
    (is_year(year) && quarter.len() == 2 && quarter.bytes().all(|b| b.is_ascii_digit()))
        .then_some(year)
}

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
        let tables = doc.select("center table")?;
        if tables.len() > 8 {
            return Err(LIMIT.into());
        }
        let mut chapters = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for table in tables {
            // Keep the table context. Standalone tr/td fragments lose their tags
            // when the HTML host parses them outside a table.
            const ROWS: &str = "table > tbody > tr";
            let row_count = table.select(ROWS)?.len();
            if row_count > 128 {
                return Err(LIMIT.into());
            }
            let mut labels: Vec<Option<String>> = Vec::new();
            for row in 1..=row_count {
                let selector = format!("{ROWS}:nth-of-type({row}) > td");
                let cells = table.select(&selector)?;
                if cells.len() > 16 {
                    return Err(LIMIT.into());
                }
                for i in 0..cells.len() {
                    let anchors = format!("{selector}:nth-of-type({}) a[href]", i + 1);
                    for a in table.select(&anchors)? {
                        let label = a.text();
                        let title = label.trim();
                        let href = a.attr("href").ok_or(INVALID)?;
                        let Ok(path) = links::path(&SITE, "archive.html", &href) else {
                            continue;
                        };
                        let year =
                            dated_year(&path).or_else(|| labels.get(i).and_then(Option::as_deref));
                        let Some(year) = year else {
                            continue;
                        };
                        if title.is_empty() || !seen.insert(path.clone()) {
                            continue;
                        }
                        if chapters.len() >= 512 {
                            return Err(LIMIT.into());
                        }
                        chapters.push(ChapterItem {
                            key: chapter_key(key, &path),
                            number: None,
                            date_upload: None,
                            title: format!("{year} {title}"),
                        });
                    }
                }
                labels = cells
                    .into_iter()
                    .map(|cell| {
                        let text = cell.text();
                        let text = text.trim();
                        is_year(text).then(|| text.to_owned())
                    })
                    .collect();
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
