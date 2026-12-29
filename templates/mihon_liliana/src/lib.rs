//! Keiyoushi lib-multisrc/liliana, 79b9d048914d. Apache-2.0.
//! Only anonymous, publicly indexed chapter records may supply the AJAX id.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use std::{collections::HashSet, marker::PhantomData};

pub trait Config: Default {
    fn site() -> &'static Site;
    const KOMA: bool = false;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn link(node: &Node) -> ResultOf<String> {
    node.attr("href").ok_or_else(|| INVALID.into())
}

fn src(node: &Node, attrs: &[&str]) -> ResultOf<String> {
    attrs
        .iter()
        .find_map(|a| node.attr(a).filter(|s| !s.is_empty()))
        .ok_or_else(|| INVALID.into())
}

fn text(node: &Node, sel: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(sel)?
        .map(|n| n.text().trim().to_owned())
        .filter(|s| !s.is_empty()))
}

fn series(key: &str) -> ResultOf<()> {
    safe_path(key)?;
    let slug = key
        .trim_end_matches('/')
        .strip_prefix("manga/")
        .ok_or(DENIED)?;
    if slug.is_empty() || slug.contains(['/', '?', ':']) {
        return Err(DENIED.into());
    }
    Ok(())
}

fn query(site: &Site, koma: bool, filters: &[FilterValue]) -> ResultOf<String> {
    if filters.iter().all(|v| v.value.trim().is_empty()) {
        return Ok(String::new());
    }
    let doc = Node::parse(&get(&format!("{}/filter", site.base()))?)?;
    let mut pairs = vec![];
    for input in filters {
        if input.value.trim().is_empty() {
            continue;
        }
        let (selector, attr) = match input.id.as_str() {
            "genres" | "notGenres" if koma => ("div.genre-item", "data-id"),
            "genres" | "notGenres" => ("div.advanced-genres > div > .advance-item", "data-genre"),
            "chapter_count" if koma => ("#select-minchapter > option", "value"),
            "chapter_count" => ("#select-count > option", "value"),
            "status" => ("#select-status > option", "value"),
            "sex" => ("#select-gender > option", "value"),
            "sort" => ("#select-sort > option", "value"),
            _ => return Err(INVALID.into()),
        };
        let options = doc.select(selector)?;
        let mut values = vec![];
        for label in input.value.split(',') {
            let row = options
                .iter()
                .find(|o| o.text().trim().eq_ignore_ascii_case(label.trim()))
                .ok_or(INVALID)?;
            let id = if attr == "value" {
                if !values.is_empty() {
                    return Err(INVALID.into());
                }
                row.attr(attr)
            } else {
                row.select_first(&format!("span[{attr}]"))?
                    .and_then(|n| n.attr(attr))
            };
            values.push(id.ok_or(INVALID)?);
        }
        pairs.push(format!("{}={}", input.id, enc(&values.join(","))));
    }
    Ok(format!("?{}", pairs.join("&")))
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        [
            ("genres", "Include genres"),
            ("notGenres", "Exclude genres"),
            ("chapter_count", "Chapter count"),
            ("status", "Status"),
            ("sex", "Audience"),
            ("sort", "Sort"),
        ]
        .into_iter()
        .map(|(id, label)| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        })
        .collect()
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
        let site = C::site();
        let path = match listing {
            "popular" if C::KOMA => format!("all-manga/{page}/?sort=views"),
            "popular" => format!("ranking/week/{page}"),
            "latest" if C::KOMA => format!("all-manga/{page}/?sort=latest-updated"),
            "latest" => format!("all-manga/{page}/?sort=last_update&status=0"),
            "search" if !q.is_empty() => format!("search/{page}/?keyword={}", enc(q)),
            "search" => format!("filter/{page}/{}", query(site, C::KOMA, fields)?),
            _ => return Err(UNSUPPORTED.into()),
        };
        let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
        let (selector, title, image, next) = if C::KOMA {
            (
                "div.items div.item",
                "figcaption h3 a",
                "div.image img",
                "ul.pagination li.active + li a",
            )
        } else {
            (
                "div#main div.grid > div",
                ".text-center a",
                "img",
                ".blog-pager > span.pagecurrent + span",
            )
        };
        let mut books = vec![];
        for row in doc.select(selector)? {
            let Some(a) = row.select_first(title)? else {
                continue;
            };
            let key = links::path(site, &path, &link(&a)?)?;
            series(&key)?;
            let attrs: &[&str] = if C::KOMA {
                &["data-original"]
            } else {
                &["data-lazy-src", "data-src", "src"]
            };
            let cover_url = row
                .select_first(image)?
                .and_then(|img| links::absolute(site, &path, &src(&img, attrs).ok()?).ok());
            books.push(BookItem {
                key,
                title: a.text(),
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
        series(key)?;
        let doc = Node::parse(&get(&format!("{}/{key}", C::site().base()))?)?;
        let (name, cover, author, genres, status, desc) = if C::KOMA {
            (
                "article#item-detail h1.title-detail",
                "div.col-image img",
                "li.author p.col-xs-8",
                "li.kind p.col-xs-8 a",
                "li.status p.col-xs-8",
                "div.detail-content > p",
            )
        } else {
            (
                ".a2 header h1",
                ".a1 > figure img",
                "div.y6x11p i.fas.fa-user + span.dt",
                ".a2 div > a[rel='tag'].label",
                "div.y6x11p i.fas.fa-rss + span.dt",
                "div#syn-target",
            )
        };
        let attrs: &[&str] = if C::KOMA {
            &["src"]
        } else {
            &["data-lazy-src", "data-src", "src"]
        };
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, name)?.ok_or(INVALID)?,
            author: text(&doc, author)?.filter(|s| s != "未詳"),
            cover_url: doc
                .select_first(cover)?
                .and_then(|n| links::absolute(C::site(), key, &src(&n, attrs).ok()?).ok()),
            description: text(&doc, desc)?,
            status: text(&doc, status)?,
            genres: doc.select(genres)?.iter().map(Node::text).collect(),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        series(key)?;
        let doc = Node::parse(&get(&format!("{}/{key}", C::site().base()))?)?;
        let (rows, a) = if C::KOMA {
            ("#nt_listchapter li.row", "div.chapter a")
        } else {
            ("ul > li.chapter", "a")
        };
        let mut chapters = vec![];
        let mut seen = HashSet::new();
        for row in doc.select(rows)? {
            let Some(anchor) = row.select_first(a)? else {
                continue;
            };
            let path = links::path(C::site(), key, &link(&anchor)?)?;
            if !seen.insert(path.clone()) {
                continue;
            }
            let date_upload = row
                .select_first("time[datetime]")?
                .and_then(|t| t.attr("datetime"))
                .and_then(|t| t.parse::<i64>().ok())
                .and_then(|t| t.checked_mul(1000));
            chapters.push(ChapterItem {
                key: chapter_key(key, &path),
                title: anchor.text(),
                date_upload,
                number: None,
            });
        }
        chapters.reverse();
        Ok(chapters)
    }

    fn images(&self, key: &str, chapter: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == chapter) {
            return Err(DENIED.into());
        }
        let path = chapter.split_once("/chapter/").ok_or(DENIED)?.1;
        let base = C::site().base();
        let doc = Node::parse(&get(&format!("{base}/{path}"))?)?;
        let id = doc
            .select("script")?
            .iter()
            .find_map(|node| {
                let script = node.outer_html();
                let value = script
                    .split_once("const CHAPTER_ID = ")?
                    .1
                    .split_once(';')?
                    .0
                    .trim();
                value.parse::<u64>().ok()
            })
            .ok_or(DENIED)?;
        let data: serde_json::Value =
            serde_json::from_str(&get(&format!("{base}/ajax/image/list/chap/{id}"))?)
                .map_err(|_| INVALID)?;
        if data["status"] != true {
            return Err(DENIED.into());
        }
        let doc = Node::parse(data["html"].as_str().ok_or(INVALID)?)?;
        if C::KOMA {
            return doc
                .select("div.page-chapter img")?
                .iter()
                .map(|img| links::absolute(C::site(), path, &src(img, &["data-original", "src"])?))
                .collect();
        }
        let indexed = doc.select_first("div.separator[data-index]")?.is_some();
        let mut pages = vec![];
        for (pos, row) in doc.select("div.separator")?.iter().enumerate() {
            let index = if indexed {
                let Some(value) = row.attr("data-index") else {
                    continue;
                };
                value.parse::<usize>().map_err(|_| INVALID)?
            } else {
                pos
            };
            let Some(anchor) = row.select_first("a")? else {
                continue;
            };
            let href = link(&anchor)?;
            let lower = href.to_ascii_lowercase();
            if lower.contains("loading_comments")
                || lower.split('?').next().ok_or(INVALID)?.ends_with(".svg")
            {
                continue;
            }
            pages.push((index, links::absolute(C::site(), path, &href)?));
        }
        pages.sort_by_key(|p| p.0);
        Ok(pages.into_iter().map(|(_, url)| url).collect())
    }
}
