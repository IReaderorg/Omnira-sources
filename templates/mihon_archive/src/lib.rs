//! English webcomic archives. See individual NOTICE files for the Keiyoushi
//! extension and revision behind each archive and image selection rule.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use std::{collections::HashSet, marker::PhantomData};

#[derive(Clone, Copy, PartialEq)]
pub enum Archive {
    Oots,
    Existential,
    Qc,
    Swords,
    Gunner,
    Egs,
    Mega,
    Loading,
    Dark,
    Elan,
    Blastwave,
}

pub trait Config: Default {
    fn site() -> &'static Site;
    const ARCHIVE: Archive;
    const AUTHOR: &'static str;
    const COVER: &'static str;
    const INDEX: &'static str;
    const ROWS: Option<&'static str>;
    const IMAGES: &'static str;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn relative(base: &str, path: &str, link: &str) -> ResultOf<String> {
    let raw = link.trim();
    if raw.is_empty() {
        return Err(INVALID.into());
    }
    if raw.starts_with("//") {
        return Ok(format!("https:{raw}"));
    }
    if raw.starts_with("https://") {
        return Ok(raw.into());
    }
    if raw.contains(':') {
        return Err(DENIED.into());
    }
    if raw.starts_with('/') {
        return Ok(format!("{base}{raw}"));
    }
    let dir = path.rsplit_once('/').map(|p| p.0).unwrap_or("");
    Ok(format!("{base}{dir}/{raw}"))
}

