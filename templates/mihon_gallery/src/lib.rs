//! Single-gallery readers adapted from Keiyoushi src/all/{pornsticky,yespornpics,nakedpics}.
//! Apache-2.0, 79b9d048914d. See each guest's NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Sticky,
    Yes,
    Naked,
}
use Source::*;
pub trait Config: Default {
    fn site() -> &'static Site;
    const SOURCE: Source;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Most popular", "popular"), ("Newest", "recent")],
};

impl Source {
    fn selectors(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Sticky => (
                "pics/",
                ".breadcrumbs h1",
                ".content-categories a:not(.person)",
                "#container > li > a.ss-image",
            ),
            Yes => (
                "sex/",
                "title",
                "div.gallerytags h6 a",
                "div.azmobile > a[href*='/pics/']",
            ),
            Naked => (
                "gals/",
                "h1[itemprop=name]",
                "[itemtype$=ImageGallery] li > a:has(> i.icon-tag2-1)",
                "[itemprop=associatedMedia] > a[data-pswp-width]",
            ),
        }
    }
    fn check(self, key: &str) -> ResultOf<()> {
        safe_path(key)?;
        let id = key
            .strip_prefix(self.selectors().0)
            .ok_or(DENIED)?
            .trim_end_matches('/');
        if id.is_empty() || id.contains(['/', ':', '?']) {
            return Err(DENIED.into());
        }
        Ok(())
    }
}

fn cid(html: &str) -> ResultOf<String> {
    for section in html.split("CID").skip(1) {
        let Some(v) = section.trim_start().strip_prefix('=').map(str::trim_start) else {
            continue;
        };
        let Some(delim) = v.chars().next().filter(|d| matches!(d, '\'' | '"')) else {
            continue;
        };
        let val = v[1..].split(delim).next().ok_or(INVALID)?;
        if val.is_empty() || val.len() > 80 {
            return Err(INVALID.into());
        }
        return Ok(enc(&val.replace('+', " ")));
    }
    Err(INVALID.into())
}

