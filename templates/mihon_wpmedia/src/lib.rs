//! WordPress REST readers adapted from Keiyoushi src/en/mangack,
//! src/all/{fourkhd,baramangaonline,gaoqingpao} 79b9d048914d, Apache-2.0.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::{collections::BTreeSet, marker::PhantomData};
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Mangack,
    Four,
    Bara,
    Gao,
}
use Mode::*;
pub trait Config: Default {
    const MODE: Mode;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Posts<C: Config>(PhantomData<C>);
const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[
        ("Any", ""),
        ("Chinese", "36"),
        ("English", "3"),
        ("Filipino", "716"),
        ("French", "63"),
        ("Hungarian", "786"),
        ("Indonesian", "471"),
        ("Italian", "502"),
        ("Japanese", "4"),
        ("Korean", "71"),
        ("Portuguese", "188"),
        ("Russian", "400"),
        ("Spanish", "61"),
        ("Swedish", "493"),
        ("Thai", "73"),
        ("Vietnamese", "127"),
    ],
};
const TYPES: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("Any", ""),
        ("3D", "151"),
        ("AI", "929"),
        ("Bisexual", "300"),
        ("CG/Art", "20"),
        ("Furry", "33"),
        ("Short Story", "213"),
        ("Softcore", "56"),
        ("Tentacles", "14"),
    ],
};
const FILTERS: [Select<'static>; 3] = [
    Select {
        id: "comic-type",
        label: "Type",
        options: &[
            ("Any", ""),
            ("Manga", "30"),
            ("Manhua", "31"),
            ("Manhwa", "32"),
            ("OEL", "1305"),
        ],
    },
    Select {
        id: "manga-status",
        label: "Status",
        options: &[
            ("Any", ""),
            ("Ongoing", "34"),
            ("Completed", "35"),
            ("Hiatus", "347"),
            ("Updating", "839"),
        ],
    },
    Select {
        id: "orderby",
        label: "Sort by",
        options: &[
            ("Date posted", "date"),
            ("Date updated", "modified"),
            ("Title", "title"),
            ("Slug", "slug"),
        ],
    },
];
fn text(id: &str, label: &str) -> FilterDef {
    FilterDef::Text {
        id: id.into(),
        label: label.into(),
    }
}
fn field<'a>(f: &'a [FilterValue], id: &str) -> &'a str {
    f.iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .unwrap_or("")
}
fn response_json(raw: &str) -> ResultOf<Value> {
    serde_json::from_str(raw).map_err(|_| INVALID.into())
}
fn api(site: &Site, path: &str) -> ResultOf<Value> {
    response_json(&get(&format!("{}/wp-json/wp/v2/{path}", site.base()))?)
}
fn id(raw: &str) -> ResultOf<u64> {
    raw.parse().map_err(|_| DENIED.into())
}
fn key_manga(site: &Site, raw: &str) -> ResultOf<String> {
    let path = links::path(site, "", raw)?;
    let key = path
        .strip_prefix("manga/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    safe_path(key)?;
    if key.contains('/') {
        return Err(DENIED.into());
    }
    Ok(key.into())
}
fn doc(key: &str, site: &Site) -> ResultOf<(Node, Option<i64>)> {
    key_manga(site, &format!("/manga/{key}/"))?;
    let result = response(&format!("{}/manga/{key}/", site.base()))?;
    Ok((Node::parse(&result.body)?, time::origin_date(&result).ok()))
}
fn post<C: Config>(key: &str) -> ResultOf<Value> {
    let site = C::site();
    let n = id(key)?;
    let row = match C::MODE {
        Four => response_json(&get(&format!(
            "{}/index.php?rest_route=%2Fwp%2Fv2%2Fposts%2F{n}&_embed=1",
            site.base()
        ))?)?,
        Bara | Gao => {
            let fields = if C::MODE == Bara {
                "id,title,date_gmt,yoast_head_json.og_image,_links.wp:term,_embedded"
            } else {
                "id,title,content,date_gmt,_links.wp:term,_embedded"
            };
            api(
                site,
                &format!("posts/{n}?_embed=wp%3Aterm&_fields={}", enc(fields)),
            )?
        }
        Mangack => return Err(UNSUPPORTED.into()),
    };
    if row["id"].as_u64() != Some(n) || row["content"]["protected"] == true {
        return Err(DENIED.into());
    }
    if C::MODE == Bara && terms(&row).any(excluded) {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn terms(v: &Value) -> impl Iterator<Item = &Value> {
    v["_embedded"]["wp:term"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .flatten()
}
fn excluded(v: &Value) -> bool {
    v["taxonomy"] == "category" && matches!(v["id"].as_u64(), Some(115 | 146 | 345))
}
fn content(v: &Value) -> ResultOf<Node> {
    if v["content"]["protected"] == true {
        return Err(DENIED.into());
    }
    Node::parse(v["content"]["rendered"].as_str().ok_or(INVALID)?)
}
fn decode(s: &str) -> ResultOf<String> {
    Ok(Node::parse(&format!("<span>{s}</span>"))?.text())
}
fn img(n: &Node) -> Option<String> {
    ["data-src", "data-lazy-src", "src"]
        .iter()
        .find_map(|k| n.attr(k).filter(|v| !v.trim().is_empty()))
}
fn image_file(url: &str) -> bool {
    let url = url.split('?').next().unwrap_or("").to_ascii_lowercase();
    matches!(
        url.rsplit('.').next(),
        Some("jpg" | "jpeg" | "png" | "webp" | "gif" | "avif")
    )
}
fn pages<C: Config>(v: &Value) -> ResultOf<Vec<String>> {
    let d = content(v)?;
    let site = C::site();
    let base = if C::MODE == Gao {
        Site {
            origins: &site.origins[1..],
            ..*site
        }
    } else {
        Site { ..*site }
    };
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for n in d.select("img")? {
        let raw = match C::MODE {
            Four => ["data-src", "data-lazy-src", "src"]
                .iter()
                .find_map(|k| n.attr(k).filter(|v| image_file(v))),
            Mangack => img(&n),
            _ => n.attr("src"),
        };
        let Some(raw) = raw else {
            continue;
        };
        if C::MODE == Mangack {
            let url = raw.to_ascii_lowercase();
            let file = url.rsplit('/').next().unwrap_or("");
            if url.contains("/wp-content/themes/")
                || url.contains("/wp-content/plugins/")
                || [
                    "logo",
                    "icon",
                    "cropped",
                    "preroll",
                    "placeholder",
                    "loading",
                    "spinner",
                    "chainsaw",
                ]
                .iter()
                .any(|p| file.starts_with(p))
            {
                continue;
            }
        }
        let url = if raw.starts_with("https://") {
            site.image(&raw)?
        } else {
            links::absolute(&base, "", &raw)?
        };
        if C::MODE != Four || seen.insert(url.clone()) {
            out.push(url);
        }
    }
    if C::MODE == Four && out.is_empty() {
        for a in d.select("a[href]")? {
            let href = a.attr("href").ok_or(INVALID)?;
            if !image_file(&href) {
                continue;
            }
            let url = links::absolute(site, "", &href)?;
            if seen.insert(url.clone()) {
                out.push(url);
            }
        }
    }
    Ok(out)
}
fn item<C: Config>(v: &Value) -> ResultOf<BookItem> {
    let site = C::site();
    let key = if C::MODE == Mangack {
        key_manga(site, v["link"].as_str().ok_or(INVALID)?)?
    } else {
        v["id"].as_u64().ok_or(INVALID)?.to_string()
    };
    let mut cover_url = match C::MODE {
        Bara => v["yoast_head_json"]["og_image"][0]["url"]
            .as_str()
            .and_then(|s| site.image(&s.replacen("http://", "https://", 1)).ok()),
        _ => v["jetpack_featured_media_url"]
            .as_str()
            .or_else(|| v["_embedded"]["wp:featuredmedia"][0]["source_url"].as_str())
            .and_then(|s| site.image(s).ok()),
    };
    if cover_url.is_none() && matches!(C::MODE, Four | Gao) {
        cover_url = pages::<C>(v).ok().and_then(|v| v.into_iter().next());
    }
    Ok(BookItem {
        key,
        title: decode(v["title"]["rendered"].as_str().ok_or(INVALID)?)?,
        author: None,
        cover_url,
    })
}
fn relative(now: Option<i64>, s: &str) -> Option<i64> {
    let n = s.split_whitespace().next()?.parse::<i64>().ok()?;
    let scale = [
        ("second", 1000_i64),
        ("minute", 60000),
        ("hour", 3600000),
        ("day", 86400000),
        ("week", 604800000),
        ("month", 2592000000),
        ("year", 31536000000),
    ]
    .into_iter()
    .find(|v| s.to_lowercase().contains(v.0))?
    .1;
    now?.checked_sub(n.checked_mul(scale)?)
}
fn manga_details(site: &Site, key: &str) -> ResultOf<BookDetails> {
    let (d, _) = doc(key, site)?;
    let title = d
        .select_first("h1.entry-title")?
        .map(|v| v.text())
        .or(d
            .select_first("meta[property='og:title']")?
            .and_then(|n| n.attr("content"))
            .map(|s| s.trim_end_matches(" mangack").to_string()))
        .ok_or(INVALID)?;
    let classes = d
        .select_first("article")?
        .and_then(|v| v.attr("class"))
        .unwrap_or_default();
    let mut genres = vec![];
    let mut status = None;
    for c in classes.split_whitespace() {
        if let Some(name) = c
            .strip_prefix("Genres-")
            .or_else(|| c.strip_prefix("comic-type-"))
        {
            genres.push(name.replace('-', " "));
        }
        if let Some(s) = c.strip_prefix("manga-status-") {
            status = Some(s.to_string());
        }
    }
    let src = d
        .select_first("meta[property='og:image']")?
        .and_then(|n| n.attr("content"))
        .or(d
            .select_first("article figure img, article .mediumthumbnail1 img")?
            .as_ref()
            .and_then(img));
    Ok(BookDetails {
        key: key.into(),
        title,
        author: None,
        cover_url: src.and_then(|v| site.image(&v).ok()),
        genres,
        status,
        description: d
            .select_first("meta[property='og:description']")?
            .and_then(|n| n.attr("content")),
    })
}
fn taxonomy(site: &Site, url: &str, query: &str) -> ResultOf<String> {
    let rows = api(site, url)?;
    let mut ids = vec![];
    for needle in query.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let id = rows
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|v| {
                v["name"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(needle))
            })
            .and_then(|v| v["id"].as_u64())
            .ok_or(INVALID)?;
        ids.push(id.to_string());
    }
    Ok(enc(&ids.join(",")))
}
fn url<C: Config>(listing: &str, q: &str, p: u32, fields: &[FilterValue]) -> ResultOf<String> {
    let site = C::site();
    let f = if listing == "search" { fields } else { &[] };
    let mut path = match C::MODE {
        Mangack => format!("/wp-json/wp/v2/manga?page={p}&per_page=24&_embed=wp%3Afeaturedmedia"),
        Bara => format!(
            "/wp-json/wp/v2/posts?per_page=24&page={p}&categories_exclude=115%2C146%2C345&_fields=id%2Ctitle%2Ccategories%2Cyoast_head_json.og_image"
        ),
        Gao => format!("/wp-json/wp/v2/posts?page={p}&per_page=30&_fields=id%2Ctitle%2Ccontent"),
        Four => format!(
            "/index.php?rest_route=%2Fwp%2Fv2%2Fposts&page={p}&per_page=20&_embed=1&orderby={}",
            if listing == "popular" {
                "modified"
            } else {
                "date"
            }
        ),
    };
    if !q.is_empty() {
        path.push_str(&format!("&search={}", enc(q)));
        if C::MODE == Gao {
            path.push_str("&search_columns=post_title");
        }
    }
    match C::MODE {
        Bara => {
            let ids = [LANG.selected(f)?, TYPES.selected(f)?]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            if !ids.is_empty() {
                path.push_str(&format!(
                    "&categories%5Bterms%5D={}&categories%5Boperator%5D=AND",
                    enc(&ids.join(","))
                ));
            }
        }
        Gao => {
            let v = field(f, "category");
            if !v.is_empty() {
                path.push_str(&format!("&categories={}", id(v)?));
            }
        }
        Mangack => {
            for filter in &FILTERS[..2] {
                if let Some(v) = filter.selected(f)?.filter(|s| !s.is_empty()) {
                    path.push_str(&format!("&{}={v}", filter.id));
                }
            }
            let order = if field(f, "asc") == "true" {
                "asc"
            } else {
                "desc"
            };
            path.push_str(&format!(
                "&orderby={}&order={order}",
                FILTERS[2].selected(f)?.unwrap_or("date")
            ));
            for (key, endpoint) in [
                (
                    "realised",
                    "realised?per_page=100&hide_empty=true&orderby=name&order=desc",
                ),
                ("Genres", "Genres?per_page=100&hide_empty=true"),
                ("Genres_exclude", "Genres?per_page=100&hide_empty=true"),
            ] {
                let v = field(f, key);
                if !v.is_empty() {
                    path.push_str(&format!("&{key}={}", taxonomy(site, endpoint, v)?));
                }
            }
        }
        Four => {}
    }
    Ok(format!("{}{path}", site.base()))
}
mod reader;
