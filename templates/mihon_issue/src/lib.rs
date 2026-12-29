//! Single-issue readers adapted from Keiyoushi src/all/{fsicomics,wporncomics,
//! freeadultcomix,mitaku}. Apache-2.0, 79b9d048914d. See guest NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Fsi,
    Wpc,
    Fac,
    Mitaku,
}
use Mode::*;
pub trait Config: Default {
    const MODE: Mode;
    const LANG: Select<'static>;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const FSI_SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Newest", "date"),
        ("Oldest", "old"),
        ("Relevance", "relevance"),
        ("Title", "title"),
    ],
};
const WPC_SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Views", "views"), ("Likes", "likes"), ("Newest", "date")],
};
const BEST: Select<'static> = Select {
    id: "list",
    label: "List",
    options: &[("All", ""), ("Best", "best")],
};

fn field<'a>(fields: &'a [FilterValue], id: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|v| v.id == id)
        .map(|f| f.value.trim())
        .filter(|v| !v.is_empty())
}
fn text(id: &str, label: &str) -> FilterDef {
    FilterDef::Text {
        id: id.into(),
        label: label.into(),
    }
}

fn edition<C: Config>(lang: &str) -> ResultOf<Site> {
    let site = C::site();
    if !site.nsfw {
        return Err(DENIED.into());
    }
    let pos = C::LANG
        .options
        .iter()
        .position(|v| v.1 == lang)
        .ok_or(DENIED)?;
    let index = if C::MODE == Fac { 0 } else { pos };
    let origins = site.origins.get(index..index + 1).ok_or(DENIED)?;
    Ok(Site { origins, ..*site })
}
fn path<C: Config>(site: &Site, route: &str, href: &str) -> ResultOf<String> {
    let p = links::path(site, route, href)?;
    if p.contains("/chapter/") || p.contains(':') || p.starts_with("wp-") {
        return Err(DENIED.into());
    }
    if C::MODE == Wpc && !matches!(p.split('/').next(), Some("comix1" | "content_comix")) {
        return Err(DENIED.into());
    }
    Ok(p)
}
fn title(mode: Mode, raw: String) -> String {
    if mode == Wpc {
        for prefix in [
            "porn comics 3d ",
            "porno-comics 3d ",
            "porn comic ",
            "porno comic ",
            "comic porno ",
        ] {
            if raw.to_ascii_lowercase().starts_with(prefix) {
                return raw[prefix.len()..].trim_start().into();
            }
        }
    }
    raw
}
fn fsi<C: Config>(
    site: &Site,
    lang: &str,
    listing: &str,
    q: &str,
    page: u32,
    fields: &[FilterValue],
) -> ResultOf<BookPage> {
    let base = site.base();
    let mut url = format!(
        "{base}/wp-json/wp/v2/posts?page={page}&per_page=20&_embed=wp%3Afeaturedmedia&_fields=link%2Ctitle%2Ccategories%2C_embedded%2C_links.wp%3Afeaturedmedia"
    );
    if listing == "search" {
        if !q.is_empty() {
            url.push_str(&format!("&search={}", enc(q)));
        }
        if let Some(id) = field(fields, "category") {
            url.push_str(&format!(
                "&categories={}",
                id.parse::<u32>().map_err(|_| INVALID)?
            ));
        }
        if let Some(tag) = field(fields, "tag") {
            let api = format!(
                "{base}/wp-json/wp/v2/tags?search={}&per_page=100&_fields=id%2Cname%2Cslug",
                enc(tag)
            );
            let list: Vec<Value> = serde_json::from_str(&get(&api)?).map_err(|_| INVALID)?;
            let Some(row) = list.iter().find(|v| {
                ["name", "slug"].iter().any(|k| {
                    v[*k]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase() == tag.to_lowercase())
                })
            }) else {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            };
            url.push_str(&format!("&tags={}", row["id"].as_u64().ok_or(INVALID)?));
        }
        url.push_str(match FSI_SORT.selected(fields)?.unwrap_or("date") {
            "old" => "&orderby=date&order=asc",
            "relevance" if !q.is_empty() => "&orderby=relevance&order=desc",
            "title" => "&orderby=title&order=asc",
            _ => "&orderby=date&order=desc",
        });
    }
    let result = response(&url)?;
    let last = result
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("X-WP-TotalPages"))
        .and_then(|v| v.1.parse::<u32>().ok())
        .unwrap_or(0);
    let rows: Vec<Value> = serde_json::from_str(&result.body).map_err(|_| INVALID)?;
    let mut books = vec![];
    for r in rows {
        if lang == "en"
            && r["categories"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .any(|v| v.as_u64() == Some(320))
        {
            continue;
        }
        let p = path::<C>(site, "", r["link"].as_str().ok_or(INVALID)?)?;
        let title = Node::parse(r["title"]["rendered"].as_str().ok_or(INVALID)?)?.text();
        let cover_url = r["_embedded"]["wp:featuredmedia"][0]["source_url"]
            .as_str()
            .and_then(|s| site.image(s).ok());
        books.push(BookItem {
            key: format!("{lang}/{p}"),
            title,
            cover_url,
            author: None,
        });
    }
    Ok(BookPage {
        books,
        has_next_page: page < last,
    })
}
fn route(
    mode: Mode,
    lang: &str,
    listing: &str,
    q: &str,
    page: u32,
    fields: &[FilterValue],
) -> ResultOf<String> {
    let fields = if listing == "search" { fields } else { &[] };
    let category = field(fields, "category");
    let tag = field(fields, "tag");
    let studio = field(fields, "studio");
    match mode {
        Mitaku => {
            if !q.is_empty() {
                Ok(format!("page/{page}?s={}", enc(q)))
            } else if let Some(c) = category {
                Ok(format!("category/{}/page/{page}", enc(c)))
            } else if let Some(t) = tag {
                Ok(format!("tag/{}/page/{page}", enc(t)))
            } else {
                Ok(format!("page/{page}"))
            }
        }
        Fac => {
            let mut p = category
                .map(|c| format!("category/{}/", enc(c)))
                .unwrap_or_default();
            if page > 1 {
                p.push_str(&format!("page/{page}/"));
            }
            p.push_str(if lang == "es" {
                "?cat=2217"
            } else {
                "?cat=-2217"
            });
            if let Some(t) = tag {
                p.push_str(&format!("&tag={}", enc(t)));
            }
            if !q.is_empty() {
                p.push_str(&format!("&s={}", enc(q)));
            }
            Ok(p)
        }
        Wpc => {
            let (list, mut args) = if !q.is_empty() {
                ("search/", vec![format!("q={}", enc(q))])
            } else if let Some(c) = category {
                ("categories/", vec![format!("categori={}", enc(c))])
            } else if let Some(t) = tag {
                ("tag_page/", vec![format!("t={}", enc(t))])
            } else if let Some(s) = studio {
                ("studios/", vec![format!("categori={}", enc(s))])
            } else if BEST.selected(fields)? == Some("best") {
                ("zone/", vec!["go=best".into()])
            } else {
                ("", vec![])
            };
            let (views, likes) = match (list, lang) {
                ("search/" | "studios/", "de") | ("", "de") => ("prosmotr", "likely"),
                ("search/" | "studios/", _) => ("prosmotr", "like"),
                (_, "de") => ("views", "likelyd_it"),
                (_, "es") => ("vistas", "liked_it"),
                _ => ("views", "liked_it"),
            };
            match if listing == "latest" {
                "date"
            } else {
                WPC_SORT.selected(fields)?.unwrap_or("views")
            } {
                "views" => args.push(format!("sort={views}")),
                "likes" => args.push(format!("sort={likes}")),
                _ => {}
            }
            args.push(format!("page={page}"));
            Ok(format!("{list}?{}", args.join("&")))
        }
        Fsi => Err(UNSUPPORTED.into()),
    }
}

