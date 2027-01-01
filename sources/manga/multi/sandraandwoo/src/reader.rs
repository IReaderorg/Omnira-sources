//! Keiyoushi src/all/sandraandwoo, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

const COVER: &str = "/images/fanart/fanart-contest-2014/pictures/zheng-qu-01-color-corrected.jpg";
const LANG: omnira_source_sdk::templates::catalog::Select<'static> =
    omnira_source_sdk::templates::catalog::Select {
        id: "language",
        label: "Language",
        options: &[("English", "en"), ("Deutsch", "de")],
    };

fn index(work: &str) -> ResultOf<Vec<ChapterItem>> {
    let archive = match work {
        "de" => "woode/archiv/",
        "en" => "archive/",
        _ => return Err(DENIED.into()),
    };
    let doc = Node::parse(&get(&format!("{}/{archive}", SITE.base()))?)?;
    let mut rows = vec![];
    let mut last = 0.0_f32;
    for link in doc.select("#column a")?.iter().rev() {
        let href = link.attr("href").ok_or(INVALID)?;
        let path = href
            .strip_prefix(SITE.base())
            .unwrap_or(&href)
            .strip_prefix('/')
            .ok_or(DENIED)?;
        if path.starts_with('/') || path.starts_with("woode/") != (work == "de") {
            return Err(DENIED.into());
        }
        safe_path(path)?;
        let hover = link.attr("title").ok_or(INVALID)?;
        let title = hover.trim_start_matches("Permanent Link:").trim();
        let number = title
            .split(']')
            .take(2)
            .find_map(|prefix| {
                let suffix = prefix.trim().strip_prefix('[')?;
                let digits = suffix.get(suffix.len().checked_sub(4)?..)?;
                digits.parse::<u16>().ok().map(f32::from)
            })
            .unwrap_or_else(|| (last + (last + 1.0).floor()) / 2.0);
        rows.push(ChapterItem {
            key: chapter_key(work, path),
            title: title.into(),
            number: Some(number),
            date_upload: None,
        });
        last = number;
    }
    Ok(rows)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }

    fn language<'a>(&self, key: &'a str) -> &'a str {
        if key == "de" { "de" } else { "en" }
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition()]
    }

    fn browse(&self, _: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        let item = self.details(LANG.selected(f)?.unwrap_or("en"))?;
        if page == 1 && item.title.to_lowercase().contains(&q.to_lowercase()) {
            books.push(BookItem {
                key: item.key,
                title: item.title,
                cover_url: item.cover_url,
                author: item.author,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (title, desc) = match key {
            "de" => (
                "Sandra und Woo",
                "Sandra North und ihr Waschbär Woo. Zeichnungen von Powree.",
            ),
            "en" => (
                "Sandra and Woo",
                "Sandra North and her pet raccoon Woo. Illustrated by Powree.",
            ),
            _ => return Err(DENIED.into()),
        };
        Ok(BookDetails {
            key: key.into(),
            title: title.into(),
            author: Some("Oliver Knörzer".into()),
            status: Some("Hiatus".into()),
            description: Some(desc.into()),
            cover_url: Some(SITE.image(COVER)?),
            genres: vec!["Comedy".into()],
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        index(key)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !index(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        strip(key)
    }

    fn listed_pages(
        &self,
        _: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(strip(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

// Both callers have verified the exact edition and path in this request's archive.
fn strip(key: &str) -> ResultOf<Vec<String>> {
    let path = key.split_once("/chapter/").ok_or(DENIED)?.1;
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    let src = doc
        .select_first("#comic img")?
        .and_then(|n| n.attr("src"))
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?;
    Ok(vec![links::absolute(&SITE, path, &src)?])
}
