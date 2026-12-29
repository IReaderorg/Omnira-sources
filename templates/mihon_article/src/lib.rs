//! Keiyoushi src/all/kiutaku , src/all/xiutaku and src/all/buondua, 79b9d048914d,
//! Apache-2.0. Twenty-item blog listings; each article page is one chapter.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
    const EXPLICIT_LINKS: bool;
    const BUON_DUA: bool = false;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn article(site: &Site, key: &str) -> ResultOf<Node> {
    if !site.nsfw || key.contains(['?', ':']) || key.starts_with('/') {
        return Err(DENIED.into());
    }
    safe_path(key)?;
    let doc = Node::parse(&get(&format!("{}/{key}", site.base()))?)?;
    if doc.select_first(".article-header")?.is_none() {
        return Err(INVALID.into());
    }
    Ok(doc)
}

impl<C: Config> Family<C> {
    fn index(&self, key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
        let site = self.site();
        let doc = article(site, key)?;
        let mut chapters = vec![];
        let item = |n: u32| ChapterItem {
            key: chapter_key(key, &n.to_string()),
            title: format!("Page {n}"),
            number: Some(n as f32),
            date_upload: None,
        };
        if C::EXPLICIT_LINKS {
            let mut seen = std::collections::BTreeSet::new();
            for a in doc.select("nav.pagination:first-of-type a")? {
                let Ok(n) = a.text().trim().parse::<u32>() else {
                    continue;
                };
                if n == 0 || !seen.insert(n) {
                    continue;
                }
                let href = a.attr("href").ok_or(INVALID)?;
                let url = if href.starts_with('?') {
                    site.image(&format!("/{key}{href}"))?
                } else {
                    links::absolute(site, key, &href)?
                };
                chapters.push((item(n), url));
            }
        } else {
            let last = if C::BUON_DUA {
                doc.select("nav.pagination:first-of-type a.pagination-next")?
                    .last()
                    .and_then(|a| a.attr("href"))
                    .and_then(|url| {
                        url.split_once('?')?
                            .1
                            .split('&')
                            .find_map(|param| param.strip_prefix("page=")?.parse::<u32>().ok())
                    })
                    .unwrap_or(1)
            } else {
                doc.select_first(".pagination-list > span:last-child > a")?
                    .and_then(|a| a.text().trim().parse::<u32>().ok())
                    .unwrap_or(1)
            };
            if last > 512 {
                return Err(LIMIT.into());
            }
            for n in 1..=last {
                chapters.push((item(n), format!("{}/{key}?page={n}", site.base())));
            }
        }
        Ok(chapters)
    }
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        if C::BUON_DUA {
            vec![FilterDef::Text {
                id: "tag".into(),
                label: "Tag ID".into(),
            }]
        } else {
            vec![]
        }
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let site = self.site();
        if !site.nsfw {
            return Err(DENIED.into());
        }
        let offset = page
            .checked_sub(1)
            .and_then(|p| p.checked_mul(20))
            .ok_or(LIMIT)?;
        let route = match listing {
            "popular" => format!("hot?start={offset}"),
            "latest" => format!("?start={offset}"),
            "search" if C::BUON_DUA && q.is_empty() => {
                if let Some(tag) = filters
                    .iter()
                    .find(|f| f.id == "tag" && !f.value.is_empty())
                {
                    if !tag
                        .value
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                    {
                        return Err(DENIED.into());
                    }
                    format!("tag/{}&start={offset}", tag.value)
                } else {
                    format!("hot?start={offset}")
                }
            }
            "search" => format!("?search={}&start={offset}", enc(q)),
            _ => return Err(UNSUPPORTED.into()),
        };
        let doc = Node::parse(&get(&format!("{}/{route}", site.base()))?)?;
        let (rows, link, next) = if C::EXPLICIT_LINKS {
            (
                "div.blog > div.items-row",
                "a.item-link",
                "nav > a.pagination-next:not([disabled])",
            )
        } else {
            (
                ".blog > div",
                ".item-content .item-link",
                ".pagination-next:not([disabled])",
            )
        };
        let mut books = vec![];
        for row in doc.select(rows)? {
            let Some(a) = row.select_first(link)? else {
                continue;
            };
            let href = a.attr("href").ok_or(INVALID)?;
            let key = links::path(site, &route, &href)?;
            let title = if C::EXPLICIT_LINKS {
                row.select_first("h2")?
                    .map(|v| v.text())
                    .unwrap_or_else(|| "Cosplay".into())
            } else {
                a.text()
            };
            let cover_url = row
                .select_first("img")?
                .and_then(|n| links::absolute(site, &route, &n.attr("src")?).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(next)?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = article(self.site(), key)?;
        let tags = if C::EXPLICIT_LINKS {
            "div.article-tags a.tag > span"
        } else {
            ".article-tags .tags > .tag"
        };
        let mut description = None;
        let mut title = doc.select_first(".article-header")?.ok_or(INVALID)?.text();
        if C::BUON_DUA {
            if let Some((name, page)) = title.rsplit_once(" - ( Page ")
                && let Some((n, total)) = page.strip_suffix(" )").and_then(|v| v.split_once(" / "))
                && n.parse::<u32>().is_ok()
                && total.parse::<u32>().is_ok()
            {
                title = name.trim().to_string();
            }
            let info = doc
                .select(".article-info > strong")?
                .iter()
                .map(|n| n.text())
                .collect::<Vec<_>>()
                .join(" ")
                .replace("Buondua", "");
            if !info.trim().is_empty() {
                description = Some(info.trim().to_string());
            }
        } else if !C::EXPLICIT_LINKS {
            for info in doc.select(".article-info")? {
                if info.select_first("small")?.is_none() {
                    description = Some(info.text());
                    break;
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            genres: doc
                .select(tags)?
                .iter()
                .map(|n| n.text().trim_start_matches('#').to_string())
                .collect(),
            author: None,
            description,
            status: Some("Completed".into()),
            cover_url: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(self.index(key)?.into_iter().map(|(v, _)| v).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, url) = self
            .index(key)?
            .into_iter()
            .find(|(v, _)| v.key == part)
            .ok_or(DENIED)?;
        let path = url.strip_prefix(self.site().base()).ok_or(DENIED)?;
        let doc = Node::parse(&get(&url)?)?;
        doc.select(".article-fulltext img[src]")?
            .iter()
            .map(|img| links::absolute(self.site(), path, &img.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
