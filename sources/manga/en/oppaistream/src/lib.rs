//! Oppai Stream public catalog and image document. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.oppaistream",
    name: "Oppai Stream",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: true,
    latest: true,
    origins: &["https://read.oppai.stream", "https://myspacecat.pictures"],
    description: "Oppai Stream manhwa search and ordered chapter images.",
};
const SORT: Select<'static> = Select {
    id: "order",
    label: "Sort by",
    options: &[
        ("Default", ""),
        ("A-Z", "az"),
        ("Z-A", "za"),
        ("Recently Released", "recent"),
        ("Oldest Releases", "old"),
        ("Most Views", "views"),
        ("Highest Rated", "rating"),
        ("Recently Uploaded", "uploaded"),
    ],
};
fn query<'a>(url: &'a str, id: &str) -> ResultOf<&'a str> {
    let value = url
        .split_once('?')
        .ok_or(INVALID)?
        .1
        .split('&')
        .filter_map(|s| s.split_once('='))
        .find(|v| v.0 == id)
        .ok_or(INVALID)?
        .1;
    if value.is_empty()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}
fn link(raw: &str) -> ResultOf<String> {
    let path = raw.strip_prefix("https://read.oppai.stream").unwrap_or(raw);
    let decoded = if let Some(dest) = path.strip_prefix("/fw?to=") {
        links::decode(dest, true)?
    } else {
        raw.into()
    };
    let url = links::absolute(&SITE, "", &decoded)?;
    if !url.starts_with("https://read.oppai.stream/") {
        return Err(DENIED.into());
    }
    Ok(url)
}
fn book(key: &str) -> ResultOf<(Node, Option<i64>)> {
    if query(&format!("?m={key}"), "m")? != key {
        return Err(DENIED.into());
    }
    let r = response(&format!("{}/manhwa?m={key}", SITE.base()))?;
    Ok((Node::parse(&r.body)?, time::origin_date(&r).ok()))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            FilterDef::Text {
                id: "genres".into(),
                label: "Include genre slugs".into(),
            },
            FilterDef::Text {
                id: "blacklist".into(),
                label: "Exclude genre slugs".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if q.starts_with("https://read.oppai.stream/") {
            let b = self.details(query(&link(q)?, "m")?)?;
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
        let order = match list {
            "popular" => "views",
            "latest" => "uploaded",
            _ => SORT.selected(f)?.unwrap_or(""),
        };
        let mut p = format!("api-search.php?text={}&order={order}", enc(q));
        if list == "search" {
            for id in ["genres", "blacklist"] {
                let values = f
                    .iter()
                    .find(|v| v.id == id)
                    .map_or("", |v| v.value.as_str());
                let tags = values
                    .split(',')
                    .map(|s| s.trim().to_lowercase().replace(' ', ""))
                    .collect::<Vec<_>>()
                    .join(",");
                p.push_str(&format!("&{id}={}", enc(&tags)));
            }
        }
        p.push_str(&format!("&page={page}&limit=36"));
        let d = Node::parse(&get(&format!("{}/{p}", SITE.base()))?)?;
        let mut books = vec![];
        for a in d.select("div.in-grid > a")? {
            let url = link(&a.attr("href").ok_or(INVALID)?)?;
            books.push(BookItem {
                key: query(&url, "m")?.into(),
                title: a.select_first("h3.man-title")?.ok_or(INVALID)?.text(),
                cover_url: a
                    .select_first("img.read-cover")?
                    .and_then(|n| n.attr("src"))
                    .and_then(|s| SITE.image(&s).ok()),
                author: None,
            });
        }
        Ok(BookPage {
            has_next_page: books.len() >= 36,
            books,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (d, _) = book(key)?;
        let info = d.select_first(".manhwa-info-in")?.ok_or(INVALID)?;
        let heading = info.select_first("h1")?.ok_or(INVALID)?;
        let full = heading.text();
        let title = full
            .rsplit_once("By")
            .map_or(full.as_str(), |v| v.0)
            .trim()
            .into();
        Ok(BookDetails {
            key: key.into(),
            title,
            author: heading.select_first("a.red")?.map(|n| n.text()),
            status: None,
            description: info.select_first(".description")?.map(|n| n.text()),
            genres: info
                .select(".genres h5")?
                .iter()
                .map(|n| n.text())
                .collect(),
            cover_url: d
                .select_first(".cover-img")?
                .and_then(|n| n.attr("src"))
                .and_then(|s| SITE.image(&s).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (d, now) = book(key)?;
        let mut chapters = vec![];
        for a in d.select(".sort-chapters > a")? {
            let url = link(&a.attr("href").ok_or(INVALID)?)?;
            if query(&url, "m")? != key {
                return Err(DENIED.into());
            }
            let ch = query(&url, "c")?;
            chapters.push(ChapterItem {
                key: chapter_key(key, ch),
                title: a.select_first("div > h4")?.ok_or(INVALID)?.text(),
                number: None,
                date_upload: a
                    .select_first("div > h6")?
                    .and_then(|n| time::age(now?.div_euclid(86400000) * 86400000, &n.text())),
            });
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let ch = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let p = format!("manhwa/im.php?f-m={key}&c={ch}");
        let cdn = Site {
            origins: &SITE.origins[1..],
            ..SITE
        };
        let doc = Node::parse(&get(&format!("{}/{p}", cdn.base()))?)?;
        doc.select("img")?
            .into_iter()
            .map(|n| links::absolute(&cdn, &p, &n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