fn local(base: &str, url: &str) -> ResultOf<String> {
    let path = url
        .strip_prefix(base)
        .filter(|s| s.starts_with('/'))
        .ok_or(DENIED)?;
    safe_path(path)?;
    if path.starts_with("//") || path.contains(['~', '#']) {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

fn chapter(work: &str, path: String, title: String, number: Option<f32>) -> (ChapterItem, String) {
    let id = path
        .trim_start_matches('/')
        .replace('?', "~")
        .replace('=', "_");
    (
        ChapterItem {
            key: chapter_key(work, &id),
            title,
            number: number.filter(|v| v.is_finite()),
            date_upload: None,
        },
        path,
    )
}

impl<C: Config> Family<C> {
    fn works(&self) -> Vec<BookItem> {
        let site = C::site();
        let rows = if C::ARCHIVE == Archive::Egs {
            vec![
                ("comic", ""),
                ("egsnp", ": NewsPaper"),
                ("sketchbook", " Sketchbook"),
            ]
        } else {
            vec![(site.id.rsplit('.').next().unwrap_or(site.id), "")]
        };
        rows.into_iter()
            .map(|(key, suffix)| BookItem {
                key: key.into(),
                title: format!("{}{suffix}", site.name),
                author: Some(C::AUTHOR.into()),
                cover_url: Some(C::COVER.into()),
            })
            .collect()
    }

    fn index(&self, work: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
        self.details(work)?;
        let base = C::site().base();
        let mut index = if C::ARCHIVE == Archive::Egs {
            format!("/{work}/archive")
        } else {
            C::INDEX.to_owned()
        };
        let mut result = vec![];
        let mut visited = HashSet::new();
        let mut seen = HashSet::new();
        loop {
            if visited.len() >= 12 || !visited.insert(index.clone()) {
                return Err(LIMIT.into());
            }
            let body = get(&format!("{base}{index}"))?;
            let Some(selector) = C::ROWS else {
                let rows: Vec<serde_json::Value> =
                    serde_json::from_str(&body).map_err(|_| INVALID)?;
                for row in rows {
                    if !matches!(row["section"].as_str(), Some("comic" | "game" | "art")) {
                        continue;
                    }
                    let url = relative(base, &index, row["url"].as_str().ok_or(INVALID)?)?;
                    let title = row["title"].as_str().ok_or(INVALID)?;
                    result.push(chapter(work, local(base, &url)?, title.into(), None));
                }
                break;
            };
            let doc = Node::parse(&body)?;
            if C::ARCHIVE == Archive::Qc
                && doc
                    .select_first("title")?
                    .is_some_and(|title| title.text().trim() == "One moment, please...")
                && doc.select_first("#outer-container .throbber")?.is_some()
            {
                return Err("source.verification".into());
            }
            if C::ARCHIVE == Archive::Mega
                && !doc
                    .select("div.content h2")?
                    .iter()
                    .any(|n| n.text().contains("Comics by Date"))
            {
                return Err(INVALID.into());
            }
            for link in doc.select(selector)? {
                let mut title = link.text();
                let raw = match C::ARCHIVE {
                    Archive::Blastwave => {
                        let value = link.attr("value").ok_or(INVALID)?;
                        if value.parse::<u32>().is_err() {
                            continue;
                        }
                        format!("/index.php?nro={value}")
                    }
                    Archive::Gunner => {
                        let value = link.attr("value").ok_or(INVALID)?;
                        if value.parse::<u32>().is_err() {
                            continue;
                        }
                        title = format!("{title} ({value})");
                        format!("/?p={value}")
                    }
                    Archive::Egs => {
                        let value = link.attr("value").ok_or(INVALID)?;
                        if !value.starts_with(&format!("{work}/")) {
                            continue;
                        }
                        if let Some((_, label)) = title.split_once(" - ") {
                            title = label.to_owned();
                        }
                        format!("/{value}")
                    }
                    Archive::Swords => {
                        title = link.select_first("strong")?.ok_or(INVALID)?.text();
                        link.attr("href").ok_or(INVALID)?
                    }
                    _ => link.attr("href").ok_or(INVALID)?,
                };
                let path = local(base, &relative(base, &index, &raw)?)?;
                if !seen.insert(path.clone()) {
                    continue;
                }
                let number = match C::ARCHIVE {
                    Archive::Existential | Archive::Mega => path.rsplit('/').next(),
                    Archive::Blastwave | Archive::Gunner | Archive::Qc => path.rsplit('=').next(),
                    Archive::Oots => path
                        .rsplit_once("oots")
                        .and_then(|(_, s)| s.strip_suffix(".html")),
                    Archive::Dark => title
                        .split_once("Dark Science #")
                        .and_then(|(_, s)| s.split_whitespace().next()),
                    _ => None,
                }
                .and_then(|s| s.parse().ok());
                result.push(chapter(work, path, title, number));
            }
            let next = match C::ARCHIVE {
                Archive::Elan => "a.next",
                Archive::Dark => "#nav-below .nav-previous > a",
                _ => break,
            };
            let Some(a) = doc.select_first(next)? else {
                break;
            };
            index = local(
                base,
                &relative(base, &index, &a.attr("href").ok_or(INVALID)?)?,
            )?;
        }
        if result.is_empty() {
            return Err(INVALID.into());
        }
        if matches!(
            C::ARCHIVE,
            Archive::Qc | Archive::Existential | Archive::Dark | Archive::Loading | Archive::Egs
        ) {
            result.reverse();
        }
        if C::ARCHIVE == Archive::Blastwave {
            result.sort_by(|(a, _), (b, _)| {
                a.number
                    .unwrap_or_default()
                    .total_cmp(&b.number.unwrap_or_default())
            });
        }
        Ok(result)
    }
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn browse(&self, _: &str, query: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let query = query.to_lowercase();
        let books = self
            .works()
            .into_iter()
            .filter(|b| page == 1 && b.title.to_lowercase().contains(&query))
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let item = self
            .works()
            .into_iter()
            .find(|b| b.key == key)
            .ok_or(DENIED)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description: Some(C::site().description.into()),
            genres: vec![],
            status: (!matches!(C::ARCHIVE, Archive::Swords | Archive::Blastwave))
                .then(|| "Ongoing".into()),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(self.index(key)?.into_iter().map(|(item, _)| item).collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let (_, path) = self
            .index(work)?
            .into_iter()
            .find(|(c, _)| c.key == key)
            .ok_or(DENIED)?;
        let base = C::site().base();
        let doc = Node::parse(&get(&format!("{base}{path}"))?)?;
        let mut pages = vec![];
        for img in doc.select(C::IMAGES)? {
            pages.push(relative(base, &path, &img.attr("src").ok_or(INVALID)?)?);
            if matches!(
                C::ARCHIVE,
                Archive::Dark
                    | Archive::Swords
                    | Archive::Blastwave
                    | Archive::Loading
                    | Archive::Oots
            ) {
                break;
            }
        }
        Ok(pages)
    }
}

impl<C: Config> Family<C> {
    /// Pair fresh archive rows with their validated local paths, before they
    /// are reduced to the public chapter list.
    pub fn chapters_with_paths(&self, work: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
        self.index(work)
    }

    /// Read a single image at the local path carried by a fresh archive row.
    pub fn first_image_at(&self, path: &str) -> ResultOf<String> {
        let base = C::site().base();
        let url = format!("{base}{path}");
        let path = local(base, &url)?;
        let doc = Node::parse(&get(&url)?)?;
        let image = doc.select_first(C::IMAGES)?.ok_or(INVALID)?;
        relative(base, &path, &image.attr("src").ok_or(INVALID)?)
    }
}

/// Reuse the validated path from the fresh index for a single-image resolve.
/// Normal chapter reads still fetch the archive to validate membership.
#[derive(Default)]
pub struct ListedSingleImage<C: Config> {
    archive: Family<C>,
    paths: std::cell::RefCell<std::collections::HashMap<String, String>>,
}

impl<C: Config> Reader for ListedSingleImage<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        self.archive.browse(listing, query, page, filters)
    }

    fn details(&self, work: &str) -> ResultOf<BookDetails> {
        self.archive.details(work)
    }

    fn chapters(&self, work: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut paths = self.paths.borrow_mut();
        paths.clear();
        Ok(self
            .archive
            .chapters_with_paths(work)?
            .into_iter()
            .map(|(item, path)| {
                paths.insert(item.key.clone(), path);
                item
            })
            .collect())
    }

    fn images(&self, work: &str, chapter: &str) -> ResultOf<Vec<String>> {
        self.archive.images(work, chapter)
    }

    fn listed_pages(
        &self,
        _: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let path = self.paths.borrow_mut().remove(&chapter.key).ok_or(DENIED)?;
        Ok(vec![(self.archive.first_image_at(&path)?, None)])
    }
}
