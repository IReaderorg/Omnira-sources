//! Adapted from PepperCarrot.kt and language helpers. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::{html::Node, settings};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const ART: &[(&str, &str)] = &[
    ("artworks", "Artworks"),
    ("wallpapers", "Wallpapers"),
    ("sketchbook", "Sketchbook"),
    ("misc", "Misc"),
    ("book-publishing", "Book-publishing"),
    ("comissions", "Commissions"),
    ("eshop", "Shop"),
    ("framasoft", "Framasoft"),
    ("press", "Press"),
    ("references", "References"),
    ("wiki", "Wiki"),
];
const SERIES: &[&str] = &["peppercarrot", "miniFantasyTheater"];

#[derive(Default)]
pub struct Provider {
    // Preserve the exact href, including extensionless episode links, until listed_pages.
    listed: std::cell::RefCell<HashMap<String, String>>,
}

fn parse_key(key: &str) -> ResultOf<(&str, &str)> {
    let (series, tag) = key.split_once('/').ok_or(DENIED)?;
    if (series == "art" && ART.iter().any(|(id, _)| *id == tag))
        || (SERIES.contains(&series)
            && (2..=18).contains(&tag.len())
            && tag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
    {
        Ok((series, tag))
    } else {
        Err(DENIED.into())
    }
}

fn metadata(key: String, title: String, cover: &str, description: Option<String>) -> BookDetails {
    BookDetails {
        key,
        title,
        author: Some("David Revoy".into()),
        description,
        cover_url: Some(format!("{}/0_sources/0ther/{cover}", SITE.base())),
        status: Some("Ongoing".into()),
        genres: vec![],
    }
}

fn catalog(languages: &[&str]) -> ResultOf<Vec<BookDetails>> {
    let mut works = vec![];
    if !languages.is_empty() {
        let episodes: Vec<Value> =
            serde_json::from_str(&get(&format!("{}/0_sources/episodes.json", SITE.base()))?)
                .map_err(|_| INVALID)?;
        let langs: Value =
            serde_json::from_str(&get(&format!("{}/0_sources/langs.json", SITE.base()))?)
                .map_err(|_| INVALID)?;
        let mut counts = HashMap::new();
        for ep in &episodes {
            for tag in ep["translated_languages"].as_array().ok_or(INVALID)? {
                *counts.entry(tag.as_str().ok_or(INVALID)?).or_insert(0usize) += 1;
            }
        }
        let mut selected = vec![];
        for wanted in languages {
            let mut matches: Vec<_> = langs
                .as_object()
                .ok_or(INVALID)?
                .iter()
                .filter(|(key, data)| {
                    (key.as_str() == *wanted || data["iso_code"].as_str() == Some(*wanted))
                        && counts.contains_key(key.as_str())
                })
                .collect();
            matches.sort_by_key(|(key, _)| std::cmp::Reverse(counts[key.as_str()]));
            for (key, data) in matches {
                if !selected.iter().any(|(k, _)| *k == key.as_str()) {
                    selected.push((key.as_str(), data));
                }
            }
        }
        for series in SERIES {
            for &(tag, data) in &selected {
                let key = format!("{series}/{tag}");
                parse_key(&key)?;
                let (label, cover) = if *series == "peppercarrot" {
                    (
                        "Pepper&Carrot",
                        "artworks/low-res/2016-02-24_vertical-cover_remake_by-David-Revoy.jpg",
                    )
                } else {
                    (
                        "Mini Fantasy Theater",
                        "artworks/low-res/2018-11-22_vertical-cover-book-three_by-David-Revoy.jpg",
                    )
                };
                let title = if tag == "en" {
                    label.to_owned()
                } else {
                    format!("{label} ({})", tag.to_uppercase())
                };
                let names = data["translators"]
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                let language = data["local_name"].as_str().ok_or(INVALID)?;
                let desc = format!(
                    "{language}\nTranslators: {names}\nPepper&Carrot: {}/{} translated",
                    counts[tag],
                    episodes.len()
                );
                works.push(metadata(key, title, cover, Some(desc)));
            }
        }
    }
    for &(folder, label) in ART {
        works.push(metadata(
            format!("art/{folder}"),
            label.into(),
            "press/low-res/2015-10-12_logo_by-David-Revoy.jpg",
            None,
        ));
    }
    Ok(works)
}

fn index(work: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let (series, tag) = parse_key(work)?;
    let art = series == "art";
    let dir = if art {
        format!("/0_sources/0ther/{tag}/low-res/")
    } else {
        format!("/{tag}/webcomics/")
    };
    let path = if art {
        dir.clone()
    } else {
        format!("{dir}{series}.html")
    };
    let doc = Node::parse(&get(&format!("{}{path}", SITE.base()))?)?;
    let mut result = vec![];
    let mut seen = HashSet::new();
    if art {
        for link in doc.select("a[href]")? {
            let file = link.attr("href").ok_or(INVALID)?;
            if !file.ends_with(".jpg") || file.contains(['/', '?']) {
                continue;
            }
            safe_path(&file)?;
            if !seen.insert(file.clone()) {
                continue;
            }
            let title = file
                .trim_end_matches(".jpg")
                .trim_end_matches("_by-David-Revoy")
                .replace(['_', '-'], " ");
            result.push((
                ChapterItem {
                    key: chapter_key(work, &file),
                    title,
                    number: None,
                    date_upload: None,
                },
                format!("{dir}{file}"),
            ));
        }
    } else {
        // The index lives under webcomics, but each series has its own episode directory.
        let route = match series {
            "peppercarrot" => "webcomic",
            "miniFantasyTheater" => "miniFantasyTheater",
            _ => return Err(DENIED.into()),
        };
        let episodes = format!("/{tag}/{route}/");
        for (i, figure) in doc.select("figure")?.iter().rev().enumerate() {
            if !figure
                .attr("class")
                .is_some_and(|s| s.split_whitespace().any(|v| v == "translated"))
            {
                continue;
            }
            let link = figure
                .select_first("a")?
                .and_then(|n| n.attr("href"))
                .ok_or(INVALID)?;
            let path = link.strip_prefix(SITE.base()).unwrap_or(&link);
            let file = path
                .strip_prefix(&episodes)
                .or_else(|| path.strip_prefix(&dir))
                .ok_or(DENIED)?;
            safe_path(file)?;
            if file.contains(['/', '?']) {
                return Err(DENIED.into());
            }
            let id = file.trim_end_matches(".html");
            if !seen.insert(id.to_string()) {
                return Err(INVALID.into());
            }
            let title = figure
                .select_first("img")?
                .and_then(|img| img.attr("title"))
                .ok_or(INVALID)?;
            let label = title
                .rsplit_once(['(', '（'])
                .map(|p| p.0)
                .unwrap_or(&title)
                .trim_end();
            result.push((
                ChapterItem {
                    key: chapter_key(work, id),
                    title: label.into(),
                    number: Some((i + 1) as f32),
                    date_upload: None,
                },
                path.into(),
            ));
        }
    }
    Ok(result)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }

    fn language<'a>(&self, key: &'a str) -> &'a str {
        match parse_key(key) {
            Ok(("art", _)) | Err(_) => "multi",
            Ok((_, lang)) => lang,
        }
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![FilterDef::Text {
            id: "languages".into(),
            label: "Language codes, separated by commas".into(),
        }]
    }

    fn browse(
        &self,
        _: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let selection = filters
                .iter()
                .find(|f| f.id == "languages")
                .map(|f| f.value.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("en");
            let tags: Vec<_> = selection.split(',').map(str::trim).collect();
            if tags.len() > 12 {
                return Err(LIMIT.into());
            }
            let query = query.to_lowercase();
            for book in catalog(&tags)? {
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
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (series, tag) = parse_key(key)?;
        let tags = [tag];
        catalog(if series == "art" { &[] } else { &tags })?
            .into_iter()
            .find(|b| b.key == key)
            .ok_or_else(|| DENIED.into())
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut listed = self.listed.borrow_mut();
        listed.clear();
        Ok(index(key)?
            .into_iter()
            .map(|(item, path)| {
                listed.insert(item.key.clone(), path);
                item
            })
            .collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let (_, path) = index(work)?
            .into_iter()
            .find(|(c, _)| c.key == key)
            .ok_or(DENIED)?;
        pages(work, path)
    }

    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let path = self
            .listed
            .borrow_mut()
            .remove(&chapter.key)
            .ok_or(DENIED)?;
        Ok(pages(work, path)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn pages(work: &str, path: String) -> ResultOf<Vec<String>> {
    let mut urls = vec![];
    if work.starts_with("art/") {
        urls.push(path);
    } else {
        let doc = Node::parse(&get(&format!("{}{path}", SITE.base()))?)?;
        for selector in [".webcomic-page img", ".mft-cv-image"] {
            for img in doc.select(selector)? {
                let raw = img.attr("src").ok_or(INVALID)?;
                urls.push(links::absolute(&SITE, &path, &raw)?);
            }
        }
        if work.starts_with("peppercarrot/")
            && let Some(stem) = urls.first().and_then(|s| s.strip_suffix("P00.jpg"))
        {
            urls.insert(0, format!("{stem}.jpg"));
        }
    }
    if settings::get("HI_RES").as_deref() == Some("true") {
        for url in &mut urls {
            *url = url.replace("/low-res/", "/hi-res/");
        }
    }
    Ok(urls)
}
