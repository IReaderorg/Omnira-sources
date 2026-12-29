//! Public page-list formats from Keiyoushi src/en/{hentaikisu,hentaiforce,
//! manhwaread} at 79b9d048914d, Apache-2.0. No script execution.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::marker::PhantomData;

// Only UTF-8 URL lists or JSON. Reject noncanonical tails and binary responses.
pub fn text64(raw: &str) -> ResultOf<String> {
    if raw.len() > 1024 * 1024 {
        return Err(LIMIT.into());
    }
    let mut bytes = vec![];
    let (mut tail, mut bits, mut pad) = (0u16, 0u8, 0usize);
    for c in raw.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c == b'=' {
            pad += 1;
            continue;
        }
        if pad != 0 {
            return Err(INVALID.into());
        }
        let n = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(INVALID.into()),
        };
        tail = (tail << 6) | u16::from(n);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((tail >> bits) as u8);
            tail &= (1 << bits) - 1;
        }
    }
    if bytes.is_empty() || bits == 6 || tail != 0 || (pad != 0 && pad != usize::from(bits / 2)) {
        return Err(INVALID.into());
    }
    String::from_utf8(bytes).map_err(|_| INVALID.into())
}
pub fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}
pub fn document(site: &Site, p: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{p}", site.base()))?)
}
pub fn assigned(raw: &str, name: &str) -> Option<String> {
    for (idx, _) in raw.match_indices(name) {
        if raw[..idx].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
            continue;
        }
        if let Some(tail) = raw[idx + name.len()..].trim_start().strip_prefix('=') {
            return Some(tail.trim_start().chars().take(1024 * 1024).collect());
        }
    }
    None
}
pub trait Config: Default {
    const FORCE: bool;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Gallery<C: Config>(PhantomData<C>);
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Latest", ""),
        ("Popular", "popular"),
        ("Relevant", "relevant"),
    ],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("Any", ""),
        ("Manga", "manga"),
        ("Doujin", "doujin"),
        ("Comic", "comic"),
        ("CG Hentai", "cg-hentai"),
        ("Image Western Set", "image-western-set"),
    ],
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("Any", ""),
        ("English", "english"),
        ("Japanese", "japanese"),
        ("Chinese", "chinese"),
        ("Korean", "korean"),
        ("Spanish", "spanish"),
        ("Speechless", "speechless"),
    ],
};
fn path<C: Config>(key: &str) -> ResultOf<String> {
    let id = key.parse::<u64>().map_err(|_| DENIED)?;
    if !C::site().nsfw {
        return Err(DENIED.into());
    }
    Ok(if C::FORCE {
        format!("view/{id}")
    } else {
        format!("g/{id}")
    })
}
fn listing(site: &Site, list: &str, q: &str, p: u32, fields: &[FilterValue]) -> ResultOf<String> {
    let sort = if list == "popular" {
        "popular"
    } else if list == "latest" {
        ""
    } else {
        SORT.selected(fields)?.unwrap_or("")
    };
    let mut route = if let Some(path) = q.strip_prefix(&format!("{}/", site.base())) {
        safe_path(path)?;
        let seg: Vec<_> = path.trim_end_matches('/').split('/').collect();
        if seg.len() < 2
            || !matches!(
                seg[0],
                "tag" | "artist" | "parody" | "character" | "language" | "category"
            )
        {
            return Err(DENIED.into());
        }
        let len = if seg.get(2) == Some(&"popular") { 3 } else { 2 };
        seg[..len].join("/")
    } else if !q.is_empty() {
        let mut url = format!("search?q={}", enc(q));
        if !sort.is_empty() {
            url.push_str(&format!("&sort={sort}"));
        }
        if p > 1 {
            url.push_str(&format!("&page={p}"));
        }
        return Ok(url);
    } else {
        let mut prefix = String::new();
        if list == "search" {
            for filter in [CATEGORY, LANG] {
                if let Some(value) = filter.selected(fields)?.filter(|v| !v.is_empty()) {
                    prefix = format!("{}/{value}", filter.id);
                    break;
                }
            }
        }
        if sort == "popular" {
            if prefix.is_empty() {
                prefix = "language/english".into();
            }
            prefix.push_str("/popular");
        }
        prefix
    };
    if p > 1 {
        if route.is_empty() {
            route.push_str("page");
        }
        route.push_str(&format!("/{p}"));
    }
    Ok(route)
}
fn decode<C: Config>(doc: &Node) -> ResultOf<Vec<String>> {
    let site = C::site();
    for node in doc.select("script")? {
        let raw = node.outer_html();
        let Some(rhs) = assigned(&raw, if C::FORCE { "readerPages" } else { "la" }) else {
            continue;
        };
        if !C::FORCE {
            let payload = rhs
                .strip_prefix('\'')
                .and_then(|s| s.split_once('\''))
                .ok_or(INVALID)?
                .0;
            return text64(payload)?
                .split(',')
                .map(|s| site.image(s.trim()))
                .collect();
        }
        let payload = rhs
            .strip_prefix("JSON.parse(atob(\"")
            .and_then(|s| s.split_once('"'))
            .ok_or(INVALID)?
            .0;
        let data = json(&text64(payload)?)?;
        let template = data["baseUriImg"].as_str().ok_or(INVALID)?;
        if !template.contains("%c") || !template.contains("%s") || template.len() > 2048 {
            return Err(INVALID.into());
        }
        let mut ordered = std::collections::BTreeMap::new();
        for (key, v) in data["pages"].as_object().ok_or(INVALID)? {
            let index = key.parse::<u32>().map_err(|_| INVALID)?;
            let dir = v["l"].as_str().ok_or(INVALID)?;
            let file = v["f"].as_str().ok_or(INVALID)?;
            if dir.len() + file.len() > 1024
                || template.matches("%c").count() != 1
                || template.matches("%s").count() != 1
                || dir.contains("%s")
            {
                return Err(INVALID.into());
            }
            let url = template.replace("%c", dir).replace("%s", file);
            if ordered.insert(index, site.image(&url)?).is_some() {
                return Err(INVALID.into());
            }
        }
        return Ok(ordered.into_values().collect());
    }
    Err(INVALID.into())
}
impl<C: Config> Reader for Gallery<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        if C::FORCE {
            vec![SORT.definition(), CATEGORY.definition(), LANG.definition()]
        } else {
            vec![]
        }
    }
    fn browse(&self, list: &str, q: &str, p: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let site = self.site();
        if p == 0 {
            return Err(INVALID.into());
        }
        let mut books = vec![];
        if !C::FORCE && list == "popular" {
            let data = json(&get(&format!(
                "{}/backend/infinite.index.php?p={p}",
                site.base()
            ))?)?;
            for v in data.as_array().ok_or(INVALID)? {
                let key = v["id"].as_str().ok_or(INVALID)?;
                path::<C>(key)?;
                books.push(BookItem {
                    key: key.into(),
                    title: v["title"].as_str().ok_or(INVALID)?.into(),
                    author: None,
                    cover_url: v["img"].as_str().and_then(|s| site.image(s).ok()),
                });
            }
            return Ok(BookPage {
                has_next_page: !books.is_empty(),
                books,
            });
        }
        let (url, sel, prefix) = if C::FORCE {
            if let Some(id) = q.strip_prefix(&format!("{}/view/", site.base())) {
                let b = self.details(id.split('/').next().ok_or(DENIED)?)?;
                return Ok(BookPage {
                    books: vec![BookItem {
                        key: b.key,
                        title: b.title,
                        cover_url: b.cover_url,
                        author: b.author,
                    }],
                    has_next_page: false,
                });
            }
            (
                listing(site, list, q, p, f)?,
                ".listing-galleries-container .gallery",
                "view/",
            )
        } else {
            (format!("search?s={}", enc(q)), "div.book-list a", "g/")
        };
        let d = document(site, &url)?;
        for card in d.select(sel)? {
            let (href, title, cover) = if C::FORCE {
                let Some(a) = card.select_first(".gallery-name a[href*='/view/']")? else {
                    continue;
                };
                (
                    a.attr("href"),
                    a.text(),
                    card.select_first(".gallery-thumb img")?,
                )
            } else {
                let Some(name) = card.select_first("div.book-description p")? else {
                    continue;
                };
                (
                    card.attr("href"),
                    name.text(),
                    card.select_first("img.lozad")?,
                )
            };
            let raw = links::path(site, &url, &href.ok_or(INVALID)?)?;
            let key = raw
                .strip_prefix(prefix)
                .ok_or(DENIED)?
                .split('/')
                .next()
                .ok_or(DENIED)?;
            path::<C>(key)?;
            let cover_url = cover.and_then(|n| n.attr("data-src")).and_then(|s| {
                links::absolute(
                    site,
                    &url,
                    &if C::FORCE {
                        s.replace("-thumb.", "-cover.")
                    } else {
                        s
                    },
                )
                .ok()
            });
            books.push(BookItem {
                key: key.into(),
                title,
                author: None,
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: C::FORCE && d.select_first(".pagination a[rel=next]")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let p = path::<C>(key)?;
        let d = document(self.site(), &p)?;
        let (head, cover, attr, links) = if C::FORCE {
            (
                "#gallery-main-info h1",
                "#gallery-main-cover img",
                "data-src",
                "a.tag-btn",
            )
        } else {
            ("div#info h1", "div#cover img", "src", "span.tags a.tag")
        };
        let mut genres = vec![];
        let mut author = None;
        for row in d.select(".tag-container")? {
            let text = row.text();
            let label = text.split(':').next().unwrap_or("").trim();
            if matches!(label, "Category" | "Categories" | "Tags") {
                genres.extend(row.select(links)?.iter().map(|v| v.text()));
            }
            if label == "Group" {
                author = row.select_first("span.tags")?.map(|v| v.text());
            }
            if label == "Artists" {
                author = Some(
                    row.select(links)?
                        .iter()
                        .map(|v| v.text())
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first(head)?.ok_or(INVALID)?.text(),
            author,
            genres,
            description: None,
            status: Some("Completed".into()),
            cover_url: d
                .select_first(cover)?
                .and_then(|v| links::absolute(self.site(), &p, &v.attr(attr)?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter".into(),
            number: Some(1.),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "1") {
            return Err(DENIED.into());
        }
        self.details(key)?;
        let p = if C::FORCE {
            format!("view/{key}/1")
        } else {
            format!("read/{key}")
        };
        decode::<C>(&document(self.site(), &p)?)
    }
}
