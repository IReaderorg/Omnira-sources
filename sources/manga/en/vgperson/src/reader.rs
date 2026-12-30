//! Keiyoushi src/en/vgperson, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::{html::Node, utilities::html_rows};

#[derive(Default)]
pub struct Provider;

const VIEWER: &str = "other/mangaviewer.php";

fn cover(title: &str) -> Option<String> {
    let file = match title {
        "The Festive Monster's Cheerful Failure" => "kEK10GL.png",
        "Azure and Claude" => "buXnlmh.jpg",
        "Three Days of Happiness" => "kL5dvnp.jpg",
        _ => return None,
    };
    Some(format!("{}/{file}", SITE.origins[1]))
}

fn query(url: &str, key: &str) -> Option<String> {
    let raw = url
        .strip_prefix('?')?
        .split('&')
        .filter_map(|field| field.split_once('='))
        .find(|(k, _)| *k == key)?
        .1;
    if raw.is_empty()
        || raw.len() > 90
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return None;
    }
    Some(raw.into())
}

fn page(key: &str) -> ResultOf<String> {
    let route = format!("?m={key}");
    if query(&route, "m").as_deref() != Some(key) {
        return Err(DENIED.into());
    }
    get(&format!("{}/{VIEWER}{route}", SITE.base()))
}

fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let mut chapters = vec![];
    let fields = [
        ("td > a", "href"),
        ("td > a", ""),
        ("td:last-child:not(:first-child)", ""),
    ];
    for row in html_rows(&page(key)?, ".chaptertable tbody tr", &fields, 8192)? {
        let [href, title, other] = row.as_slice() else {
            return Err(INVALID.into());
        };
        let Some(mut title) = title.clone() else {
            continue;
        };
        let href = href.as_deref().ok_or(INVALID)?;
        if query(href, "m").as_deref() != Some(key) {
            return Err(DENIED.into());
        }
        let (kind, value) = if let Some(n) = query(href, "c") {
            ("c", n)
        } else {
            ("b", query(href, "b").ok_or(INVALID)?)
        };
        let n = value.parse::<f32>().map_err(|_| INVALID)?;
        if !n.is_finite() {
            return Err(INVALID.into());
        }
        if let Some(text) = other {
            title.push_str(" - ");
            title.push_str(text.split_once("- ").map_or(text.as_str(), |p| p.1));
        }
        let item = ChapterItem {
            key: chapter_key(key, &format!("{kind}-{value}")),
            title,
            date_upload: None,
            number: Some(if kind == "b" { 16.5 + n / 10.0 } else { n }),
        };
        chapters.push((item, format!("{VIEWER}?m={key}&{kind}={value}")));
    }
    chapters.sort_by(|a, b| {
        a.0.number
            .unwrap_or_default()
            .total_cmp(&b.0.number.unwrap_or_default())
    });
    Ok(chapters)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let doc = Node::parse(&get(&format!("{}/{VIEWER}", SITE.base()))?)?;
            for a in doc.select(".content a[href^='?m']")? {
                let Some(key) = a.attr("href").and_then(|v| query(&v, "m")) else {
                    continue;
                };
                let title = a.text();
                if title.to_lowercase().contains(&q.to_lowercase()) {
                    books.push(BookItem {
                        key,
                        cover_url: cover(&title),
                        title,
                        author: None,
                    });
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = Node::parse(&page(key)?)?;
        let title = doc.select_first(".title")?.ok_or(INVALID)?.text();
        let status =
            doc.select_first("div.content .complete")?
                .and_then(|n| match n.text().as_str() {
                    "(Complete)" => Some("Completed".into()),
                    "(Series in Progress)" => Some("Ongoing".into()),
                    _ => None,
                });
        let html = doc.select_first(".content")?.ok_or(INVALID)?.outer_html();
        let description = if let Some((before, _)) = html.split_once("<table") {
            let intro = Node::parse(before)?.text();
            let clean = intro
                .trim_start_matches(&title)
                .trim()
                .trim_start_matches("(Complete)")
                .trim_start_matches("(Series in Progress)")
                .trim();
            (!clean.is_empty()).then(|| clean.to_owned())
        } else {
            None
        };
        Ok(BookDetails {
            key: key.into(),
            cover_url: cover(&title),
            title,
            description,
            status,
            author: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, route) = index(key)?
            .into_iter()
            .find(|(c, _)| c.key == part)
            .ok_or(DENIED)?;
        let doc = Node::parse(&get(&format!("{}/{route}", SITE.base()))?)?;
        doc.select("img")?
            .iter()
            .map(|img| links::absolute(&SITE, &route, &img.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
