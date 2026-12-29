//! Bounded EroMuse author stack and nested album reader.
//! Keiyoushi extensions-source 79b9d048914d lib-multisrc/eromuse and src/en/erofus.
//! Apache-2.0. See guest NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::{
    collections::{BTreeSet, VecDeque},
    marker::PhantomData,
};
pub trait Config: Default {
    fn site() -> &'static Site;
    const ROOT: &'static str;
    const TILE: &'static str;
    const THUMB: &'static str;
    const IMAGE: &'static str;
    const PICTURE: &'static str;
    const GROUPS: &'static [&'static str];
}
#[derive(Default)]
pub struct Muse<C: Config>(PhantomData<C>);
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort order",
    options: &[
        ("Viewed", "viewed"),
        ("Liked", "liked"),
        ("Date", "recent"),
        ("A-Z", "az"),
    ],
};
fn parts<C: Config>(path: &str) -> ResultOf<(bool, usize)> {
    safe_path(path)?;
    if path.contains(['?', ':']) || path.contains("/chapter/") {
        return Err(DENIED.into());
    }
    let tail = path
        .strip_prefix(C::ROOT)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?
        .trim_end_matches('/');
    let group = tail.split('/').next().ok_or(INVALID)?;
    if group.is_empty() {
        return Err(DENIED.into());
    }
    Ok((C::GROUPS.contains(&group), tail.split('/').count()))
}
fn path<C: Config>(doc: &str, a: &Node) -> ResultOf<String> {
    links::path(C::site(), doc, &a.attr("href").ok_or(INVALID)?)
}
fn picture<C: Config>(doc: &str, n: &Node) -> ResultOf<String> {
    let raw = n
        .attr("data-src")
        .or_else(|| n.attr("src"))
        .ok_or(INVALID)?;
    links::absolute(C::site(), doc, &raw)
}
fn page<C: Config>(p: &str) -> ResultOf<Node> {
    safe_path(p)?;
    let d = Node::parse(&get(&format!("{}/{p}", C::site().base()))?)?;
    if d.select_first(".members-only")?.is_some() {
        return Err("source.subscription".into());
    }
    Ok(d)
}
fn next(d: &Node, current: &str) -> ResultOf<Option<String>> {
    let Some(n) = d
        .select_first(".pagination span.current + span a")?
        .and_then(|a| a.text().parse::<u32>().ok())
    else {
        return Ok(None);
    };
    let (path, query) = current.split_once('?').unwrap_or((current, ""));
    if query.split('&').any(|s| s.starts_with("page=")) {
        let params = query
            .split('&')
            .map(|v| {
                if v.starts_with("page=") {
                    format!("page={n}")
                } else {
                    v.to_owned()
                }
            })
            .collect::<Vec<_>>();
        return Ok(Some(format!("{path}?{}", params.join("&"))));
    }
    let base = path.trim_end_matches('/');
    let root = base
        .rsplit_once('/')
        .filter(|v| v.1.parse::<u32>().is_ok())
        .map_or(base, |v| v.0);
    let suffix = if query.is_empty() {
        String::new()
    } else {
        format!("?{query}")
    };
    Ok(Some(format!("{root}/{n}{suffix}")))
}
fn stack<C: Config>(first: String, sort: &str, page_no: u32) -> ResultOf<BookPage> {
    let mut todo = vec![first];
    let mut seen = BTreeSet::new();
    let mut emitted = 0;
    while let Some(p) = todo.pop() {
        if seen.len() >= 7 || !seen.insert(p.clone()) {
            return Err(LIMIT.into());
        }
        let d = page::<C>(&p)?;
        if let Some(v) = next(&d, &p)? {
            todo.push(v);
        }
        let mut books = vec![];
        let mut folders = vec![];
        for a in d.select(C::TILE)? {
            let Ok(key) = path::<C>(&p, &a) else { continue };
            let Ok((many, depth)) = parts::<C>(&key) else {
                continue;
            };
            if depth < if many { 3 } else { 2 } {
                let suffix = if many && depth == 1 {
                    String::new()
                } else {
                    format!("?sort={sort}")
                };
                folders.push(format!("{key}{suffix}"));
            } else {
                books.push(BookItem {
                    key,
                    title: a.text(),
                    author: None,
                    cover_url: a
                        .select_first("img")?
                        .and_then(|n| picture::<C>(&p, &n).ok()),
                });
            }
        }
        todo.extend(folders.into_iter().rev());
        if books.is_empty() {
            continue;
        }
        emitted += 1;
        if emitted == page_no {
            return Ok(BookPage {
                books,
                has_next_page: !todo.is_empty(),
            });
        }
    }
    Ok(BookPage {
        books: vec![],
        has_next_page: false,
    })
}