fn gallery<C: Config>(key: &str) -> ResultOf<(BookDetails, Vec<String>)> {
    let site = C::site();
    if !site.nsfw {
        return Err(DENIED.into());
    }
    C::SOURCE.check(key)?;
    let (_, header, tags, photos) = C::SOURCE.selectors();
    let doc = Node::parse(&get(&format!("{}/{key}", site.base()))?)?;
    let mut title = doc.select_first(header)?.ok_or(INVALID)?.text();
    if C::SOURCE == Yes {
        title = title.trim_end_matches(" yes porn pics xxx").into();
    }
    let anchors = doc.select(photos)?;
    if anchors.is_empty() {
        return Err(INVALID.into());
    }
    if anchors.len() > 512 {
        return Err(LIMIT.into());
    }
    let mut urls = vec![];
    for a in &anchors {
        urls.push(links::absolute(site, key, &a.attr("href").ok_or(INVALID)?)?);
    }
    let cover_url = anchors[0].select_first("img")?.and_then(|n| {
        links::absolute(site, key, &n.attr("data-src").or_else(|| n.attr("src"))?).ok()
    });
    let genres = doc.select(tags)?.iter().map(|a| a.text()).collect();
    let author = match C::SOURCE {
        Sticky => doc
            .select_first("[data-models-related]")?
            .and_then(|n| n.attr("data-models-related")),
        _ => {
            let selector = if C::SOURCE == Yes {
                "div.gallerytags h5 a"
            } else {
                "[itemtype$=ImageGallery] li > a:has(> i.icon-mod)"
            };
            let names = doc
                .select(selector)?
                .iter()
                .map(|n| n.text())
                .collect::<Vec<_>>();
            (!names.is_empty()).then(|| names.join(", "))
        }
    };
    Ok((
        BookDetails {
            key: key.into(),
            title,
            author,
            cover_url,
            genres,
            description: Some(format!("{} photos", urls.len())),
            status: Some("Completed".into()),
        },
        urls,
    ))
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        let category = FilterDef::Text {
            id: "category".into(),
            label: "Category slug".into(),
        };
        match C::SOURCE {
            Yes => vec![],
            Sticky => vec![category],
            Naked => vec![SORT.definition(), category],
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
        let category = fields
            .iter()
            .find(|f| {
                f.id == "category" && !f.value.is_empty() && listing == "search" && q.is_empty()
            })
            .map(|v| v.value.as_str());
        if category.is_some_and(|c| {
            c.len() > 80 || !c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }) {
            return Err(DENIED.into());
        }
        let newer = listing == "latest"
            || (C::SOURCE == Naked
                && listing == "search"
                && SORT.selected(fields)? == Some("recent"));
        let page_suffix = if page == 1 {
            String::new()
        } else {
            format!("/{page}")
        };
        let (route, selector) = match C::SOURCE {
            Sticky => {
                let raw = q
                    .to_ascii_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
                    .collect::<String>();
                let slug = raw.split_whitespace().collect::<Vec<_>>().join("-");
                let tag = if slug.is_empty() {
                    category.unwrap_or("porn")
                } else {
                    &slug
                };
                (
                    format!("search/{tag}{page_suffix}/"),
                    "#container > li > a[href*='/pics/']",
                )
            }
            Yes => {
                let slug = q
                    .to_ascii_lowercase()
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("-");
                let route = if !slug.is_empty() {
                    format!("sex/{slug}{page_suffix}")
                } else if page > 1 {
                    format!("sex{page_suffix}")
                } else {
                    String::new()
                };
                (route, "div.gallery > a")
            }
            Naked => {
                let route = if !q.is_empty() {
                    format!(
                        "search/{}/",
                        enc(&q.split_whitespace().collect::<Vec<_>>().join("-"))
                    )
                } else if let Some(tag) = category {
                    format!("{tag}/{}", if newer { "newest/" } else { "" })
                } else if newer {
                    "recent/".into()
                } else {
                    "popular/".into()
                };
                (route, "[itemprop=associatedMedia] > a[href*='/gals/']")
            }
        };
        let url = format!("{}/{route}", site.base());
        let html = match get(&url) {
            Err(e)
                if e == "source.removed"
                    && (C::SOURCE == Sticky || (C::SOURCE == Naked && !q.is_empty())) =>
            {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            other => other?,
        };
        let mut books = vec![];
        let mut seen = std::collections::BTreeSet::new();
        let by_date = newer && !q.is_empty();
        if C::SOURCE == Naked && (page > 1 || by_date) {
            let offset = (page - 1).checked_mul(30).ok_or(LIMIT)?;
            let url = format!(
                "{url}{}?cat={}&limit=30&offset={offset}&lang=en",
                if by_date { "newest/" } else { "" },
                cid(&html)?
            );
            let list: Vec<Value> = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
            for row in &list {
                let key = links::path(site, &route, row["g_url"].as_str().ok_or(INVALID)?)?;
                C::SOURCE.check(&key)?;
                if !seen.insert(key.clone()) {
                    continue;
                }
                let gid = row["gid"].as_str().ok_or(INVALID)?;
                let title = row["desc"]
                    .as_str()
                    .ok_or(INVALID)?
                    .trim_end_matches(&format!(" {gid}")[..])
                    .into();
                let cover_url = row["t_url_460"].as_str().and_then(|s| site.image(s).ok());
                books.push(BookItem {
                    key,
                    title,
                    cover_url,
                    author: None,
                });
            }
            return Ok(BookPage {
                books,
                has_next_page: list.len() >= 30,
            });
        }
        let doc = Node::parse(&html)?;
        let cards = doc.select(selector)?;
        for link in &cards {
            let key = links::path(site, &route, &link.attr("href").ok_or(INVALID)?)?;
            C::SOURCE.check(&key)?;
            if !seen.insert(key.clone()) {
                continue;
            }
            let image = link.select_first("img")?.ok_or(INVALID)?;
            let title = match C::SOURCE {
                Sticky => {
                    let id = key
                        .trim_end_matches('/')
                        .rsplit('-')
                        .next()
                        .ok_or(INVALID)?;
                    link.attr("title")
                        .ok_or(INVALID)?
                        .trim_end_matches(&format!(" {id}")[..])
                        .into()
                }
                Yes => image
                    .attr("alt")
                    .ok_or(INVALID)?
                    .trim_start_matches("yes! ")
                    .trim_end_matches(" porn pics")
                    .into(),
                Naked => {
                    let tid = link.attr("data-tid").unwrap_or_default();
                    let id = tid.split('_').next().ok_or(INVALID)?;
                    image
                        .attr("alt")
                        .ok_or(INVALID)?
                        .trim_end_matches(&format!(" {id}")[..])
                        .into()
                }
            };
            let cover_url = image
                .attr("data-src")
                .or_else(|| image.attr("src"))
                .and_then(|s| links::absolute(site, &route, &s).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        let has_next_page = match C::SOURCE {
            Sticky => doc.select_first("a.next")?.is_some() || cards.len() >= 160,
            Yes => doc.select("div.pag a")?.iter().any(|n| n.text() == "Next"),
            Naked => cards.len() >= 30,
        };
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        Ok(gallery::<C>(key)?.0)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        gallery::<C>(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: "Gallery".into(),
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "gallery") {
            return Err(DENIED.into());
        }
        Ok(gallery::<C>(key)?.1)
    }
}
