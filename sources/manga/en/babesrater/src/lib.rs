//! Public gallery indexes only. No accounts, votes or biographies. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.babesrater",
    name: "Babes Rater",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: false,
    origins: &["https://babesrater.com"],
    description: "Babes Rater public gallery lists and picture sections.",
};
const LIST: Select<'static> = Select {
    id: "list",
    label: "List",
    options: &[
        ("Hottest babes", "girls"),
        ("Hottest pictures", "girlpictures"),
        ("A", "a"),
        ("B", "b"),
        ("C", "c"),
        ("D", "d"),
        ("E", "e"),
        ("F", "f"),
        ("G", "g"),
        ("H", "h"),
        ("I", "i"),
        ("J", "j"),
        ("K", "k"),
        ("L", "l"),
        ("M", "m"),
        ("N", "n"),
        ("O", "o"),
        ("P", "p"),
        ("Q", "q"),
        ("R", "r"),
        ("S", "s"),
        ("T", "t"),
        ("U", "u"),
        ("V", "v"),
        ("W", "w"),
        ("X", "x"),
        ("Y", "y"),
        ("Z", "z"),
    ],
};
fn doc(path: &str) -> ResultOf<Node> {
    safe_path(path)?;
    if path.starts_with('/') || path.contains(':') {
        return Err(DENIED.into());
    }
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}
fn index(key: &str) -> ResultOf<Node> {
    if !key.starts_with("person/") || key.contains('?') || key.contains("/chapter/") {
        return Err(DENIED.into());
    }
    doc(key)
}
fn direct(p: &str) -> ResultOf<String> {
    let (kind, rest) = p.split_once('/').ok_or(DENIED)?;
    match kind {
        "person" | "infinite-scroll" => Ok(format!("person/{rest}")),
        "gallery" | "picture" => {
            let href = doc(p)?
                .select_first(".allLink a[href^='/person/']")?
                .and_then(|n| n.attr("href"))
                .ok_or(DENIED)?;
            links::path(&SITE, p, &href)
        }
        _ => Err(DENIED.into()),
    }
}
fn sections(key: &str) -> ResultOf<Vec<(ChapterItem, String, &'static str)>> {
    let d = index(key)?;
    let mut entries = vec![];
    for (section, param, label, selector) in [
        (
            "#nudePictures",
            "page",
            "Nude pictures",
            "#nudePictures li.getMorePartialLi a > img",
        ),
        (
            "#hrPictures",
            "pageHot",
            "HotnessRater pictures",
            "#hrPictures li.getMorePartialLiHot a > img",
        ),
    ] {
        let Some(n) = d.select_first(section)? else {
            continue;
        };
        if n.select_first("li")?.is_none() {
            continue;
        }
        let total = n
            .select(".pagination div")?
            .iter()
            .find_map(|node| {
                let s = node.text();
                let (first, last) = s.strip_prefix("Page ")?.split_once(" of ")?;
                first.parse::<u32>().ok()?;
                last.parse::<u32>().ok()
            })
            .ok_or(INVALID)?;
        if total > 500 {
            return Err(LIMIT.into());
        }
        for page in 1..=total {
            let ch = ChapterItem {
                key: chapter_key(key, &format!("{param}/{page}")),
                title: format!("{label}, page {page}"),
                number: Some((entries.len() + 1) as f32),
                date_upload: None,
            };
            entries.push((ch, format!("{key}?{param}={page}"), selector));
        }
    }
    for a in d.select("#galleriesContainer li.galleries a")? {
        let path = links::path(&SITE, key, &a.attr("href").ok_or(INVALID)?)?;
        if !path.starts_with("gallery/") {
            return Err(DENIED.into());
        }
        let ch = ChapterItem {
            key: chapter_key(key, &path),
            title: a.text(),
            number: Some((entries.len() + 1) as f32),
            date_upload: None,
        };
        entries.push((ch, path, ".galleryPics img"));
    }
    Ok(entries)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LIST.definition()]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if let Some(p) = q.strip_prefix("https://babesrater.com/") {
            let b = self.details(&direct(p)?)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: None,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let kind = if list == "popular" {
            "girls"
        } else {
            LIST.selected(f)?.unwrap_or("girls")
        };
        let hot = q.is_empty() && kind.len() > 1;
        let path = if hot {
            format!("hottest/{kind}")
        } else if !q.is_empty() {
            format!("search/searchbyname?name={}", enc(q))
        } else {
            format!("list-all-babes/{kind}/{page}")
        };
        let d = doc(&path)?;
        let (rows, link, img) = if hot {
            (".hottestLeft ol > li", "h2 a", ".hottestPic img")
        } else {
            ("li.picListAll", ".picListAllName a", "img")
        };
        let mut books = vec![];
        for row in d.select(rows)? {
            let a = row.select_first(link)?.ok_or(INVALID)?;
            let key = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            if !key.starts_with("person/") {
                continue;
            }
            let cover_url = row
                .select_first(img)?
                .and_then(|n| n.attr("data-src"))
                .and_then(|s| links::absolute(&SITE, &path, &s).ok());
            books.push(BookItem {
                key,
                title: a.text(),
                author: None,
                cover_url,
            });
        }
        let has_next_page = !hot
            && d.select("ul.pagination:not(.alphabet) li.active + li a")?
                .iter()
                .any(|n| n.text().parse::<u32>().is_ok());
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = index(key)?;
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("h1 [itemprop=name]")?.ok_or(INVALID)?.text(),
            cover_url: d
                .select_first("meta[property='og:image']")?
                .and_then(|n| n.attr("content"))
                .and_then(|v| SITE.image(&v).ok()),
            author: None,
            description: d.select_first("#nudePictures .numpics")?.map(|n| n.text()),
            status: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(sections(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, path, selector) = sections(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        doc(&path)?
            .select(selector)?
            .iter()
            .map(|img| {
                let raw = img.attr("data-src").ok_or(INVALID)?;
                links::absolute(&SITE, &path, &raw)
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
