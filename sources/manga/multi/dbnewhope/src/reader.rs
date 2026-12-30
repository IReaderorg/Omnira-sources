//! Keiyoushi src/all/dbnewhope, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::html::Node,
    templates::media::Edition as ComicEdition,
};

#[derive(Default)]
pub struct Provider;

struct Edition {
    lang: &'static str,
    name: &'static str,
    index: &'static str,
    landing: &'static str,
}
const EDITIONS: &[Edition] = &[
    Edition {
        lang: "en",
        name: "English",
        index: "english/chapters.php",
        landing: "english.php",
    },
    Edition {
        lang: "fr",
        name: "Français",
        index: "francais/chapitres.php",
        landing: "francais.php",
    },
    Edition {
        lang: "es",
        name: "Español",
        index: "espanol/capitulos.php",
        landing: "espanol.php",
    },
];

fn edition(key: &str) -> ResultOf<&'static Edition> {
    EDITIONS
        .iter()
        .find(|v| v.lang == key)
        .ok_or_else(|| DENIED.into())
}

fn page(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}

fn image(doc: &Node, path: &str) -> ResultOf<String> {
    let node = doc.select_first("img.manga-page")?.ok_or(INVALID)?;
    links::absolute(&SITE, path, &source(&node).ok_or(INVALID)?)
}

fn source(node: &Node) -> Option<String> {
    ["data-src", "src"]
        .into_iter()
        .filter_map(|a| node.attr(a))
        .find(|v| !v.trim().is_empty() && !v.starts_with("data:"))
}

fn number(title: &str) -> Option<f32> {
    let name = title.to_lowercase();
    for label in ["chapter", "chapitre", "capítulo", "capitulo"] {
        if let Some((_, tail)) = name.split_once(label) {
            let digits = tail
                .trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()?;
            return digits.parse::<u32>().ok().map(|n| n as f32);
        }
    }
    None
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        edition(key).map(|v| v.lang).unwrap_or(SITE.lang)
    }
    fn browse(&self, _: &str, q: &str, p: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let books = EDITIONS
            .iter()
            .map(|e| BookItem {
                key: e.lang.into(),
                title: format!("DB New Hope ({})", e.name),
                author: None,
                cover_url: None,
            })
            .filter(|v| p == 1 && v.title.to_lowercase().contains(&q.to_lowercase()))
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let e = edition(key)?;
        let doc = page(e.landing)?;
        let lines = doc
            .select("header p.masthead-subheading, section#sagas p")?
            .iter()
            .map(Node::text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let description = if lines.is_empty() {
            doc.select_first("meta[name=description]")?
                .and_then(|m| m.attr("content"))
        } else {
            Some(lines.join("\n\n"))
        };
        Ok(BookDetails {
            key: key.into(),
            title: format!("DB New Hope ({})", e.name),
            description,
            cover_url: doc
                .select_first("img.masthead-avatar")?
                .and_then(|img| links::absolute(&SITE, e.landing, &source(&img)?).ok()),
            status: None,
            author: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let path = edition(key)?.index;
        let mut chapters = vec![];
        for row in page(path)?.select("div.card")? {
            let Some(link) = row.select_first("a[href$='/01.php']")? else {
                continue;
            };
            let Some(title) = row
                .select_first("h5.card-title")?
                .map(|n| n.text())
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let url = links::path(&SITE, path, &link.attr("href").ok_or(INVALID)?)?;
            // Neutral legacy folders are shared. A named edition must match this index.
            let folder = url.split('/').next().ok_or(INVALID)?;
            if EDITIONS
                .iter()
                .any(|e| e.lang != key && e.index.split('/').next() == Some(folder))
            {
                continue;
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, &url),
                number: number(&title),
                title,
                date_upload: None,
            });
        }
        chapters.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let route = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let first = page(route)?;
        let count = first.select("div.nav select option")?.len().max(1);
        if count > 24 {
            return Err(LIMIT.into());
        }
        let mut images = vec![image(&first, route)?];
        for i in 2..=count {
            images.push(image(&page(&format!("{route}?page={i}"))?, route)?);
        }
        Ok(images)
    }
}

fn failure(err: String) -> Failure {
    match err.as_str() {
        DENIED => Failure::Permission,
        INVALID | LIMIT => Failure::InvalidResponse,
        UNSUPPORTED => Failure::Unsupported,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.subscription" => Failure::Subscription,
        "source.removed" => Failure::Removed,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    }
}

// Four requests per illustrated resolve. Revalidate membership and page count on
// every continuation, then spend the remaining two requests on unseen pages.
pub(super) fn selected(req: &Request, key: &str) -> Result<Page, Failure> {
    let offset = match req.cursor.as_deref() {
        None => 0,
        Some(cursor) => cursor
            .parse::<usize>()
            .ok()
            .filter(|i| *i >= 3 && *i < 512 && i % 2 == 1 && i.to_string() == cursor)
            .ok_or(Failure::InvalidResponse)?,
    };
    let chapter = Provider
        .chapters(&req.work_key)
        .map_err(failure)?
        .into_iter()
        .find(|row| row.key == key)
        .ok_or(Failure::Permission)?;
    let route = key.split_once("/chapter/").ok_or(Failure::Permission)?.1;
    let first = page(route).map_err(failure)?;
    let count = first
        .select("div.nav select option")
        .map_err(failure)?
        .len()
        .max(1);
    if offset >= count || count > 512 {
        return Err(Failure::InvalidResponse);
    }
    let mut urls = vec![];
    if offset == 0 {
        urls.push(image(&first, route).map_err(failure)?);
    }
    let start = (offset + 1).max(2);
    let end = (start + 1).min(count);
    for i in start..=end {
        let doc = page(&format!("{route}?page={i}")).map_err(failure)?;
        urls.push(image(&doc, route).map_err(failure)?);
    }
    let edition = ComicEdition {
        direction: Some(SITE.direction),
        language: Some(&req.work_key),
        ..ComicEdition::manga()
    };
    let mut part = edition.part(key, &chapter.title, edition.numbered_images(offset, urls)?);
    part.number = chapter.number.map(|n| n.to_string());
    Ok(Page {
        work: edition.work(&req.work_key, SITE.name, vec![part]),
        next_cursor: (end < count).then(|| end.to_string()),
    })
}
