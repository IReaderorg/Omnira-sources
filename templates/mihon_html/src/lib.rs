//! Public HTML chapter readers, adapted from Keiyoushi 79b9d048914d.
//! Per-guest NOTICE names the multisrc file and its site registration.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::{collections::HashSet, marker::PhantomData};

#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    Color,
    Hwa,
    Komik,
    Fuzzy,
    Goda,
}
use Layout::*;

pub trait Config: Default {
    const LAYOUT: Layout;
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order By",
    options: &[
        ("A-Z", "default"),
        ("Updated", "updated"),
        ("New", "published"),
        ("Views", "view"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Terbaru", "latest"),
        ("Populer", "popular"),
        ("Rating", "rating"),
        ("A - Z", "az"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tipe",
    options: &[
        ("Semua", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
    ],
};

fn field<'a>(filters: &'a [FilterValue], id: &str) -> &'a str {
    filters
        .iter()
        .find(|f| f.id == id)
        .map(|f| f.value.trim())
        .unwrap_or("")
}

fn required(node: &Node, selector: &str) -> ResultOf<Node> {
    node.select_first(selector)?.ok_or_else(|| INVALID.into())
}

fn attribute(node: &Node, key: &str) -> ResultOf<String> {
    node.attr(key)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}

fn text(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .map(|v| v.text().trim().to_string())
        .filter(|v| !v.is_empty()))
}

fn path(site: &Site, href: &str) -> ResultOf<String> {
    let raw = href.strip_prefix(site.base()).unwrap_or(href);
    let s = raw.strip_prefix('/').unwrap_or(raw);
    safe_path(s)?;
    if s.starts_with('/') || s.contains([':', '?', '&']) || s.len() > 220 {
        return Err(DENIED.into());
    }
    Ok(s.into())
}

fn src(node: &Node, attrs: &[&str]) -> ResultOf<String> {
    attrs
        .iter()
        .find_map(|attr| node.attr(attr).filter(|v| !v.is_empty()))
        .ok_or_else(|| INVALID.into())
}

fn thumb(site: &Site, node: &Node, selector: &str, layout: Layout) -> Option<String> {
    let image = node.select_first(selector).ok()??;
    let mut value = match layout {
        Color => attribute(&image, "data-setbg").ok()?,
        Fuzzy => src(&image, &["data-cfsrc", "data-src", "data-lazy-src", "src"]).ok()?,
        Komik => src(&image, &["data-lazy-src", "src"]).ok()?,
        _ => image.attr("src")?,
    };
    if matches!(layout, Color | Komik) {
        value.truncate(value.find('?').unwrap_or(value.len()));
    }
    site.image(&value).ok()
}

fn genres(site: &Site, input: &str) -> ResultOf<String> {
    if input.is_empty() {
        return Ok(String::new());
    }
    let doc = Node::parse(&get(&format!("{}/browse", site.base()))?)?;
    let mut ids = vec![];
    for label in doc.select("label[data-bf-genre-name]")? {
        let Some(name) = text(&label, "span.truncate")? else {
            continue;
        };
        if input
            .split(',')
            .any(|s| s.trim().eq_ignore_ascii_case(&name))
        {
            ids.push(attribute(
                &required(&label, "input.bf-genre-cb[value]")?,
                "value",
            )?);
        }
    }
    if ids.len() != input.split(',').count() {
        return Err(INVALID.into());
    }
    Ok(ids.join(","))
}

fn url(
    site: &Site,
    layout: Layout,
    listing: &str,
    q: &str,
    page: u32,
    f: &[FilterValue],
) -> ResultOf<String> {
    let base = site.base();
    let path = match layout {
        Color => {
            let order = match listing {
                "popular" => "default",
                "latest" => "updated",
                _ => ORDER.selected(f)?.unwrap_or("view"),
            };
            format!("/manga?page={page}&sort={order}&search={}", enc(q))
        }
        Hwa if listing == "search" => {
            let mut params = vec![];
            if !q.is_empty() {
                params.push(format!("q={}", enc(q)));
            }
            params.push(format!("sort={}", SORT.selected(f)?.unwrap_or("latest")));
            for filter in [STATUS, TYPE] {
                if let Some(v) = filter.selected(f)?.filter(|v| !v.is_empty()) {
                    params.push(format!("{}={v}", filter.id));
                }
            }
            let ids = genres(site, field(f, "genre"))?;
            if !ids.is_empty() {
                params.push(format!("genre={}", enc(&ids)));
            }
            format!("/browse?{}&lang=id&page={page}", params.join("&"))
        }
        Hwa => format!("/all-series?sort={listing}&lang=id&page={page}"),
        Komik => {
            let dir = if site.id.ends_with(".bacakomik") {
                "daftar-komik"
            } else {
                "daftar-manga"
            };
            let mut path = format!("/{dir}/");
            if page > 1 {
                path.push_str(&format!("page/{page}/"));
            }
            match listing {
                "popular" => path.push_str("?order=popular"),
                "latest" => path.push_str("?order=update"),
                _ => {
                    let labels = field(f, "options");
                    let mut params = vec![];
                    if !q.is_empty() {
                        params.push(format!("title={}", enc(q)));
                    }
                    if !labels.is_empty() {
                        let doc = Node::parse(&get(&format!("{base}/{dir}/"))?)?;
                        let mut count = 0;
                        for row in doc.select("form.filters div.filter.dropdown li")? {
                            if labels
                                .split(',')
                                .any(|v| row.text().trim().eq_ignore_ascii_case(v.trim()))
                            {
                                let input = required(&row, "input")?;
                                let name = attribute(&input, "name")?;
                                let value = attribute(&input, "value")?;
                                params.push(format!("{}={}", enc(&name), enc(&value)));
                                count += 1;
                            }
                        }
                        if count != labels.split(',').count() {
                            return Err(INVALID.into());
                        }
                    }
                    if !params.is_empty() {
                        path.push('?');
                        path.push_str(&params.join("&"));
                    }
                }
            }
            path
        }
        Fuzzy if listing == "latest" && site.lang == "fr" => format!("/?page={page}"),
        Fuzzy if listing == "latest" => {
            let kind = match omnira_source_sdk::host::settings::get("LatestType").as_deref() {
                Some("manhwa") => "manhwa",
                Some("comics") => "comics",
                _ => "manga",
            };
            format!("/latest-{kind}?page={page}")
        }
        Fuzzy if listing == "search" => {
            let mut path = format!("/manga?title={}", enc(q));
            for id in ["type", "status", "genre"] {
                for value in field(f, id)
                    .split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                {
                    let name = if id == "genre" { "genre%5B%5D" } else { id };
                    path.push_str(&format!("&{name}={}", enc(value)));
                }
            }
            if page > 1 {
                path.push_str(&format!("&page={page}"));
            }
            path
        }
        Fuzzy => format!("/manga?page={page}"),
        Goda if listing == "latest" => format!("/newss/page/{page}"),
        Goda if !q.is_empty() => {
            if matches!(q, "." | "..") {
                return Err(DENIED.into());
            }
            format!("/s/{}?page={page}", enc(q))
        }
        Goda => format!("/hots/page/{page}"),
    };
    Ok(format!("{base}{path}"))
}

const NEXT: &str = "ul.pagination > li:last-child:not(.pagination-disabled)";

impl<C: Config> Family<C> {
    fn document(&self, key: &str) -> ResultOf<Node> {
        let prefix = match C::LAYOUT {
            Hwa => "comic/",
            Komik => "komik/",
            _ => "manga/",
        };
        if !key.starts_with(prefix) || path(self.site(), key)? != key {
            return Err(DENIED.into());
        }
        Node::parse(&get(&format!("{}/{key}", self.site().base()))?)
    }

