//! Squarespace section paths, search and published item JSON. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as encode, templates::catalog::Select,
};
use serde_json::Value;
static SITE: Site = Site {
    id: "org.omnira.en.characterdesignreferences",
    name: "Character Design References",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: false,
    latest: false,
    origins: &["https://characterdesignreferences.com"],
    description: "Character Design References collections, interviews and galleries.",
};
const SECTION: Select = Select {
    id: "section",
    label: "Section",
    options: &[
        ("Art of Animation", "art-of-animation-1"),
        ("Artist of the Week", "artists-of-the-week"),
        ("Artist Interviews", "blog-interviews"),
        ("Challenge Winners", "winners1"),
        ("Challengers Spotlight", "challengers-spotlights"),
    ],
};
const PREFIX: [&str; 5] = [
    "art-of-animation-",
    "artist-of-the-week-",
    "blog-interviews-",
    "winners",
    "",
];
const GALLERY: &str = ".sqs-block-gallery:not(:has(.sqs-gallery-block-slideshow))";
#[derive(Default)]
struct Provider;
fn section(key: &str) -> ResultOf<usize> {
    safe_path(key)?;
    let (folder, slug) = key.split_once('/').ok_or(DENIED)?;
    if slug.is_empty() || slug.contains('/') || key.contains([':', '?']) {
        return Err(DENIED.into());
    }
    SECTION
        .options
        .iter()
        .enumerate()
        .position(|(i, (_, first))| {
            folder == *first
                || (!PREFIX[i].is_empty()
                    && folder
                        .strip_prefix(PREFIX[i])
                        .is_some_and(|s| s.parse::<u32>().is_ok()))
        })
        .ok_or_else(|| DENIED.into())
}
fn cover(raw: &str) -> Option<String> {
    let url = links::absolute(&SITE, "", raw).ok()?;
    let (base, query) = url.split_once('?').unwrap_or((&url, ""));
    let mut args = query
        .split('&')
        .filter(|s| !s.is_empty() && !s.starts_with("format="))
        .collect::<Vec<_>>();
    args.push("format=750w");
    SITE.image(&format!("{base}?{}", args.join("&"))).ok()
}
fn title(s: &str) -> ResultOf<String> {
    Ok(Node::parse(&format!("<textarea>{s}</textarea>"))?
        .select_first("textarea")?
        .ok_or(INVALID)?
        .text()
        .trim()
        .into())
}
fn item(key: &str) -> ResultOf<Value> {
    section(key)?;
    let mut root: Value =
        serde_json::from_str(&ajax(&SITE, &format!("/{key}?format=json"))?).map_err(|_| INVALID)?;
    if !root["item"]["body"].is_string() {
        return Err(INVALID.into());
    }
    Ok(root["item"].take())
}
fn gallery(v: &Value) -> ResultOf<Node> {
    Node::parse(v["body"].as_str().ok_or(INVALID)?)
}
fn images(body: &Node) -> ResultOf<Vec<Node>> {
    body.select(&format!("{GALLERY} img[data-image], [data-definition-name='website.components.imageLayout']:not(:has(a[href])) img[data-image]"))
}
fn collection(i: usize, page: u32) -> ResultOf<BookPage> {
    let prefix = PREFIX[i];
    let mut books = vec![];
    if page > 1 && prefix.is_empty() {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let slug = if page == 1 {
        SECTION.options[i].1.to_owned()
    } else {
        format!("{prefix}{page}")
    };
    let mut url = format!("{}/{slug}", SITE.base());
    let mut seen = std::collections::BTreeSet::new();
    loop {
        if seen.len() >= 6 || !seen.insert(url.clone()) {
            return Err(LIMIT.into());
        }
        let raw = match get(&url) {
            Err(s) if s == "source.removed" && books.is_empty() => {
                return Ok(BookPage {
                    books,
                    has_next_page: false,
                });
            }
            Err(s) if s == "source.authentication" && books.is_empty() => {
                return Ok(BookPage {
                    books,
                    has_next_page: !prefix.is_empty(),
                });
            }
            v => v?,
        };
        let doc = Node::parse(&raw)?;
        for article in doc.select("article.hentry")? {
            let a = article.select_first("h1.entry-title a")?.ok_or(INVALID)?;
            let key = links::path(&SITE, &slug, &a.attr("href").ok_or(INVALID)?)?;
            section(&key)?;
            let cover_url = article
                .select_first(".excerpt-thumb img")?
                .and_then(|n| n.attr("data-image"))
                .and_then(|s| cover(&s));
            books.push(BookItem {
                key,
                title: a.text(),
                author: None,
                cover_url,
            });
        }
        let Some(href) = doc.select_first("a#nextLink")?.and_then(|n| n.attr("href")) else {
            break;
        };
        url = if href.starts_with('?') {
            SITE.image(&format!("/{slug}{href}"))?
        } else {
            links::absolute(&SITE, &slug, &href)?
        };
        if url.split('?').next() != Some(format!("{}/{slug}", SITE.base()).as_str()) {
            return Err(DENIED.into());
        }
    }
    Ok(BookPage {
        books,
        has_next_page: !prefix.is_empty(),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![SECTION.definition()]
    }
    fn browse(&self, list: &str, q: &str, page: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        let q = q.trim();
        if list == "popular" || q.is_empty() {
            let first = SECTION.selected(fields)?.unwrap_or("art-of-animation-1");
            return collection(
                SECTION
                    .options
                    .iter()
                    .position(|p| p.1 == first)
                    .ok_or(INVALID)?,
                page,
            );
        }
        if let Some(key) = q
            .strip_prefix("https://characterdesignreferences.com/")
            .or_else(|| q.strip_prefix("https://www.characterdesignreferences.com/"))
        {
            let b = self.details(key.trim_end_matches('/'))?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let offset = page.checked_sub(1).ok_or(INVALID)?;
        let path = format!(
            "/api/search/GeneralSearch?q={}&p={offset}&size=200",
            encode(q)
        );
        let v: Value = serde_json::from_str(&ajax(&SITE, &path)?).map_err(|_| INVALID)?;
        let mut books = vec![];
        for row in v["items"].as_array().ok_or(INVALID)? {
            let Ok(key) = links::path(&SITE, "", row["itemUrl"].as_str().ok_or(INVALID)?) else {
                continue;
            };
            if section(&key).is_err() {
                continue;
            }
            books.push(BookItem {
                key,
                title: title(row["title"].as_str().ok_or(INVALID)?)?,
                author: None,
                cover_url: row["imageUrl"].as_str().and_then(cover),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) * 200 < v["totalCount"].as_u64().ok_or(INVALID)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let i = section(key)?;
        let v = item(key)?;
        let body = gallery(&v)?;
        let title = title(v["title"].as_str().ok_or(INVALID)?)?;
        let mut artists = vec![];
        if let Some(g) = body.select_first(GALLERY)? {
            for a in g.select(".image-slide-title")? {
                let name = a.text().replace('\u{200e}', "").trim().to_owned();
                if !name.is_empty() && !artists.contains(&name) {
                    artists.push(name);
                }
            }
        }
        let author = match i {
            1 | 2 => Some(title.clone()),
            3 if !artists.is_empty() => Some(artists.join(", ")),
            _ => None,
        };
        let mut genres = vec![SECTION.options[i].0.to_owned()];
        for k in ["categories", "tags"] {
            for name in v[k]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !genres.iter().any(|s| s == name) {
                    genres.push(name.into());
                }
            }
        }
        let mut lines = vec![format!("{} images", images(&body)?.len())];
        for n in body.select(".sqs-block-html, .sqs-block-gallery")? {
            if n.attr("class")
                .is_some_and(|s| s.split_whitespace().any(|s| s == "sqs-block-html"))
            {
                lines.push(n.text());
            } else if lines.len() > 1 {
                break;
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            genres,
            cover_url: v["assetUrl"].as_str().and_then(cover),
            description: Some(lines.join("\n\n")),
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let v = item(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: "Gallery".into(),
            date_upload: v["publishOn"].as_i64(),
            number: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "gallery") {
            return Err(DENIED.into());
        }
        images(&gallery(&item(key)?)?)?
            .into_iter()
            .map(|n| links::absolute(&SITE, key, &n.attr("data-image").ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
