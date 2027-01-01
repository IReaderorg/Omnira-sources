//! Keiyoushi src/all/digimonweb, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use mihon_illustrated::links::{absolute, path};
use omnira_source_sdk::templates::catalog::Select;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("English", "en"), ("日本語", "ja"), ("中文", "zh")],
};

const JA: &[&str] = &[
    "digimoncomic/",
    "digimondreamers/",
    "digimon_comicaward2023/",
];
const EN: &[&str] = &["digimoncomic/en/", "digimondreamers/en/"];
const ZH: &[&str] = &["digimondreamers/cn/"];

struct Entry {
    details: BookDetails,
    chapters: Vec<ChapterItem>,
}

fn edition(key: &str) -> &'static str {
    if key.contains("/en/") {
        "en"
    } else if key.contains("/cn/") {
        "zh"
    } else {
        "ja"
    }
}

fn text(root: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(root
        .select_first(selector)?
        .map(|n| n.text().trim().to_owned())
        .filter(|s| !s.is_empty()))
}

fn target(node: &Node, listing: &str) -> ResultOf<String> {
    let route = path(&SITE, listing, &node.attr("href").ok_or(INVALID)?)?;
    if !route.starts_with(listing)
        || edition(&route) != edition(listing)
        || route.ends_with('~')
        || route.contains("//")
    {
        return Err(DENIED.into());
    }
    Ok(route)
}

fn episodes(links: Vec<Node>, key: &str, listing: &str) -> ResultOf<Vec<ChapterItem>> {
    links
        .into_iter()
        .map(|link| {
            let route = target(&link, listing)?;
            if !route.starts_with(key) {
                return Err(DENIED.into());
            }
            Ok(ChapterItem {
                key: chapter_key(key, &route),
                title: link.text().split_whitespace().collect::<Vec<_>>().join(" "),
                number: None,
                date_upload: None,
            })
        })
        .collect()
}

