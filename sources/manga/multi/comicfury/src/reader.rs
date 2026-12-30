use super::SITE;
use mihon_illustrated::{links::absolute, *};
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component, templates::catalog::Select,
};
use std::collections::HashSet;

#[derive(Default)]
pub struct Provider;

// The two upstream "other" registrations have different catalogs.
const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("All languages", "all"),
        ("English", "en"),
        ("Español", "es"),
        ("Português (Brasil)", "pt-BR"),
        ("Deutsch", "de"),
        ("Français", "fr"),
        ("Italiano", "it"),
        ("Polski", "pl"),
        ("日本語", "ja"),
        ("中文", "zh"),
        ("Русский", "ru"),
        ("Suomi", "fi"),
        ("Other", "other"),
        ("No text", "notext"),
    ],
};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Relevance", "0"),
        ("Popularity", "1"),
        ("Last Update", "2"),
    ],
};
const UPDATED: Select<'static> = Select {
    id: "lastupdate",
    label: "Last updated",
    options: &[
        ("All Time", "0"),
        ("This Week", "1"),
        ("This Month", "2"),
        ("This Year", "3"),
        ("Completed Only", "4"),
    ],
};
// ComicFury.kt maps checked to zero and unchecked to one.
const COMPLETED: Select<'static> = Select {
    id: "completed",
    label: "Comic completed",
    options: &[("All", "1"), ("Completed only", "0")],
};

fn tags(filters: &[FilterValue]) -> ResultOf<String> {
    let mut fields = filters.iter().filter(|f| f.id == "tags");
    let Some(field) = fields.next() else {
        return Ok(String::new());
    };
    if fields.next().is_some()
        || field.value.len() > 256
        || field.value.chars().any(char::is_control)
    {
        return Err("source.invalid".into());
    }
    Ok(field
        .value
        .split(',')
        .map(|tag| encode_query_component(tag.trim()))
        .collect::<Vec<_>>()
        .join(","))
}

fn document(route: &str) -> ResultOf<Node> {
    let body = get(&SITE.image(route)?)?;
    let doc = Node::parse(&body)?;
    if doc
        .select_first("input[name=proceed],form[action*='login'],input[type=password]")?
        .is_some()
        || doc
            .select_first("title")?
            .is_some_and(|n| n.text().to_ascii_lowercase().contains("content warning"))
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

fn atom(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn profile(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, route) = key.split_once('/').ok_or(DENIED)?;
    let (script, slug) = route.split_once('/').ok_or(DENIED)?;
    if !LANGUAGE.options.iter().any(|(_, code)| *code == lang)
        || !script.strip_suffix(".php").is_some_and(atom)
        || !atom(slug)
    {
        return Err(DENIED.into());
    }
    Ok((script, slug))
}

fn reader_route(root: &str, current: &str, href: &str, index: bool) -> ResultOf<String> {
    let url = if href.starts_with('?') {
        format!(
            "{}{}{}",
            SITE.base(),
            current.split('?').next().ok_or(DENIED)?,
            href
        )
    } else {
        absolute(&SITE, current, href)?
    };
    let route = url.strip_prefix(SITE.base()).ok_or(DENIED)?;
    let (path, query) = route
        .split_once('?')
        .map_or((route, None), |(p, q)| (p, Some(q)));
    if !path.strip_prefix(root).is_some_and(|s| {
        !s.is_empty() && s.len() <= 160 && s.trim_end_matches('/').split('/').all(atom)
    }) || query.is_some_and(|q| {
        !index
            || !q
                .strip_prefix("page=")
                .is_some_and(|n| n.parse::<u32>().is_ok_and(|v| v > 0))
    }) {
        return Err(DENIED.into());
    }
    Ok(route.to_owned())
}

fn text(root: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(root
        .select_first(selector)?
        .map(|n| n.text().trim().to_owned())
        .filter(|s| !s.is_empty()))
}

struct Archive<'a> {
    work: &'a str,
    root: String,
    visited: HashSet<String>,
    keys: HashSet<String>,
    chapters: Vec<ChapterItem>,
}

