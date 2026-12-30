//! Keiyoushi src/all/jagodibuja, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{host::http, simple::encode_query_component as enc};
use serde_json::Value;

struct Comic {
    slug: &'static str,
    lang: &'static str,
    title: &'static str,
    cover: &'static str,
    category: Option<u32>,
    strips: bool,
}

const COMICS: &[Comic] = &[
    Comic {
        slug: "web-comic-living-with-hipstergirl-and-gamergirl-en",
        lang: "en",
        title: "Living with Hipstergirl and Gamergirl",
        cover: "2022/09/seccion-living-with-Hipster-1.png",
        category: Some(28),
        strips: true,
    },
    Comic {
        slug: "comic-lwhg-pag-1-english",
        lang: "en",
        title: "Living with Erika and Sophie",
        cover: "2026/10/fpface.webp",
        category: None,
        strips: false,
    },
    Comic {
        slug: "living-with-hipster-and-gamer-girl-es",
        lang: "es",
        title: "Living with Hipstergirl and Gamergirl",
        cover: "2022/09/seccion-living-with-Hipster.png",
        category: Some(7),
        strips: true,
    },
    Comic {
        slug: "comic-lwhg",
        lang: "es",
        title: "Living with Erika and Sophie",
        cover: "2026/10/fpface.webp",
        category: None,
        strips: false,
    },
    Comic {
        slug: "diario-magico",
        lang: "es",
        title: "Diario mágico",
        cover: "2022/09/seccion-diario-magico.png",
        category: Some(27),
        strips: false,
    },
];

fn comic(key: &str) -> ResultOf<&'static Comic> {
    COMICS
        .iter()
        .find(|c| c.slug == key)
        .ok_or_else(|| DENIED.into())
}

fn posts(query: &str, images: bool) -> ResultOf<Vec<Value>> {
    let fields = if images {
        "date_gmt,modified,link,title,content"
    } else {
        "date_gmt,modified,link,title"
    };
    let mut result = vec![];
    for i in 1..=6 {
        let url = format!(
            "{}/wp-json/wp/v2/posts?{query}&_fields={}&per_page=100&page={i}",
            SITE.base(),
            enc(fields)
        );
        let mut req = HostHttpRequest::get(&url);
        req.use_cookies = false;
        req.allow_redirects = false;
        let resp = http::request(&req)?;
        if resp.final_url != url || resp.status == 403 {
            return Err(DENIED.into());
        }
        if resp.status == 429 {
            return Err("source.rate_limited".into());
        }
        if resp.body.trim_start().starts_with('<') {
            return Err("source.verification".into());
        }
        if resp.status != 200 {
            return Err("source.unavailable".into());
        }
        if resp.body.len() > 2 * 1024 * 1024 {
            return Err(LIMIT.into());
        }
        let pages = resp
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("X-WP-TotalPages"))
            .map(|(_, s)| s.parse::<usize>().map_err(|_| INVALID))
            .transpose()?
            .unwrap_or(1);
        if pages > 6 {
            return Err(LIMIT.into());
        }
        let rows: Vec<Value> = serde_json::from_str(&resp.body).map_err(|_| INVALID)?;
        result.extend(rows);
        if i >= pages {
            return Ok(result);
        }
    }
    Err(LIMIT.into())
}

fn slug(row: &Value) -> ResultOf<String> {
    let path = links::path(&SITE, "", row["link"].as_str().ok_or(INVALID)?)?;
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .ok_or_else(|| INVALID.into())
}