fn catalog(listing: &str) -> ResultOf<Vec<Entry>> {
    let doc = Node::parse(&get(&format!("{}/{listing}", SITE.base()))?)?;
    let mut entries = vec![];
    let cover = |img: &Node| {
        img.attr("src")
            .and_then(|s| absolute(&SITE, listing, &s).ok())
    };
    if listing.starts_with("digimoncomic/") {
        for group in doc.select("div.pg-works")? {
            let author = text(&group, "p.pg-works_tit__txt")?
                .map(|s| s.split('（').next().unwrap_or("").trim().to_string());
            for row in group.select("div.pg-works__wrap")? {
                let Some(img) = row.select_first("div.pg-works__kv img")? else {
                    continue;
                };
                let links = row.select("ul.pg-ep_list a")?;
                let first = target(links.first().ok_or(INVALID)?, listing)?;
                let name = first
                    .strip_prefix(&format!("{listing}comic/"))
                    .and_then(|s| s.split_once("/ep_"))
                    .map(|p| p.0)
                    .filter(|s| !s.contains('/') && !s.is_empty())
                    .ok_or(INVALID)?;
                let key = format!("{listing}comic/{name}/");
                entries.push(Entry {
                    chapters: episodes(links, &key, listing)?,
                    details: BookDetails {
                        key,
                        title: img.attr("alt").ok_or(INVALID)?,
                        author: author.clone(),
                        cover_url: cover(&img),
                        description: text(&row, ".pg-works_detail__txt")?,
                        status: None,
                        genres: vec![],
                    },
                });
            }
        }
    } else if listing.starts_with("digimondreamers/") {
        let credits = [
            text(&doc, ".pg-tit__explanation--draft dd")?,
            text(&doc, ".pg-tit__explanation--author dd")?,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        let title = text(&doc, "title")?.ok_or(INVALID)?;
        let image = doc
            .select_first("img[src*='img_comic_vol']")?
            .or(doc.select_first("h3.pg-tit img")?);
        entries.push(Entry {
            chapters: episodes(doc.select("ul.pg-episodesList a")?, listing, listing)?,
            details: BookDetails {
                key: listing.into(),
                title: title.split(" | ").next().ok_or(INVALID)?.into(),
                author: (!credits.is_empty()).then(|| credits.join(", ")),
                cover_url: image.as_ref().and_then(cover),
                description: text(&doc, ".pg-intro__text--01")?,
                status: None,
                genres: vec![],
            },
        });
    } else {
        for row in doc.select("li.pg-awardList__item")? {
            let Some(link) = row.select_first("div.pg-awardList__kv a")? else {
                continue;
            };
            let key = target(&link, listing)?;
            if !key.starts_with("digimon_comicaward2023/comic_") {
                return Err(DENIED.into());
            }
            entries.push(Entry {
                chapters: vec![ChapterItem {
                    key: chapter_key(&key, &key),
                    title: "読切".into(),
                    number: None,
                    date_upload: None,
                }],
                details: BookDetails {
                    key,
                    title: text(&row, "div.pg-awardList__tit--01 h5")?.ok_or(INVALID)?,
                    author: text(&row, "div.author")?,
                    cover_url: link.select_first("img")?.as_ref().and_then(cover),
                    description: text(&row, ".pg-story__content")?,
                    status: Some("Completed".into()),
                    genres: vec![],
                },
            });
        }
    }
    Ok(entries)
}

fn entry(key: &str) -> ResultOf<Entry> {
    let path = key.strip_suffix('~').unwrap_or(key);
    let listing = EN
        .iter()
        .chain(ZH)
        .chain(JA)
        .find(|s| path.starts_with(**s))
        .ok_or(DENIED)?;
    let mut entry = catalog(listing)?
        .into_iter()
        .find(|e| e.details.key == path)
        .ok_or(DENIED)?;
    // A directory key needs a final nonempty component for the illustrated
    // host. Keep the old slash form readable through ABI 1.
    if key != path {
        if !path.ends_with('/') {
            return Err(DENIED.into());
        }
        entry.details.key = key.into();
        for chapter in &mut entry.chapters {
            let (_, route) = chapter.key.split_once("/chapter/").ok_or(INVALID)?;
            chapter.key = chapter_key(key, route);
            if chapter.key.ends_with('/') {
                chapter.key.push('~');
            }
            if chapter.key.len() > 256 {
                return Err(LIMIT.into());
            }
        }
    }
    Ok(entry)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        edition(key)
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition()]
    }

    fn browse(&self, _: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let listings = match LANGUAGE.selected(f)?.unwrap_or("en") {
                "ja" => JA,
                "zh" => ZH,
                _ => EN,
            };
            let query = q.to_lowercase();
            for listing in listings {
                for item in catalog(listing)? {
                    let mut book = item.details;
                    if book.key.ends_with('/') {
                        book.key.push('~');
                    }
                    if book.title.to_lowercase().contains(&query) {
                        books.push(BookItem {
                            key: book.key,
                            title: book.title,
                            author: book.author,
                            cover_url: book.cover_url,
                        });
                    }
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        Ok(entry(key)?.details)
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(entry(key)?.chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !entry(work)?.chapters.iter().any(|row| row.key == key) {
            return Err(DENIED.into());
        }
        read_pages(key)
    }

    fn listed_pages(
        &self,
        _work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(read_pages(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn read_pages(key: &str) -> ResultOf<Vec<String>> {
    let route = key.split_once("/chapter/").ok_or(DENIED)?.1;
    let route = route.strip_suffix('~').unwrap_or(route);
    let doc = Node::parse(&get(&format!("{}/{route}", SITE.base()))?)?;
    let mut images = vec![];
    for img in doc.select("img[src*='/img_comic_']")? {
        let raw = img.attr("src").ok_or(INVALID)?;
        let Some(n) = raw
            .rsplit_once("/img_comic_")
            .and_then(|(_, s)| s.split_once('.'))
            .and_then(|(s, _)| s.parse::<u32>().ok())
        else {
            continue;
        };
        images.push((n, absolute(&SITE, route, &raw)?));
    }
    images.sort_by_key(|(n, _)| *n);
    Ok(images.into_iter().map(|(_, url)| url).collect())
}