impl Archive<'_> {
    fn collect(&mut self, route: String, heading: Option<&str>) -> ResultOf<()> {
        if !self.visited.insert(route.clone()) {
            return Err(INVALID.into());
        }
        // Reserve one request for the selected strip. Never publish a truncated index.
        if self.visited.len() > 3 {
            return Err(LIMIT.into());
        }
        let doc = document(&route)?;
        // Standalone strips can bracket a volume. Expand each volume in place
        // before assigning ordinal numbers and reversing the complete archive.
        for row in doc.select("a[href]")? {
            if row.select_first("div.archive-chapter")?.is_some() {
                if heading.is_some() {
                    return Err(INVALID.into());
                }
                let title = text(&row, ".archive-chapter-title")?.unwrap_or_else(|| row.text());
                let child =
                    reader_route(&self.root, &route, &row.attr("href").ok_or(INVALID)?, true)?;
                self.collect(child, Some(&title))?;
            } else if row.select_first("div.archive-comic")?.is_some() {
                let path =
                    reader_route(&self.root, &route, &row.attr("href").ok_or(INVALID)?, false)?;
                let name = text(&row, ".archive-comic-title")?.ok_or(INVALID)?;
                let mut key = chapter_key(self.work, path.trim_start_matches('/'));
                if key.ends_with('/') {
                    key.push('~');
                }
                if key.len() > 256 {
                    return Err(LIMIT.into());
                }
                if !self.keys.insert(key.clone()) {
                    return Err(INVALID.into());
                }
                if self.chapters.len() >= 2048 {
                    return Err(LIMIT.into());
                }
                let title = match heading {
                    Some(h) => format!("{h} - {name}"),
                    None => name,
                };
                self.chapters.push(ChapterItem {
                    key,
                    title,
                    number: Some(self.chapters.len() as f32),
                    date_upload: None,
                });
            }
        }
        let links = doc.select("span.vfpagecurrent + a.vfpage[href]")?;
        let mut next = None;
        for link in links {
            let path = reader_route(&self.root, &route, &link.attr("href").ok_or(INVALID)?, true)?;
            if next.as_ref().is_some_and(|other| other != &path) || self.visited.contains(&path) {
                return Err(INVALID.into());
            }
            next = Some(path);
        }
        if let Some(path) = next {
            // Keep a volume heading on that volume's own consecutive pages.
            // Preserve ordinary path links where no page parameter is present.
            if let Some((dest, number)) = path.split_once("?page=") {
                let (current, n) = route.split_once("?page=").unwrap_or((&route, "1"));
                let expected = n
                    .parse::<u32>()
                    .ok()
                    .and_then(|v| v.checked_add(1))
                    .ok_or(DENIED)?;
                if dest != current || number != expected.to_string() {
                    return Err(DENIED.into());
                }
            }
            self.collect(path, heading)?;
        }
        Ok(())
    }
}

fn picture(node: &Node, path: &str) -> ResultOf<String> {
    let raw = ["data-src", "src"]
        .into_iter()
        .filter_map(|name| node.attr(name))
        .find(|s| !s.is_empty() && !s.starts_with("data:"))
        .ok_or(INVALID)?;
    absolute(&SITE, path, &raw)
}