fn strip(row: &Value, lang: &str) -> ResultOf<Option<String>> {
    let doc = Node::parse(row["content"]["rendered"].as_str().ok_or(INVALID)?)?;
    let Some(src) = doc.select_first("img")?.and_then(|n| n.attr("src")) else {
        return Ok(None);
    };
    let file = src.rsplit('/').next().ok_or(INVALID)?.to_lowercase();
    let Some((stem, _)) = file.rsplit_once('.') else {
        return Ok(None);
    };
    let mut fields = stem.split('-');
    let label = fields.next().ok_or(INVALID)?;
    if fields.any(|s| s.split('x').any(|d| d.parse::<u32>().is_err())) {
        return Ok(None);
    }
    if label.ends_with("en") != (lang == "en") {
        return Ok(None);
    }
    let n = label.strip_suffix("en").unwrap_or(label);
    Ok(n.parse::<u32>().ok().map(|_| n.into()))
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        comic(key).map(|c| c.lang).unwrap_or(SITE.lang)
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        for c in COMICS {
            if page == 1 && c.title.to_lowercase().contains(&q.to_lowercase()) {
                let d = self.details(c.slug)?;
                books.push(BookItem {
                    key: d.key,
                    title: d.title,
                    author: d.author,
                    cover_url: d.cover_url,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let c = comic(key)?;
        Ok(BookDetails {
            key: key.into(),
            title: format!("{} ({})", c.title, c.lang),
            author: Some("Jago".into()),
            cover_url: Some(format!("{}/wp-content/uploads/{}", SITE.base(), c.cover)),
            description: None,
            status: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let c = comic(key)?;
        let query = match c.category {
            Some(id) => format!("categories%5Bterms%5D={id}&categories%5Binclude_children%5D=true"),
            None => format!("slug={key}"),
        };
        let parts = posts(&query, false)?;
        let mut items = vec![];
        if c.strips {
            let last = parts
                .iter()
                .filter_map(|v| v["modified"].as_str())
                .max()
                .ok_or(INVALID)?;
            let mut seen = std::collections::HashSet::new();
            for row in posts(&format!("search=LWHG&after={}", enc(last)), true)? {
                let Some(n) = strip(&row, c.lang)? else {
                    continue;
                };
                if !seen.insert(n.clone()) {
                    continue;
                }
                let label = if c.lang == "en" { "comic" } else { "tira" };
                items.push(ChapterItem {
                    key: chapter_key(key, &slug(&row)?),
                    title: format!("LWHG {label} #{n}"),
                    number: None,
                    date_upload: None,
                });
            }
        }
        for row in parts {
            let id = slug(&row)?;
            if c.category.is_none() && key != id {
                return Err(DENIED.into());
            }
            let title = Node::parse(row["title"]["rendered"].as_str().ok_or(INVALID)?)?.text();
            items.push(ChapterItem {
                key: chapter_key(key, &id),
                title,
                number: None,
                date_upload: None,
            });
        }
        items.reverse();
        for (i, item) in items.iter_mut().enumerate() {
            item.number = Some((i + 1) as f32);
        }
        Ok(items)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        panels(part)
    }

    fn listed_pages(
        &self,
        _key: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let images = panels(&row.key)?;
        Ok(images.into_iter().map(|url| (url, None)).collect())
    }
}

fn panels(part: &str) -> ResultOf<Vec<String>> {
    let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let rows = posts(&format!("slug={}", enc(id)), true)?;
    let row = rows.first().ok_or(INVALID)?;
    if slug(row)? != id {
        return Err(DENIED.into());
    }
    let doc = Node::parse(row["content"]["rendered"].as_str().ok_or(INVALID)?)?;
    let mut linked = std::collections::HashMap::new();
    for a in doc.select("a[href]")? {
        let Some(img) = a.select_first("img[src]")? else {
            continue;
        };
        let href = a.attr("href").ok_or(INVALID)?;
        let ext = href.rsplit('.').next().unwrap_or("").to_lowercase();
        if matches!(ext.as_str(), "jpg" | "jpeg" | "webp" | "png") {
            linked.insert(img.attr("src").ok_or(INVALID)?, href);
        }
    }
    let mut out = vec![];
    for img in doc.select("img")? {
        let src = img.attr("src").ok_or(INVALID)?;
        let set = img.attr("srcset").unwrap_or_default();
        let best = set
            .split(',')
            .filter_map(|s| {
                let (file, width) = s.trim().split_once(' ')?;
                Some((width.strip_suffix('w')?.parse::<u32>().ok()?, file))
            })
            .max_by_key(|v| v.0);
        let url = linked
            .get(&src)
            .filter(|u| !set.contains(u.rsplit('/').next().unwrap_or("")))
            .map(String::as_str)
            .or_else(|| best.map(|v| v.1))
            .unwrap_or(&src);
        out.push(links::absolute(&SITE, "", url)?);
    }
    Ok(out)
}