    fn index(&self, key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
        let site = self.site();
        let mut doc = self.document(key)?;
        let mut entries = vec![];
        let mut seen = HashSet::new();
        if C::LAYOUT == Goda {
            let mid = attribute(&required(&doc, "#mangachapters")?, "data-mid")?;
            let base = site.base();
            let rows = Node::parse(&get(&format!(
                "{base}/manga/get?mid={}&mode=all",
                enc(&mid)
            ))?)?;
            for link in rows.select(".chapteritem a")? {
                let cid = attribute(&link, "data-cs")?;
                let id = format!("{}/{}", enc(&mid), enc(&cid));
                if !seen.insert(id.clone()) {
                    return Err(INVALID.into());
                }
                entries.push((
                    ChapterItem {
                        key: chapter_key(key, &id),
                        title: attribute(&link, "data-ct")?,
                        number: None,
                        date_upload: None,
                    },
                    format!("chapter/getcontent?m={}&c={}", enc(&mid), enc(&cid)),
                ));
            }
            return Ok(entries);
        }
        let selector = match C::LAYOUT {
            Color => ".anime__details__episodes a",
            Hwa => "a[href*='/read/'][data-chapter]",
            Komik => "#chapter_list li .lchx a",
            Fuzzy => "div#chapters-list > a[href]",
            Goda => return Err(INVALID.into()),
        };
        let mut page = 1;
        loop {
            for link in doc.select(selector)? {
                let mut route = path(site, &attribute(&link, "href")?)?;
                if C::LAYOUT == Komik {
                    route = format!("{}/", route.split('/').next().ok_or(INVALID)?);
                }
                if !seen.insert(route.clone()) {
                    continue;
                }
                let title = match C::LAYOUT {
                    Fuzzy => text(&link, "#item-title, span")?.ok_or(INVALID)?,
                    Hwa => text(&link, "div")?.ok_or(INVALID)?,
                    _ => link.text(),
                };
                entries.push((
                    ChapterItem {
                        key: chapter_key(key, &route),
                        title,
                        number: text(&link, "chapter")?
                            .and_then(|s| s.parse::<f32>().ok())
                            .filter(|n| n.is_finite()),
                        date_upload: None,
                    },
                    route,
                ));
            }
            if C::LAYOUT != Fuzzy || doc.select_first(NEXT)?.is_none() {
                break;
            }
            if page == 12 {
                return Err(LIMIT.into());
            }
            page += 1;
            doc = Node::parse(&get(&format!("{}/{key}?page={page}", site.base()))?)?;
        }
        entries.reverse();
        Ok(entries)
    }
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        let input = |id: &str, label: &str| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        };
        match C::LAYOUT {
            Color => vec![ORDER.definition()],
            Hwa => vec![
                SORT.definition(),
                TYPE.definition(),
                STATUS.definition(),
                input("genre", "Genre"),
            ],
            Komik => vec![input("options", "Filter")],
            Fuzzy => vec![
                input("type", "Type"),
                input("status", "Status"),
                input("genre", "Genre"),
            ],
            Goda => vec![],
        }
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if !(1..=10000).contains(&page) {
            return Err(LIMIT.into());
        }
        let site = self.site();
        let doc = Node::parse(&get(&url(site, C::LAYOUT, listing, query, page, filters)?)?)?;
        let french = site.lang == "fr" && listing == "latest";
        let (card, link, label, cover) = match C::LAYOUT {
            Color => (
                ".product__page__content > [style] .product__item",
                "a.img-link",
                "h5",
                ".set-bg",
            ),
            Hwa => (
                "a[href^='/comic/']:not([aria-hidden=true] a)",
                "",
                "",
                "img:not([src*='flagcdn'])",
            ),
            Goda => (".container > .cardlist .pb-2 a", "", "h3", "img"),
            Fuzzy if french => (
                "section div#card-real, section.ls-section .ls-card",
                "a",
                ".text-sm, .ls-title",
                "img",
            ),
            Fuzzy => ("div#card-real", "a", ".text-sm, .ls-title", "img"),
            Komik => (
                "div.animepost, article.k3-card",
                "div.animposx > a, h3 > a",
                ".tt, h3",
                "img",
            ),
        };
        let rows = if french {
            let mut rows = vec![];
            for section in doc.select("section")? {
                if section.select_first("#ls-latest-title")?.is_some() {
                    rows.extend(section.select(".ls-card")?);
                } else if matches!(
                    text(&section, "h2")?.as_deref(),
                    Some("Recent Chapters" | "Chapitres récents")
                ) {
                    rows.extend(section.select("div#card-real")?);
                }
            }
            rows
        } else {
            doc.select(card)?
        };
        let mut books = vec![];
        let mut seen = HashSet::new();
        for row in rows {
            let title = if C::LAYOUT == Hwa {
                let Some(img) = row.select_first(cover)? else {
                    continue;
                };
                img.attr("alt")
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| row.text())
            } else {
                text(&row, label)?.ok_or(INVALID)?
            };
            let href = if link.is_empty() {
                attribute(&row, "href")?
            } else {
                attribute(&required(&row, link)?, "href")?
            };
            let mut key = path(site, &href)?;
            match C::LAYOUT {
                Hwa | Goda => key = key.trim_end_matches('/').into(),
                Komik => key = format!("komik/{}/", key.split('/').nth(1).ok_or(INVALID)?),
                _ => {}
            }
            if !seen.insert(key.clone()) {
                continue;
            }
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: thumb(site, &row, cover, C::LAYOUT),
            });
        }
        let has_next_page = match C::LAYOUT {
            Color => doc.select_first(".fa-angle-right")?.is_some(),
            Komik => doc.select_first("a.next.page-numbers")?.is_some(),
            Fuzzy => (french && page == 1) || doc.select_first(NEXT)?.is_some(),
            Hwa => doc
                .select_first(&format!("a[href*='page={}']", page + 1))?
                .is_some(),
            Goda => doc
                .select_first(if site.lang == "zh" {
                    "a[aria-label='下一頁'] button"
                } else {
                    "a[aria-label='NEXT'] button"
                })?
                .is_some(),
        };
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = self.document(key)?;
        let (label, image, desc, tags) = match C::LAYOUT {
            Color => (
                ".anime__details__content h3",
                ".anime__details__content .set-bg",
                ".anime__details__content p",
                None,
            ),
            Hwa => (
                "h1",
                "aside img[src*='/cover']",
                "p.text-sm",
                Some("a[href*='genre=']"),
            ),
            Komik => (
                "h1.entry-title",
                ".thumb img, .ks-cover img",
                "div.desc > .entry-content-single p, #sinopsis > p",
                Some(".genre-info a, .ks-genres a"),
            ),
            Fuzzy => (
                "main > section > div div.flex > h1, main > section > div div.flex > h2",
                "main > section > div div.relative img",
                "p#description",
                Some("main > section > div div.flex > a.inline-block"),
            ),
            Goda => (
                "main h1",
                "main img.object-cover",
                "main p:nth-child(5)",
                None,
            ),
        };
        let mut title = text(&doc, label)?.ok_or(INVALID)?;
        let mut author = None;
        let mut status = None;
        if C::LAYOUT == Color {
            author = text(&doc, ".anime__details__content h3 + span")?;
            for li in doc.select(".anime__details__content li")? {
                let label = li.text();
                if label.to_lowercase().starts_with("status") {
                    status = label.split_whitespace().last().map(String::from);
                }
            }
        }
        if C::LAYOUT == Komik {
            title = title.trim_start_matches("Komik").trim().into();
            for row in doc.select(".spe > span, .ks-facts > span")? {
                let Some(name) = text(&row, "b")? else {
                    continue;
                };
                let value = row
                    .text()
                    .trim_start_matches(&name)
                    .trim_start_matches([':', ' '])
                    .to_owned();
                match name.trim_end_matches(':') {
                    "Author" | "Pengarang" => author = Some(value),
                    "Status" => status = Some(value),
                    _ => {}
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            status,
            cover_url: thumb(self.site(), &doc, image, C::LAYOUT),
            description: text(&doc, desc)?,
            genres: match tags {
                Some(s) => doc.select(s)?.iter().map(Node::text).collect(),
                None => vec![],
            },
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(self.index(key)?.into_iter().map(|(item, _)| item).collect())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        let (_, route) = self
            .index(work)?
            .into_iter()
            .find(|(row, _)| row.key == key)
            .ok_or(DENIED)?;
        let doc = Node::parse(&get(&format!("{}/{route}", self.site().base()))?)?;
        let (selector, attrs): (&str, &[&str]) = match C::LAYOUT {
            Color => (".container .read-img > img", &["src"]),
            Hwa => ("img[alt^='Page ']", &["src"]),
            Goda => ("#chapcontent > div > img", &["data-src", "src"]),
            Fuzzy => (
                "div#chapter-container > img",
                &["data-cfsrc", "data-src", "data-lazy-src", "src"],
            ),
            Komik => ("div > img[alt*='Chapter']", &["data-lazy-src", "src"]),
        };
        let mut urls = vec![];
        for img in doc.select(selector)? {
            let url = src(&img, attrs)?;
            if C::LAYOUT == Hwa && url.contains("/api/image/p/") {
                continue;
            }
            urls.push(url);
        }
        Ok(urls)
    }
}