type ChildLinks = Vec<(String, String)>;

fn links_and_images<C: Config>(d: &Node, p: &str) -> ResultOf<(ChildLinks, Vec<String>)> {
    let mut children = vec![];
    let mut images = vec![];
    for a in d.select(C::TILE)? {
        let Some(href) = a.attr("href") else { continue };
        let Some(img) = a.select_first("img")? else {
            continue;
        };
        if href.starts_with(&format!("/{}/", C::ROOT)) {
            let key = path::<C>(p, &a)?;
            parts::<C>(&key)?;
            children.push((key, a.text()));
        } else if href.contains(C::PICTURE) {
            images.push(picture::<C>(p, &img)?.replace(C::THUMB, C::IMAGE));
        }
    }
    Ok((children, images))
}
impl<C: Config> Reader for Muse<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            FilterDef::Text {
                id: "album".into(),
                label: "Album slug".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page_no: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let sort = match list {
            "popular" => "viewed",
            "latest" => "recent",
            _ => SORT.selected(f)?.unwrap_or("viewed"),
        };
        let root = C::ROOT;
        if let Some(key) = q.strip_prefix(&format!("{}/", C::site().base())) {
            let b = self.details(key)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let first = if list != "search" {
            format!("{root}/{}?sort={sort}&page=1", C::GROUPS[0])
        } else if !q.is_empty() {
            format!("?search={}&sort={sort}&page=1", enc(q))
        } else if let Some(raw) = f
            .iter()
            .find(|v| v.id == "album" && !v.value.trim().is_empty())
        {
            let slug = raw.value.trim();
            if slug.contains([':', '/', '?']) {
                return Err(DENIED.into());
            }
            format!("{root}/{slug}?sort={sort}&page=1")
        } else {
            format!("?sort={sort}&page=1")
        };
        stack::<C>(first, sort, page_no)
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (many, _) = parts::<C>(key)?;
        let d = page::<C>(key)?;
        let author = d
            .select_first(if many {
                "div.navigation-breadcrumb li:nth-child(5)"
            } else {
                "div.navigation-breadcrumb li:nth-child(3)"
            })?
            .map(|n| n.text());
        let title = d
            .select_first("title")?
            .ok_or(INVALID)?
            .text()
            .split(" | ")
            .next()
            .ok_or(INVALID)?
            .to_owned();
        let cover_url = d
            .select_first(&format!("{} img", C::TILE))?
            .and_then(|n| picture::<C>(key, &n).ok());
        let genres = d
            .select("div.album-tag-container a")?
            .iter()
            .map(|n| n.text())
            .collect();
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            cover_url,
            genres,
            status: None,
            description: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        parts::<C>(key)?;
        let mut out = vec![];
        let mut seen = BTreeSet::new();
        let mut current = Some(key.to_owned());
        while let Some(p) = current {
            if seen.len() >= 5 || !seen.insert(p.clone()) {
                return Err(LIMIT.into());
            }
            let d = page::<C>(&p)?;
            let (children, images) = links_and_images::<C>(&d, &p)?;
            if p == key && !images.is_empty() {
                out.insert(
                    0,
                    ChapterItem {
                        key: chapter_key(key, key),
                        title: "Chapter".into(),
                        number: None,
                        date_upload: None,
                    },
                );
            }
            for (child, title) in children {
                out.push(ChapterItem {
                    key: chapter_key(key, &child),
                    title,
                    number: None,
                    date_upload: None,
                });
            }
            current = next(&d, &p)?;
        }
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let path = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let mut todo = VecDeque::from([path.to_owned()]);
        let mut seen = BTreeSet::new();
        let mut out = vec![];
        while let Some(p) = todo.pop_front() {
            if seen.len() >= 6 || !seen.insert(p.clone()) {
                return Err(LIMIT.into());
            }
            let d = page::<C>(&p)?;
            let (children, images) = links_and_images::<C>(&d, &p)?;
            out.extend(images);
            todo.extend(children.into_iter().map(|row| row.0));
            if let Some(n) = next(&d, &p)? {
                todo.push_front(n);
            }
        }
        Ok(out)
    }
}
