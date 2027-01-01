//! Public catalog and viewer data from MangaPlusCreators.kt and MangaPlusCreatorsDto.kt.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component, templates::catalog::Select,
};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Default)]
pub struct Provider;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("English", "en"), ("Español", "es")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Fantasy", "fantasy"),
        ("Action", "action"),
        ("Romance", "romance"),
        ("Horror", "horror"),
        ("Slice of Life", "slice_of_life"),
        ("Comedy", "comedy"),
        ("Sports", "sports"),
        ("Sci-Fi", "sf"),
        ("Mystery", "mystery"),
        ("Others", "others"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Popularity", ""),
        ("Date", "latest_desc"),
        ("Likes", "like_desc"),
    ],
};

fn id(raw: &str) -> ResultOf<&str> {
    if raw.is_empty()
        || raw.len() > 120
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(raw)
}

fn edition(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, title) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(lang, "en" | "es") {
        return Err(DENIED.into());
    }
    Ok((lang, id(title)?))
}

fn field(n: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(n.select_first(selector)?
        .map(|n| n.text())
        .filter(|s| !s.trim().is_empty()))
}

fn cover(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(img) = node.select_first(selector)? else {
        return Ok(None);
    };
    Ok(["data-src", "src"]
        .into_iter()
        .filter_map(|a| img.attr(a))
        .find_map(|v| SITE.image(&v).ok()))
}

fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}

