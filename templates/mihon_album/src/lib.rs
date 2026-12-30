//! Single-gallery readers. Keiyoushi extensions-source src/all/{jjcos,foamgirl,
//! junmeitu,photos18,simplycosplay} at 79b9d048914d, Apache-2.0. See guest notices.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::{collections::BTreeSet, marker::PhantomData};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Jj,
    Foam,
    Jun,
    Photos,
    Sets,
}
use Mode::*;
pub trait Config: Default {
    const MODE: Mode;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Album<C: Config>(PhantomData<C>);
#[macro_export]
macro_rules! album {
    ($mode:ident,$id:literal,$name:literal,$origin:literal,$latest:literal,$description:literal) => {
        #[derive(Default)]
        struct Config;
        impl mihon_album::Config for Config {
            const MODE: mihon_album::Mode = mihon_album::Mode::$mode;
            fn site() -> &'static mihon_illustrated::Site {
                &mihon_illustrated::Site {
                    id: $id,
                    name: $name,
                    origins: &[$origin],
                    lang: "multi",
                    kind: "manga",
                    direction: "ltr",
                    nsfw: true,
                    latest: $latest,
                    description: $description,
                }
            }
        }
        type Extension = mihon_illustrated::Guest<mihon_album::Album<Config>, 3>;
        omnira_source_sdk::export_extended_source!(Extension);
    };
}

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("beauty", "6"),
        ("handsome", "5"),
        ("news", "30"),
        ("street", "32"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("default", "index"), ("hot", "hot")],
};
const PHOTOS: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Trend", "views"),
        ("Latest", "created"),
        ("Popular", "hits"),
        ("Recommended", "score"),
        ("Best", "likes"),
    ],
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("简体中文", "zh-hans"), ("繁體中文", "zh-hant")],
};
const ORIGIN: Select<'static> = Select {
    id: "origin",
    label: "Show",
    options: &[("All", ""), ("Personas", "persona"), ("Archive", "legacy")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Latest", ""),
        ("Hot", "hot"),
        ("Most viewed", "most_viewed"),
        ("Top", "top"),
    ],
};

