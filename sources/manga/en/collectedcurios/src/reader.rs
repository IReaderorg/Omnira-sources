//! Keiyoushi src/en/collectedcurios, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

const WORKS: &[(&str, &str, &str)] = &[
    (
        "sequentialart",
        "Sequential Art",
        "CC_2011_Sequential_Art_Button.jpg",
    ),
    (
        "battlebunnies",
        "Battle Bunnies",
        "CC_2011_Battle_Bunnies_Button.jpg",
    ),
    (
        "spiderandscorpion",
        "Spider and Scorpion",
        "CC_2011_Spider_And_Scorpion_Button.jpg",
    ),
];

fn latest(key: &str) -> ResultOf<u32> {
    if !WORKS.iter().any(|w| w.0 == key) {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&get(&format!("{}/{key}.php", SITE.base()))?)?;
    let mut back: Option<u32> = None;
    for a in doc.select("a[href]")? {
        let Some(img) = a.select_first("img[title]")? else {
            continue;
        };
        let num = a
            .attr("href")
            .and_then(|s| s.split_once('=')?.1.parse::<u32>().ok());
        match img.attr("title").as_deref() {
            Some("Last") if num.is_some() => return num.ok_or_else(|| INVALID.into()),
            Some("Back one") => back = num.and_then(|n| n.checked_add(1)),
            _ => {}
        }
    }
    doc.select_first("input[title='Jump to number']")?
        .and_then(|v| v.attr("value"))
        .and_then(|s| s.parse().ok())
        .or(back)
        .ok_or_else(|| INVALID.into())
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }

    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        for &(key, title, _) in WORKS {
            if page == 1 && title.to_lowercase().contains(&q.to_lowercase()) {
                let item = self.details(key)?;
                books.push(BookItem {
                    key: item.key,
                    title: item.title,
                    cover_url: item.cover_url,
                    author: item.author,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let &(_, title, cover) = WORKS.iter().find(|w| w.0 == key).ok_or(DENIED)?;
        Ok(BookDetails {
            key: key.into(),
            title: title.into(),
            author: Some("Jolly Jack aka Phillip M Jackson".into()),
            status: Some("Ongoing".into()),
            genres: vec![],
            description: None,
            cover_url: Some(format!("{}/images/{cover}", SITE.base())),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let count = latest(key)?;
        if count == 0 || count > 5000 {
            return Err(LIMIT.into());
        }
        Ok((1..=count)
            .map(|n| ChapterItem {
                key: chapter_key(key, &n.to_string()),
                title: format!("Chapter - {n}"),
                number: Some(n as f32),
                date_upload: None,
            })
            .collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let n = key
            .split_once("/chapter/")
            .and_then(|(_, s)| s.parse::<u32>().ok())
            .ok_or(DENIED)?;
        if n == 0 || n > latest(work)? {
            return Err(DENIED.into());
        }
        let doc = Node::parse(&get(&format!("{}/{work}.php?s={n}", SITE.base()))?)?;
        let selector = if work == "sequentialart" {
            ".w3-image"
        } else {
            "#strip"
        };
        let raw = doc
            .select_first(selector)?
            .and_then(|n| n.attr("src"))
            .ok_or(INVALID)?;
        let url = omnira_source_sdk::simple::resolve_relative(SITE.base(), &raw);
        Ok(vec![url])
    }
}
