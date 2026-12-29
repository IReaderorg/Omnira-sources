//! Keiyoushi lib-multisrc/hentaicosplayxxx, 79b9d048914d, Apache-2.0.
//! Gated galleries. Anonymous same-origin documents and images only.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn gallery(path: &str) -> ResultOf<&str> {
    safe_path(path)?;
    let key = path.trim_end_matches('/');
    let slug = key.strip_prefix("image/").ok_or(DENIED)?;
    if slug.is_empty() || slug.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(key)
}

fn tag(site: &Site, label: &str) -> ResultOf<String> {
    let doc = Node::parse(&get(&format!("{}/ranking-tag/", site.base()))?)?;
    for a in doc.select("#tags a")? {
        let name = a.text();
        let stripped = name
            .strip_suffix(')')
            .and_then(|s| s.rsplit_once('('))
            .filter(|(_, n)| n.parse::<u32>().is_ok())
            .map(|v| v.0.trim())
            .unwrap_or_else(|| name.trim());
        if !label.eq_ignore_ascii_case(stripped) {
            continue;
        }
        let path = links::path(site, "ranking-tag/", &a.attr("href").ok_or(INVALID)?)?;
        if !path.starts_with("tag/") || !path.ends_with('/') {
            return Err(DENIED.into());
        }
        return Ok(path);
    }
    Err(INVALID.into())
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![FilterDef::Text {
            id: "tag".into(),
            label: "Ranked Tags".into(),
        }]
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
        let label = fields
            .iter()
            .find(|f| f.id == "tag")
            .map(|f| f.value.trim())
            .unwrap_or("");
        let dir = match listing {
            "popular" => "ranking/".into(),
            "search" if !q.is_empty() => {
                let keyword = enc(q).replace("%20", "+");
                safe_path(&keyword)?;
                format!("search/keyword/{keyword}/")
            }
            "search" if !label.is_empty() => tag(site, label)?,
            "search" | "latest" => "search/".into(),
            _ => return Err(UNSUPPORTED.into()),
        };
        let path = format!("{dir}page/{page}/");
        let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
        let cards = doc.select_first("div.image-list-item")?.is_some();
        let (rows, name, next) = if cards {
            (
                "div.image-list-item",
                ".image-list-item-title",
                "div.wp-pagenavi > a[rel=next]",
            )
        } else {
            (
                "#entry_list > li > a[href*='/image/']",
                "span:not(.posted)",
                "a.paginator_page[rel=next]",
            )
        };
        let mut books = vec![];
        for row in doc.select(rows)? {
            let href = if cards {
                let Some(a) = row.select_first("a[href*='/image/']")? else {
                    continue;
                };
                a.attr("href")
            } else {
                row.attr("href")
            };
            let route = links::path(site, &path, &href.ok_or(INVALID)?)?;
            let key = gallery(&route)?.to_owned();
            let title = row.select_first(name)?.ok_or(INVALID)?.text();
            let cover_url = row.select_first("img")?.and_then(|n| {
                let url = n.attr("src")?.replacen("http://", "https://", 1);
                links::absolute(site, &path, &url).ok()
            });
            books.push(BookItem {
                key,
                title,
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
        let site = self.site();
        if !site.nsfw || gallery(key)? != key {
            return Err(DENIED.into());
        }
        let doc = Node::parse(&get(&format!("{}/{key}/", site.base()))?)?;
        let title = doc
            .select_first("meta[property='og:title']")?
            .and_then(|n| n.attr("content"))
            .ok_or(INVALID)?;
        let cover_url = doc
            .select_first("meta[property='og:image']")?
            .and_then(|n| site.image(&n.attr("content")?).ok());
        Ok(BookDetails {
            key: key.into(),
            title: title
                .rsplit_once(" - ")
                .map(|v| v.0)
                .unwrap_or(&title)
                .into(),
            cover_url,
            genres: doc
                .select("#detail_tag a[href*='/tag/']")?
                .iter()
                .map(Node::text)
                .collect(),
            author: None,
            description: None,
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.details(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: "Gallery".into(),
            number: None,
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "gallery") {
            return Err(DENIED.into());
        }
        self.details(key)?;
        let path = format!("story/{}/", key.strip_prefix("image/").ok_or(DENIED)?);
        let doc = Node::parse(&get(&format!("{}/{path}", self.site().base()))?)?;
        doc.select("amp-img[src*='upload']:not(.related-thumbnail)")?
            .iter()
            .map(|n| links::absolute(self.site(), &path, &n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