fn text(id: &str, label: &str) -> FilterDef {
    FilterDef::Text {
        id: id.into(),
        label: label.into(),
    }
}
fn field(fields: &[FilterValue], id: &str) -> Option<String> {
    fields
        .iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .filter(|v| !v.is_empty())
        .map(enc)
}
fn route<C: Config>(listing: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<String> {
    let search = listing == "search";
    let hot = listing == "popular";
    let fields = if search { f } else { &[] };
    let query = enc(q);
    Ok(match C::MODE {
        Jj => {
            let mut p = format!("api/index.html?page={page}");
            if !q.is_empty() {
                p.push_str(&format!("&query={query}"));
            }
            p
        }
        Foam => {
            if search {
                format!("page/{page}?post_type=post&s={query}")
            } else {
                format!("page/{page}")
            }
        }
        Jun => {
            let cat = CATEGORY.selected(fields)?.unwrap_or("6");
            let prefix = if !q.is_empty() {
                format!("search/{query}")
            } else if let Some(v) = field(fields, "tag") {
                format!("tags/{v}-{cat}")
            } else if let Some(v) = field(fields, "model") {
                format!("model/{v}")
            } else if let Some(v) = field(fields, "group") {
                format!("xzjg/{v}")
            } else {
                let name = CATEGORY
                    .options
                    .iter()
                    .find(|v| v.1 == cat)
                    .ok_or(INVALID)?
                    .0;
                let sort = if hot {
                    "hot"
                } else {
                    ORDER.selected(fields)?.unwrap_or("index")
                };
                format!("{name}/{sort}")
            };
            format!("{prefix}-{page}.html")
        }
        Photos => {
            let lang = if LANG.selected(f)? == Some("zh-hant") {
                ""
            } else {
                "zh-hans"
            };
            if search {
                let sort = PHOTOS.selected(fields)?.unwrap_or("views");
                let mut p = format!("{lang}?q={query}&page={page}&sort={sort}");
                if let Some(v) = field(fields, "category") {
                    p.push_str(&format!("&category_id={v}"));
                }
                p
            } else {
                let prefix = if lang.is_empty() { "" } else { "zh-hans/" };
                if hot {
                    format!("{prefix}sort/views?page={page}")
                } else {
                    format!("{prefix}?page={page}")
                }
            }
        }
        Sets => {
            let mut p = if let Some(url) = q.strip_prefix(&format!("{}/", C::site().base())) {
                safe_path(url)?;
                if !matches!(
                    url.split('/').next(),
                    Some("series" | "characters" | "personas" | "tags")
                ) {
                    return Err(DENIED.into());
                }
                url.to_string()
            } else if !q.is_empty() {
                format!("search?q={query}")
            } else {
                let sort = if hot {
                    "most_viewed"
                } else {
                    SORT.selected(fields)?.unwrap_or("")
                };
                let origin = ORIGIN.selected(fields)?.unwrap_or("");
                let mut p = "sets".to_string();
                if !sort.is_empty() {
                    p.push_str(&format!("?sort={sort}"));
                }
                if !origin.is_empty() {
                    p.push(if p.contains('?') { '&' } else { '?' });
                    p.push_str(&format!("origin={origin}"));
                }
                p
            };
            if page > 1 {
                p.push(if p.contains('?') { '&' } else { '?' });
                p.push_str(&format!("page={page}"));
            }
            p
        }
    })
}
fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}
fn html(site: &Site, p: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{p}", site.base()))?)
}
fn path<C: Config>(base: &str, href: &str) -> ResultOf<String> {
    let p = links::path(C::site(), base, href)?;
    if p.contains("/chapter/") || p.contains(':') || p.starts_with("wp-") {
        return Err(DENIED.into());
    }
    match C::MODE {
        Jj if !p.starts_with("post/") => Err(DENIED.into()),
        Sets if !p.starts_with("sets/") => Err(DENIED.into()),
        Jun if !p.ends_with(".html") => Err(DENIED.into()),
        _ => Ok(p),
    }
}
fn jj<C: Config>(p: &str, page: u32, q: &str) -> ResultOf<BookPage> {
    let site = C::site();
    let data = json(&get(&format!("{}/{p}", site.base()))?)?;
    let q = q.to_lowercase();
    let start = ((page - 1) as usize).checked_mul(20).ok_or(LIMIT)?;
    let filtered: Vec<_> = data["posts"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .filter(|v| {
            ["title", "content"].iter().any(|k| {
                v[*k]
                    .as_str()
                    .is_some_and(|s| s.to_lowercase().contains(&q))
            })
        })
        .collect();
    let mut books = vec![];
    for row in filtered.iter().skip(start).take(20) {
        let href = row["link"]
            .as_str()
            .ok_or(INVALID)?
            .trim()
            .split(['?', '#'])
            .next()
            .ok_or(INVALID)?
            .replace(' ', "%20");
        let key = path::<C>("", &href)?;
        let title = row["title"].as_str().ok_or(INVALID)?.trim();
        if title.is_empty() {
            return Err(INVALID.into());
        }
        books.push(BookItem {
            key,
            title: title.into(),
            author: None,
            cover_url: row["feature"].as_str().and_then(|v| site.image(v).ok()),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: filtered.len().saturating_sub(start) > 20,
    })
}
fn cards<C: Config>(p: &str) -> ResultOf<BookPage> {
    let site = C::site();
    let d = html(site, p)?;
    let (cards, title_sel, link_sel, attr, next) = match C::MODE {
        Foam => (
            ".update_area .i_list",
            "a.meta-title",
            "a",
            "data-original",
            "a.next",
        ),
        Jun => (".pic-list > ul > li", "p", "a", "src", "span + a + a"),
        Sets => ("a.th[href*='/sets/']", "h3", "", "srcset", "a[rel=next]"),
        Photos => (
            "#videos > *",
            ".card-body a",
            ".card-body a",
            "src",
            ".next:not(.disabled)",
        ),
        Jj => return Err(UNSUPPORTED.into()),
    };
    let mut books = vec![];
    for card in d.select(cards)? {
        let href = if link_sel.is_empty() {
            card.attr("href")
        } else {
            card.select_first(link_sel)?.and_then(|v| v.attr("href"))
        }
        .ok_or(INVALID)?;
        let key = path::<C>(p, &href)?;
        let title = card.select_first(title_sel)?.ok_or(INVALID)?.text();
        let author = if C::MODE == Sets {
            card.select_first(".nm")?.map(|n| n.text())
        } else {
            None
        };
        let cover_url = card
            .select_first("img")?
            .and_then(|n| n.attr(attr))
            .and_then(|s| {
                let raw = if C::MODE == Sets {
                    s.rsplit(',').next()?.split_whitespace().next()?
                } else {
                    s.as_str()
                };
                links::absolute(site, p, raw).ok()
            });
        books.push(BookItem {
            key,
            title,
            author,
            cover_url,
        });
    }
    Ok(BookPage {
        books,
        has_next_page: d.select_first(next)?.is_some(),
    })
}
fn script(n: &Node) -> ResultOf<String> {
    let h = n.outer_html();
    Ok(h.split_once('>')
        .and_then(|v| v.1.rsplit_once("</script>"))
        .ok_or(INVALID)?
        .0
        .to_string())
}
fn gallery(doc: &Node) -> ResultOf<Value> {
    for node in doc.select("script[type='application/ld+json']")? {
        let data = script(&node)?;
        if data.contains("\"ImageGallery\"") {
            return json(&data);
        }
    }
    Err(INVALID.into())
}
fn image_attr(img: &Node) -> ResultOf<String> {
    ["data-original", "data-src", "data-lazy-src", "src"]
        .iter()
        .find_map(|k| img.attr(k).filter(|v| !v.is_empty()))
        .ok_or_else(|| INVALID.into())
}
mod pages;
