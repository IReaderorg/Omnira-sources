//! Keiyoushi extensions-source 79b9d048914d src/all/{baobua,cosplaytele,thehentai}.
//! Public WordPress photo lists and gallery routes. Apache-2.0, see guest notices.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::{collections::BTreeSet, marker::PhantomData};
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Bao,
    Tele,
    Viewer,
}
use Kind::*;
pub trait Config: Default {
    fn site() -> &'static Site;
    const KIND: Kind;
}
#[derive(Default)]
pub struct Photos<C: Config>(PhantomData<C>);
const BAO: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Ao-yem", "Ao-yem"),
        ("Asia", "Asia"),
        ("Beauty", "beauty"),
        ("Bikini", "Bikini"),
        ("China", "China"),
        ("Cosplay", "Cosplay"),
        ("Japan", "Japan"),
        ("Nude", "Nude"),
        ("Sexy", "Sexy"),
        ("Top", "Top"),
        ("Tattoo", "tattoo"),
        ("Vietnam", "Vietnam"),
    ],
};
const TELE: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Cosplay Nude", "nude"),
        ("Cosplay Ero", "no-nude"),
        ("Cosplay", "cosplay"),
    ],
};
const VIEWER: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Hentai", "hentai"),
        ("Comics", "comics-hq"),
        ("Exclusive", "exclusivo"),
        ("Images", "imagens"),
        ("3D", "3d"),
    ],
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("Português", "pt-BR"), ("English", "en")],
};
const BAO_IMG: &str = "div.contentme a[href^='/img.html'] img";
const PAGES: &str = ".post_imgs .thumbnails a";
fn origin<C: Config>(lang: &str) -> ResultOf<Site> {
    let s = C::site();
    let origins = match (C::KIND, lang) {
        (Viewer, "pt-BR") => &s.origins[..1],
        (Viewer, "en") => &s.origins[1..],
        (Bao | Tele, "multi") => s.origins,
        _ => return Err(DENIED.into()),
    };
    Ok(Site { origins, ..*s })
}
fn doc(site: &Site, p: &str) -> ResultOf<Node> {
    Node::parse(&get(&site.image(&format!("/{p}"))?)?)
}
fn post<C: Config>(key: &str) -> ResultOf<(Site, &str, Node)> {
    let (lang, path) = key.split_once('/').ok_or(DENIED)?;
    let site = origin::<C>(lang)?;
    safe_path(path)?;
    if path.contains(['?', ':'])
        || path.starts_with("wp-")
        || path.starts_with('/')
        || path.contains("/chapter/")
        || matches!(
            path.split('/').next(),
            Some("category" | "tag" | "tags" | "page" | "search")
        )
    {
        return Err(DENIED.into());
    }
    let document = doc(&site, path)?;
    Ok((site, path, document))
}
fn photo<C: Config>(s: &Site, p: &str, raw: &str) -> ResultOf<String> {
    if C::KIND == Bao
        && let Some(tail) = raw.strip_prefix("https://i")
        && let Some((number, file)) = tail.split_once(".wp.com/")
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        return s.image(&format!(
            "https://{}",
            file.strip_suffix("?w=640").unwrap_or(file)
        ));
    }
    links::absolute(s, p, raw)
}
fn popular(s: &Site, page: u32) -> ResultOf<BookPage> {
    let offset = page.checked_mul(20).ok_or(LIMIT)?;
    let path = format!(
        "/wp-json/wordpress-popular-posts/v1/popular-posts?offset={offset}&limit=20&range=last7days&embed=true&_embed=wp%3Afeaturedmedia&_fields=title%2Clink%2C_embedded%2C_links.wp%3Afeaturedmedia"
    );
    let rows: Vec<Value> = serde_json::from_str(&ajax(s, &path)?).map_err(|_| INVALID)?;
    let mut books = vec![];
    for row in rows {
        let key = links::path(s, "", row["link"].as_str().ok_or(INVALID)?)?;
        books.push(BookItem {
            key: format!("multi/{key}"),
            title: row["title"]["rendered"].as_str().ok_or(INVALID)?.into(),
            cover_url: row["_embedded"]["wp:featuredmedia"][0]["source_url"]
                .as_str()
                .and_then(|v| s.image(v).ok()),
            author: None,
        });
    }
    Ok(BookPage {
        has_next_page: books.len() >= 20,
        books,
    })
}
fn route<C: Config>(p: u32, q: &str, f: &[FilterValue], path: Option<&str>) -> ResultOf<String> {
    let mut prefix = String::new();
    let mut page = p;
    if let Some(url) = path {
        let mut parts = url.trim_matches('/').split('/');
        let kind = parts.next().ok_or(DENIED)?;
        if !matches!(kind, "tag" | "category") {
            return Err(DENIED.into());
        }
        prefix = format!("{kind}/{}/", parts.next().ok_or(DENIED)?);
        if C::KIND == Viewer && parts.next() == Some("page") {
            let start = parts
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .ok_or(INVALID)?;
            page = start
                .checked_sub(1)
                .and_then(|v| v.checked_add(p))
                .ok_or(LIMIT)?;
        }
    }
    let q = enc(q);
    Ok(match C::KIND {
        Bao => {
            if !q.is_empty() {
                format!("search?q={q}&page={page}")
            } else {
                let cat = BAO.selected(f)?.unwrap_or("");
                if prefix.is_empty() && !cat.is_empty() {
                    prefix = format!("category/{cat}");
                }
                format!("{}?page={page}", prefix.trim_end_matches('/'))
            }
        }
        Tele => {
            let cat = TELE.selected(f)?.unwrap_or("");
            if prefix.is_empty() && !cat.is_empty() {
                prefix = format!("category/{cat}/");
            }
            let slash = if prefix.is_empty() { "/" } else { "" };
            let query = if q.is_empty() {
                String::new()
            } else {
                format!("?s={q}")
            };
            format!("{prefix}page/{page}{slash}{query}")
        }
        Viewer => {
            let cat = VIEWER.selected(f)?.unwrap_or("");
            if q.is_empty() && prefix.is_empty() && !cat.is_empty() {
                prefix = format!("category/{cat}/");
            }
            if page > 1 {
                prefix.push_str(&format!("page/{page}/"));
            }
            if !q.is_empty() {
                prefix.push_str(&format!("?s={q}"));
            }
            prefix
        }
    })
}
fn lists<C: Config>(s: &Site, lang: &str, url: &str) -> ResultOf<BookPage> {
    let d = doc(s, url)?;
    let mut books = vec![];
    if C::KIND == Viewer && d.select_first("h3 + #posts_list")?.is_some() {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let (cards, a, img) = match C::KIND {
        Tele => ("main div.box", "h5 a", "img"),
        Bao => (".thcovering-video", "a.denomination", "img.xld"),
        Viewer => ("#posts_list .gridPosts", "h3 a[href^='/']", ".img_cage img"),
    };
    for row in d.select(cards)? {
        if C::KIND == Viewer && row.select_first("a[href*='/category/videos/']")?.is_some() {
            continue;
        }
        let Some(link) = row.select_first(a)? else {
            continue;
        };
        let p = links::path(s, url, &link.attr("href").ok_or(INVALID)?)?;
        let cover_url = row
            .select_first(img)?
            .and_then(|n| n.attr("src"))
            .and_then(|v| photo::<C>(s, url, &v).ok());
        books.push(BookItem {
            key: format!("{lang}/{p}"),
            title: link.text(),
            cover_url,
            author: None,
        });
    }
    let has_next_page = match C::KIND {
        Bao => d.select_first("a.page-numbers.next")?.is_some(),
        Tele => d.select_first(".next.page-number")?.is_some(),
        Viewer => d
            .select(".pagination li:has(.current_page) ~ li > a")?
            .iter()
            .any(|n| n.text().chars().any(|c| c.is_ascii_digit())),
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}
fn viewer_date(d: &Node) -> ResultOf<Option<i64>> {
    let node = d
        .select_first(".info_first:has(.ico-update) + .info_second")?
        .or(d.select_first(".info_first:has(.ico-date) + .info_second")?);
    let Some(n) = node else { return Ok(None) };
    let s = n.text().to_lowercase();
    let mut fields = s.split_whitespace();
    let Some(day) = fields.next().and_then(|s| s.parse::<u8>().ok()) else {
        return Ok(None);
    };
    let Some(m) = fields.next() else {
        return Ok(None);
    };
    let Some(year) = fields.next() else {
        return Ok(None);
    };
    let Some(i) = [
        "jan", "feb fev", "mar", "apr abr", "may mai", "jun", "jul", "aug ago", "sep set",
        "oct out", "nov", "dec dez",
    ]
    .iter()
    .position(|v| v.split(' ').any(|x| x == m)) else {
        return Ok(None);
    };
    Ok(time::timestamp(&format!(
        "{year}-{:02}-{day:02}T03:00:00Z",
        i + 1
    )))
}
mod reader;