fn issue<C: Config>(key: &str) -> ResultOf<(BookDetails, Vec<String>)> {
    let (lang, p) = key.split_once('/').ok_or(DENIED)?;
    let site = edition::<C>(lang)?;
    if path::<C>(&site, "", &format!("/{p}"))? != p {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&get(&format!("{}/{p}", site.base()))?)?;
    let (head, description, tags, images) = match C::MODE {
        Fac => (
            ".post-conteudo h1",
            ".post-texto > :not(.dgwt-jg-gallery)",
            ".post-tags a",
            ".dgwt-jg-gallery figure > a[href], .fotos .foto > a[href]",
        ),
        Wpc => (
            "h1.block-name-comix",
            "#block-comix-grid .mini-description",
            "#foot-block-comix-category a[href*='/categories/'], #foot-block-comix-category a[href*='/tag_page/']",
            "#block-image-slide a[rel=group] > img[data-src]:not([alt=Premium])",
        ),
        Fsi => (
            "h1.s-title",
            "div.fsi-cc-summary",
            "a[rel=tag]",
            ".entry-content .wp-block-gallery img",
        ),
        Mitaku => (
            "article h1",
            "",
            "article span.cat-links a, article span.tag-links a",
            "a.msacwl-img-link",
        ),
    };
    let title = title(C::MODE, doc.select_first(head)?.ok_or(INVALID)?.text());
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for n in doc.select(images)? {
        let value = match C::MODE {
            Fac => n.attr("href"),
            Mitaku => n
                .attr("data-mfp-src")
                .filter(|s| !s.trim().is_empty())
                .or_else(|| n.attr("href")),
            Wpc => n.attr("data-src"),
            Fsi => n
                .attr("data-src")
                .filter(|s| !s.is_empty())
                .or_else(|| n.attr("src")),
        }
        .ok_or(INVALID)?;
        if C::MODE == Fsi && (value.is_empty() || value.starts_with("data:image")) {
            continue;
        }
        let mut url = links::absolute(&site, p, &value)?;
        if C::MODE == Fsi {
            if let Some((prefix, ext)) = url.rsplit_once("-scaled.")
                && ext.bytes().all(|v| v.is_ascii_alphanumeric())
            {
                url = format!("{prefix}.{ext}");
            }
            if !seen.insert(url.clone()) {
                continue;
            }
        }
        urls.push(url);
    }
    if C::MODE == Fac && urls.is_empty() {
        for img in doc.select(".post-texto img")? {
            let value = img
                .attr("srcset")
                .and_then(|src| {
                    src.split(", ")
                        .filter_map(|s| s.split_once(' '))
                        .max_by_key(|(_, size)| {
                            size.trim_end_matches('w').parse::<u32>().unwrap_or(0)
                        })
                        .map(|v| v.0.to_string())
                })
                .or_else(|| img.attr("src"))
                .ok_or(INVALID)?;
            urls.push(links::absolute(&site, p, &value)?);
        }
    }
    let cover_url = match C::MODE {
        Fac => urls.first().cloned(),
        Wpc => doc
            .select_first(".block-images-comix img")?
            .and_then(|n| site.image(&n.attr("data-src")?).ok()),
        _ => doc
            .select_first("meta[property='og:image']")?
            .and_then(|n| site.image(&n.attr("content")?).ok()),
    };
    let author = if C::MODE == Wpc {
        let a = doc
            .select("#foot-block-comix-category a[href*='/studios/']")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>()
            .join(", ");
        (!a.is_empty()).then_some(a)
    } else {
        None
    };
    let description = if description.is_empty() {
        None
    } else {
        let desc = doc
            .select(description)?
            .iter()
            .map(|n| n.text())
            .filter(|s| s != &title)
            .collect::<Vec<_>>()
            .join("\n\n");
        (!desc.is_empty()).then_some(desc)
    };
    let genres = doc.select(tags)?.iter().map(|n| n.text()).collect();
    Ok((
        BookDetails {
            key: key.into(),
            title,
            genres,
            author,
            cover_url,
            description,
            status: Some("Completed".into()),
        },
        urls,
    ))
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut filters = vec![];
        if C::LANG.options.len() > 1 {
            filters.push(C::LANG.definition());
        }
        filters.push(text(
            "category",
            if C::MODE == Fsi {
                "Category ID"
            } else {
                "Category"
            },
        ));
        filters.push(text("tag", "Tag"));
        match C::MODE {
            Wpc => filters.extend([
                WPC_SORT.definition(),
                BEST.definition(),
                text("studio", "Studio"),
            ]),
            Fsi => filters.push(FSI_SORT.definition()),
            _ => {}
        }
        filters
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let lang = C::LANG.selected(fields)?.unwrap_or(C::LANG.options[0].1);
        let site = edition::<C>(lang)?;
        if C::MODE == Fsi {
            return fsi::<C>(&site, lang, listing, q, page, fields);
        }
        let route = route(C::MODE, lang, listing, q, page, fields)?;
        safe_path(&format!("index/{route}"))?;
        let doc = Node::parse(&get(&format!("{}/{route}", site.base()))?)?;
        let (cards, link, image, attr, next) = match C::MODE {
            Wpc => (
                "#ul-comix-set > li:has(> h2.block-name-comix-set > a)",
                "h2.block-name-comix-set > a",
                ".block-images-comix-set img",
                "data-src",
                "a.pstr_next",
            ),
            Fac => (
                "ul.videos > li",
                "a.titulo",
                "img",
                "src",
                "ul.paginacao li.next",
            ),
            Mitaku => (
                "div.article-container article",
                "a",
                "img",
                "src",
                "div.wp-pagenavi a.page.larger",
            ),
            Fsi => return Err(UNSUPPORTED.into()),
        };
        let mut books = vec![];
        for card in doc.select(cards)? {
            let a = card.select_first(link)?.ok_or(INVALID)?;
            let p = path::<C>(&site, &route, &a.attr("href").ok_or(INVALID)?)?;
            let value = if C::MODE == Mitaku {
                a.attr("title")
                    .filter(|v| !v.is_empty())
                    .or(card.select_first("h1, h2, h3")?.map(|n| n.text()))
                    .ok_or(INVALID)?
            } else {
                a.text()
            };
            let cover_url = card
                .select_first(image)?
                .and_then(|n| links::absolute(&site, &route, &n.attr(attr)?).ok());
            books.push(BookItem {
                key: format!("{lang}/{p}"),
                title: title(C::MODE, value),
                author: None,
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(next)?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        Ok(issue::<C>(key)?.0)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (book, urls) = issue::<C>(key)?;
        if urls.is_empty() {
            return Err(DENIED.into());
        }
        Ok(vec![ChapterItem {
            key: chapter_key(key, "issue"),
            title: book.title,
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "issue") {
            return Err(DENIED.into());
        }
        Ok(issue::<C>(key)?.1)
    }
}
