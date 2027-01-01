//! Keiyoushi src/all/holonometria, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use mihon_illustrated::links::{absolute, path};
use omnira_source_sdk::templates::catalog::Select;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("English", "en"),
        ("日本語", "ja"),
        ("Bahasa Indonesia", "id"),
    ],
};

fn root(lang: &str) -> &'static str {
    match lang {
        "ja" => "alt/holonometria/manga/",
        "id" => "id/alt/holonometria/manga/",
        _ => "en/alt/holonometria/manga/",
    }
}

fn edition(key: &str) -> ResultOf<&'static str> {
    safe_path(key)?;
    ["en", "ja", "id"]
        .into_iter()
        .find(|lang| key.starts_with(root(lang)) && !key.contains('?'))
        .ok_or_else(|| DENIED.into())
}

fn link(node: &Node, base: &str) -> ResultOf<String> {
    let raw = node
        .select_first("a")?
        .and_then(|n| n.attr("href"))
        .ok_or(INVALID)?;
    let route = path(&SITE, base, &raw)?;
    if route.ends_with('~') || route.contains("//") {
        return Err(DENIED.into());
    }
    Ok(route)
}

fn cover(node: &Node, base: &str, selector: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .and_then(|n| n.attr("src"))
        .and_then(|s| absolute(&SITE, base, &s).ok()))
}

fn doc(route: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{route}", SITE.base()))?)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        edition(key).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition()]
    }

    fn browse(&self, _: &str, q: &str, page: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(fields)?.unwrap_or("en");
        let mut books = vec![];
        if page == 1 {
            let base = root(lang);
            let q = q.to_lowercase();
            for item in doc(base)?.select(".manga__item")? {
                let title = item.select_first(".manga__title")?.ok_or(INVALID)?.text();
                if !title.to_lowercase().contains(&q) {
                    continue;
                }
                let mut key = link(&item, base)?;
                if edition(&key)? != lang {
                    return Err(DENIED.into());
                }
                // The host rejects empty key components. Keep a terminal
                // marker for a directory while retaining the old ABI 1 route.
                if key.ends_with('/') {
                    key.push('~');
                }
                books.push(BookItem {
                    key,
                    title,
                    author: None,
                    cover_url: cover(&item, base, "img")?,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        edition(key)?;
        let route = key.strip_suffix('~').unwrap_or(key);
        let doc = doc(route)?;
        let mut author = None;
        if let Some(info) = doc.select_first(".manga-detail__person")? {
            for line in info.outer_html().split("<br") {
                let text = Node::parse(line.split_once('>').map(|s| s.1).unwrap_or(line))?.text();
                if let Some((role, name)) = text.split_once([':', '：'])
                    && ["manga", "gambar", "漫画"]
                        .iter()
                        .any(|s| role.to_lowercase().contains(s))
                {
                    author = Some(name.trim().to_owned());
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: doc
                .select_first(".alt-nav__met-sub-link.is-current")?
                .ok_or(INVALID)?
                .text(),
            author,
            description: doc
                .select_first(".manga-detail__caption")?
                .map(|n| n.text()),
            cover_url: cover(&doc, route, ".manga-detail__thumb img")?,
            status: None,
            genres: vec![],
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let lang = edition(key)?;
        let mut chapters = vec![];
        let route = key.strip_suffix('~').unwrap_or(key);
        for item in doc(route)?
            .select(".manga-detail__list .manga-detail__list-item")?
            .iter()
            .rev()
        {
            let mut target = link(item, route)?;
            if edition(&target)? != lang {
                return Err(DENIED.into());
            }
            if !key.ends_with('/') && target.ends_with('/') {
                target.push('~');
            }
            if key.len() + 9 + target.len() > 256 {
                return Err(LIMIT.into());
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, &target),
                title: item
                    .select_first(".manga-detail__list-title")?
                    .ok_or(INVALID)?
                    .text()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                number: None,
                date_upload: None,
            });
        }
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        read_pages(key)
    }

    fn listed_pages(
        &self,
        _work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(read_pages(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn read_pages(key: &str) -> ResultOf<Vec<String>> {
    let path = key.split_once("/chapter/").ok_or(DENIED)?.1;
    let path = path.strip_suffix('~').unwrap_or(path);
    doc(path)?
        .select(".manga-detail__swiper-wrapper img")?
        .iter()
        .map(|img| absolute(&SITE, path, &img.attr("src").ok_or(INVALID)?))
        .collect()
}