fn pages(key: &str) -> ResultOf<Vec<String>> {
    let (_, path) = key.split_once("/chapter/").ok_or(DENIED)?;
    let path = path.strip_suffix('~').unwrap_or(path);
    let doc = document(&format!("/{path}"))?;
    // ComicFury.kt scopes panels to the first strip. Infinite scroll may
    // preload the following strip and its notes in the same response.
    let images = if let Some(comic) = doc.select_first("div.is--comic-page")? {
        comic.select("div.is--image-segment div img")?
    } else {
        doc.select("img#comicimage")?
    };
    if images.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    if images.len() > 512 {
        return Err(LIMIT.into());
    }
    images
        .into_iter()
        .map(|n| {
            let url = picture(&n, path)?;
            if url.contains('?') {
                return Err(DENIED.into());
            }
            Ok(url)
        })
        .collect()
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        match key.split('/').next() {
            Some("notext") => "other",
            Some("all") | None => "multi",
            Some(lang) => lang,
        }
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            LANGUAGE.definition(),
            FilterDef::Text {
                id: "tags".into(),
                label: "Tags".into(),
            },
            SORT.definition(),
            UPDATED.definition(),
            COMPLETED.definition(),
        ]
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(filters)?.unwrap_or("all");
        let site_lang = if lang == "pt-BR" { "pt" } else { lang };
        let sort = match listing {
            "popular" => "1",
            "latest" => "2",
            "search" => SORT.selected(filters)?.unwrap_or("0"),
            _ => return Err(UNSUPPORTED.into()),
        };
        let query = encode_query_component(query);
        let tags = tags(filters)?;
        let updated = UPDATED.selected(filters)?.unwrap_or("0");
        let completed = COMPLETED.selected(filters)?.unwrap_or("1");
        // Keep the existing restrictive content flags for every search.
        let path = format!(
            "/search.php?query={query}&page={page}&language={site_lang}&tags={tags}&sort={sort}&lastupdate={updated}&completed={completed}&fv=0&fn=0&fl=0&fs=0"
        );
        let doc = document(&path)?;
        let mut books = Vec::new();
        let mut seen = HashSet::new();
        for result in doc.select("div.webcomic-result")? {
            let Some(anchor) = result.select_first("div.webcomic-result-avatar a[href]")? else {
                continue;
            };
            let href = anchor.attr("href").ok_or(INVALID)?;
            let Ok(url) = absolute(&SITE, &path, &href) else {
                continue;
            };
            let Some(route) = url.strip_prefix(SITE.base()) else {
                continue;
            };
            let Some((script, slug)) = route.split_once("?url=") else {
                continue;
            };
            let key = format!("{lang}{script}/{slug}");
            if !route.starts_with('/') || profile(&key).is_err() {
                continue;
            }
            let Some(title) = result
                .select_first("div.webcomic-result-title")?
                .and_then(|n| n.attr("title"))
                .filter(|s| !s.trim().is_empty())
            else {
                continue;
            };
            if !seen.insert(key.clone()) {
                continue;
            }
            let cover_url = anchor
                .select_first("img")?
                .and_then(|node| picture(&node, &path).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("div.search-next-page")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (script, slug) = profile(key)?;
        let doc = document(&format!("/{script}?url={slug}"))?;
        let title = text(&doc, "h1")?.or(text(&doc, "title")?).ok_or(INVALID)?;
        let mut genres = Vec::new();
        if doc.select_first("div.description-tags")?.is_some() {
            genres.extend(
                doc.select("div.description-tags > *")?
                    .into_iter()
                    .map(|n| n.text()),
            );
        } else {
            for info in doc.select("div.authorinfo")? {
                if info.text().contains("Genre") {
                    genres.extend(info.select("a")?.into_iter().map(|n| n.text()));
                }
            }
        }
        let authors = doc
            .select("a.authorname")?
            .into_iter()
            .map(|n| n.text().trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        Ok(BookDetails {
            key: key.into(),
            title,
            author: (!authors.is_empty()).then_some(authors),
            description: text(&doc, "div.username-and-title em")?,
            genres,
            cover_url: doc
                .select_first("meta[property='og:image']")?
                .and_then(|m| m.attr("content"))
                .and_then(|raw| absolute(&SITE, script, &raw).ok()),
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, slug) = profile(key)?;
        let mut archive = Archive {
            work: key,
            root: format!("/read/{slug}/"),
            visited: HashSet::new(),
            keys: HashSet::new(),
            chapters: Vec::new(),
        };
        archive.collect(format!("{}archive", archive.root), None)?;
        if archive.chapters.is_empty() {
            return Err(UNSUPPORTED.into());
        }
        archive.chapters.reverse();
        Ok(archive.chapters)
    }
    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        pages(key)
    }
    fn listed_pages(
        &self,
        _work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(pages(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}
