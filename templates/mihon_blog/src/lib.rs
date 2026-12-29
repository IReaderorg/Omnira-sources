//! Keiyoushi src/all/everiaclub, everiaclubcom and misskon, 79b9d048914d.
//! Apache-2.0. See the NOTICE in each guest.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Club,
    Com,
    Miss,
}
use Mode::*;
pub trait Config: Default {
    fn site() -> &'static Site;
    const MODE: Mode;
    const CATEGORY: Select<'static>;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn photo(mode: Mode, n: &Node) -> Option<String> {
    let fields: &[&str] = match mode {
        Miss => &["data-src"],
        Club => &["data-lazy-src", "data-src", "src"],
        Com => &["data-original", "data-lazy-src", "data-src", "src"],
    };
    fields
        .iter()
        .find_map(|k| n.attr(k).filter(|v| !v.is_empty()))
}
fn blog<C: Config>(key: &str) -> ResultOf<Node> {
    if !C::site().nsfw || key.starts_with('/') || key.contains([':', '?']) || key.starts_with("wp-")
    {
        return Err(DENIED.into());
    }
    safe_path(key)?;
    Node::parse(&get(&format!("{}/{key}", C::site().base()))?)
}
fn pages(doc: &Node) -> ResultOf<u32> {
    let n = doc
        .select("div.page-link:first-of-type a.post-page-numbers")?
        .last()
        .and_then(|a| a.text().trim().parse().ok())
        .unwrap_or(1);
    if n == 0 || n > 512 {
        return Err(LIMIT.into());
    }
    Ok(n)
}
fn field<'a>(fields: &'a [FilterValue], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|f| f.id == key)
        .map(|f| f.value.trim())
        .filter(|v| !v.is_empty())
}
fn posts(site: &Site, page: u32, q: &str, fields: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = format!(
        "{}/wp-json/wp/v2/posts?page={page}&per_page=20&_embed=wp%3Afeaturedmedia",
        site.base()
    );
    if !q.is_empty() {
        url.push_str(&format!("&search={}", enc(q)));
    }
    for key in ["categories", "tags", "tags_exclude"] {
        if let Some(ids) = field(fields, key) {
            if ids.len() > 200 || !ids.split(',').all(|s| s.parse::<u32>().is_ok()) {
                return Err(INVALID.into());
            }
            url.push_str(&format!("&{key}={}", enc(ids)));
        }
    }
    let result = response(&url)?;
    let total = result
        .headers
        .iter()
        .find(|v| v.0.eq_ignore_ascii_case("x-wp-totalpages"))
        .and_then(|v| v.1.parse::<u32>().ok())
        .unwrap_or(0);
    let rows: Vec<Value> = serde_json::from_str(&result.body).map_err(|_| INVALID)?;
    let mut books = vec![];
    for row in rows {
        let key = links::path(site, "", row["link"].as_str().ok_or(INVALID)?)?;
        let title = Node::parse(row["title"]["rendered"].as_str().ok_or(INVALID)?)?.text();
        let cover_url = row["_embedded"]["wp:featuredmedia"][0]["source_url"]
            .as_str()
            .and_then(|s| site.image(s).ok());
        books.push(BookItem {
            key,
            title,
            cover_url,
            author: None,
        });
    }
    Ok(BookPage {
        books,
        has_next_page: page < total,
    })
}
fn append<C: Config>(key: &str, doc: &Node, out: &mut Vec<String>) -> ResultOf<()> {
    let selector = match C::MODE {
        Club => ".entry-content img:not(noscript img)",
        Com => ".mainleft img",
        Miss => "div.post-inner > div.entry > p > img",
    };
    for img in doc.select(selector)? {
        if out.len() >= 512 {
            return Err(LIMIT.into());
        }
        out.push(links::absolute(
            C::site(),
            key,
            &photo(C::MODE, &img).ok_or(INVALID)?,
        )?);
    }
    Ok(())
}
impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        let text = |id: &str, label: &str| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        };
        match C::MODE {
            Miss => vec![C::CATEGORY.definition()],
            Com => vec![text("tag", "Tag"), C::CATEGORY.definition()],
            Club => vec![
                text("categories", "Category IDs"),
                text("tags", "Included tag IDs"),
                text("tags_exclude", "Excluded tag IDs"),
            ],
        }
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let site = self.site();
        if !site.nsfw || page == 0 {
            return Err(DENIED.into());
        }
        let popular = listing == "popular";
        let fields = if listing == "search" { fields } else { &[] };
        let category = C::CATEGORY.selected(fields)?.filter(|s| !s.is_empty());
        let (route, cards) = match C::MODE {
            Club if !popular => return posts(site, page, q, fields),
            Club => (String::new(), ".wli_popular_posts-class li"),
            Com if popular => (String::new(), ".mainright li a"),
            Com => {
                let p = if let Some(t) = field(fields, "tag") {
                    format!("tags/{}/{page}", enc(t))
                } else if let Some(c) = category {
                    format!("{c}?page={page}")
                } else if !q.is_empty() {
                    format!("search/?keyword={}&page={page}", enc(q))
                } else {
                    format!("?page={page}")
                };
                (p, ".mainleft .leftp > a")
            }
            Miss => {
                let p = match listing {
                    "popular" => "top3/".into(),
                    "latest" => format!("page/{page}"),
                    _ => category
                        .map(|v| v.trim_start_matches('/').into())
                        .unwrap_or_else(|| format!("page/{page}/?s={}", enc(q))),
                };
                (p, "article.item-list")
            }
        };
        if !route.is_empty() {
            safe_path(&route)?;
        }
        let doc = Node::parse(&get(&format!("{}/{route}", site.base()))?)?;
        let mut books = vec![];
        for row in doc.select(cards)? {
            let (title, href) = match C::MODE {
                Com => (
                    row.select_first("img")?.ok_or(INVALID)?.attr("title"),
                    row.attr("href"),
                ),
                Club => (
                    row.select_first("h3")?.map(|n| n.text()),
                    row.select_first("h3 > a")?.and_then(|n| n.attr("href")),
                ),
                Miss => (
                    row.select_first(".post-box-title")?.map(|n| n.text()),
                    row.select_first(".post-box-title a")?
                        .and_then(|n| n.attr("href")),
                ),
            };
            let key = links::path(site, &route, &href.ok_or(INVALID)?)?;
            let cover_url = row
                .select_first(if C::MODE == Miss {
                    ".post-thumbnail img"
                } else {
                    "img"
                })?
                .and_then(|n| links::absolute(site, &route, &photo(C::MODE, &n)?).ok());
            books.push(BookItem {
                key,
                title: title.ok_or(INVALID)?,
                author: None,
                cover_url,
            });
        }
        let has_next_page = if popular || (C::MODE == Miss && category.is_some()) {
            false
        } else {
            let next = if C::MODE == Com {
                "li:has(span.current) + li > a"
            } else if listing == "latest" {
                ".current + a.page"
            } else {
                "div.content > div.pagination > span.current + a"
            };
            doc.select_first(next)?.is_some()
        };
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = blog::<C>(key)?;
        let (title, tags, images) = match C::MODE {
            Club => (
                doc.select_first(".entry-title")?.ok_or(INVALID)?.text(),
                ".post-tags > a",
                ".entry-content img",
            ),
            Com => {
                let title = doc
                    .select_first(".mainleft img")?
                    .and_then(|n| n.attr("title"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        key.trim_end_matches('/')
                            .rsplit('/')
                            .next()
                            .unwrap_or(key)
                            .into()
                    });
                (title, "div.end span ~ a > p.tags", ".mainleft img")
            }
            Miss => (
                doc.select_first("article > .post-inner .post-title")?
                    .ok_or(INVALID)?
                    .text(),
                "article > .post-inner .post-tag > a",
                ".entry img",
            ),
        };
        let cover_url = doc
            .select_first(images)?
            .and_then(|n| links::absolute(self.site(), key, &photo(C::MODE, &n)?).ok());
        Ok(BookDetails {
            key: key.into(),
            title,
            author: None,
            description: None,
            cover_url,
            status: Some("Completed".into()),
            genres: doc.select(tags)?.iter().map(|n| n.text()).collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = blog::<C>(key)?;
        if C::MODE == Miss {
            return Ok((1..=pages(&doc)?)
                .map(|n| ChapterItem {
                    key: chapter_key(key, &n.to_string()),
                    title: format!("Page {n}"),
                    number: Some(n as f32),
                    date_upload: None,
                })
                .collect());
        }
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: "Gallery".into(),
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let doc = blog::<C>(key)?;
        let mut urls = vec![];
        if C::MODE == Miss {
            let n = part
                .strip_prefix(&chapter_key(key, ""))
                .and_then(|v| v.parse::<u32>().ok())
                .ok_or(DENIED)?;
            if n == 0 || n > pages(&doc)? {
                return Err(DENIED.into());
            }
            let p = format!("{}/{n}", key.trim_end_matches('/'));
            append::<C>(&p, &blog::<C>(&p)?, &mut urls)?;
        } else {
            if part != chapter_key(key, "gallery") {
                return Err(DENIED.into());
            }
            append::<C>(key, &doc, &mut urls)?;
            if C::MODE == Club {
                let mut seen = std::collections::BTreeSet::new();
                seen.insert(key.to_string());
                for a in doc.select(".page-links a.post-page-numbers")? {
                    let path = links::path(self.site(), key, &a.attr("href").ok_or(INVALID)?)?;
                    if !seen.insert(path.clone()) {
                        continue;
                    }
                    if seen.len() > 8 {
                        return Err(LIMIT.into());
                    }
                    append::<C>(&path, &blog::<C>(&path)?, &mut urls)?;
                }
            }
        }
        Ok(urls)
    }
}