fn cards(url: &str, selector: &str, lang: &str) -> ResultOf<Vec<BookItem>> {
    let doc = Node::parse(&get(url)?)?;
    let mut books = Vec::new();
    for node in doc.select(selector)? {
        let image = cover(&node, ".image-area img")?.ok_or(INVALID)?;
        let path = image.split('?').next().ok_or(INVALID)?;
        let title_id = id(path.split('/').nth(5).ok_or(INVALID)?)?;
        books.push(BookItem {
            key: format!("{lang}/{title_id}"),
            title: field(&node, ".title-area .title")?.ok_or(INVALID)?,
            author: None,
            cover_url: Some(image),
        });
    }
    Ok(books)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        edition(key).map_or("multi", |v| v.0)
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition(), GENRE.definition(), SORT.definition()]
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(f)?.unwrap_or("en");
        let base = SITE.base();
        if page == 0 {
            return Err(INVALID.into());
        }
        if listing == "latest" {
            let data = json(&get(&format!(
                "{base}/api/titles/recent/?page={page}&l={lang}&t=episode"
            ))?)?;
            let mut books = Vec::new();
            if data["status"].as_str().ok_or(INVALID)? != "error" {
                for row in data["titles"].as_array().ok_or(INVALID)? {
                    let title = id(row["latest_episode"]["title_connect_id"]
                        .as_str()
                        .ok_or(INVALID)?)?;
                    books.push(BookItem {
                        key: format!("{lang}/{title}"),
                        title: row["title"].as_str().ok_or(INVALID)?.into(),
                        author: row["author"]["name"].as_str().map(String::from),
                        cover_url: row["thumbnail"].as_str().and_then(|s| SITE.image(s).ok()),
                    });
                }
            }
            return Ok(BookPage {
                has_next_page: !books.is_empty(),
                books,
            });
        }
        let books = if page != 1 {
            vec![]
        } else if listing == "popular" {
            cards(
                &format!("{base}/titles/popular/?p=m&l={lang}"),
                "div.item-recent",
                lang,
            )?
        } else if !query.is_empty() {
            cards(
                &format!(
                    "{base}/keywords?q={}&s=date&lang={lang}",
                    encode_query_component(query)
                ),
                "div.item-search",
                lang,
            )?
        } else {
            let genre = GENRE.selected(f)?.unwrap_or("fantasy");
            let sort = SORT.selected(f)?.unwrap_or("");
            let mut url = format!("{base}/genres/{genre}?l={lang}");
            if !sort.is_empty() {
                url.push_str(&format!("&s={sort}"));
            }
            cards(&url, "div.item-recent", lang)?
        };
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (_, title) = edition(key)?;
        let doc = Node::parse(&get(&format!("{}/titles/{title}", SITE.base()))?)?;
        let node = doc.select_first(".book-box")?.ok_or(INVALID)?;
        let summary = node
            .select("div.summary p")?
            .iter()
            .map(Node::text)
            .collect::<Vec<_>>()
            .join("\n\n");
        Ok(BookDetails {
            key: key.into(),
            title: field(&node, "div.title")?.ok_or(INVALID)?,
            author: field(&node, "div.mod-btn-profile div.name")?,
            description: (!summary.is_empty()).then_some(summary),
            genres: node
                .select("div.genre-area div.tag-genre")?
                .iter()
                .map(Node::text)
                .collect(),
            status: match field(&node, "div.book-submit-type")?.as_deref() {
                Some("Series") => Some("Ongoing".into()),
                Some("One-shot") => Some("Completed".into()),
                _ => None,
            },
            cover_url: cover(&node, "div.cover img")?,
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, title) = edition(key)?;
        let mut chapters = Vec::new();
        let mut seen = HashSet::new();
        for page in 1..=16 {
            let doc = Node::parse(&get(&format!(
                "{}/titles/{title}/?page={page}",
                SITE.base()
            ))?)?;
            let entries = doc.select(".mod-item-series")?;
            if entries.is_empty() {
                return Err(INVALID.into());
            }
            for node in entries {
                let href = node.attr("href").ok_or(INVALID)?;
                let path = href.strip_prefix(SITE.base()).unwrap_or(&href);
                let ep = id(path
                    .trim_end_matches('/')
                    .strip_prefix("/episodes/")
                    .ok_or(DENIED)?)?;
                if !seen.insert(ep.to_owned()) {
                    return Err(INVALID.into());
                }
                let label = field(&node, ".number")?.ok_or(INVALID)?.trim().to_owned();
                let number = if label == "One-shot" {
                    Some(0.0)
                } else {
                    label
                        .trim_start_matches('#')
                        .parse::<f32>()
                        .ok()
                        .filter(|n| n.is_finite())
                };
                chapters.push(ChapterItem {
                    key: chapter_key(key, ep),
                    title: label,
                    number,
                    date_upload: None,
                });
            }
            if doc.select_first(".mod-pagination .next")?.is_none() {
                return Ok(chapters);
            }
        }
        Err(LIMIT.into())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        viewer(work, key)
    }
    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(viewer(work, &chapter.key)?
            .into_iter()
            .map(|s| (s, None))
            .collect())
    }
}

fn viewer(work: &str, key: &str) -> ResultOf<Vec<String>> {
    let (_, title) = edition(work)?;
    let ep = id(key.split_once("/chapter/").ok_or(DENIED)?.1)?;
    let doc = Node::parse(&get(&format!("{}/episodes/{ep}", SITE.base()))?)?;
    let node = doc.select_first("div[react=viewer]")?.ok_or(INVALID)?;
    if let Some(data) = node.attr("data-title")
        && json(&data)?["contents_id"].as_str() != Some(title)
    {
        return Err(DENIED.into());
    }
    let data = json(&node.attr("data-pages").ok_or(INVALID)?)?;
    let mut last = None;
    let mut pages = vec![];
    for page in data["pc"].as_array().ok_or(INVALID)? {
        let n = page["page_no"].as_u64().ok_or(INVALID)?;
        if last.is_some_and(|i| i >= n) {
            return Err(INVALID.into());
        }
        last = Some(n);
        pages.push(SITE.image(page["image_url"].as_str().ok_or(INVALID)?)?);
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edition_keys_are_disjoint() {
        assert_ne!(chapter_key("en/a", "b"), chapter_key("es/a", "b"));
        for key in ["es/../a", "en/a/b", "de/a", "en/", "es/a%2fb"] {
            assert!(edition(key).is_err());
        }
    }
}
