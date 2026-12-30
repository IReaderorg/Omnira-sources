//! HYPERCOMIC. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
static SITE: Site = Site {
    id: "org.omnira.en.hypercomic",
    name: "HYPERCOMIC",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: false,
    latest: true,
    origins: &[
        "https://play.hypercomic.io",
        "https://d2gfgyilxd7m0r.cloudfront.net",
    ],
    description: "HYPERCOMIC weekday releases and free episodes.",
};
const DAY: Select<'static> = Select {
    id: "day",
    label: "Day",
    options: &[
        ("All", "7"),
        ("Monday", "1"),
        ("Tuesday", "2"),
        ("Wednesday", "3"),
        ("Thursday", "4"),
        ("Friday", "5"),
    ],
};
#[derive(Default)]
struct Provider;
fn id(s: &str) -> ResultOf<u32> {
    s.parse().map_err(|_| DENIED.into())
}
fn doc(key: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!(
        "{}/Webtoon/episode/{}/1/",
        SITE.base(),
        id(key)?
    ))?)
}
fn work(path: &str) -> ResultOf<String> {
    let part = path
        .strip_prefix("Webtoon/episode/")
        .or_else(|| path.strip_prefix("Webtoon/episodeview/"))
        .ok_or(DENIED)?;
    Ok(id(part.split('/').next().ok_or(INVALID)?)?.to_string())
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![DAY.definition()]
    }
    fn browse(&self, listing: &str, q: &str, p: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        if p == 0 {
            return Err(INVALID.into());
        }
        let mut books = vec![];
        let mut has_next_page = false;
        if let Some(path) = q.strip_prefix(&format!("{}/", SITE.base())) {
            let b = self.details(&work(path)?)?;
            books.push(BookItem {
                key: b.key,
                title: b.title,
                author: b.author,
                cover_url: b.cover_url,
            });
        } else if listing == "popular" || !q.is_empty() {
            if p != 1 {
                return Err(UNSUPPORTED.into());
            }
            let route = "/Webtoon/searchlist";
            let (raw, sel) = if q.is_empty() {
                (
                    get(&format!("{}{route}", SITE.base()))?,
                    "ul.search_list > li > a",
                )
            } else {
                (
                    form_lookup(&SITE, route, &format!("searchval={}", enc(q)))?,
                    "#searchcont > li > a",
                )
            };
            for a in Node::parse(&raw)?.select(sel)? {
                let key = work(&links::path(&SITE, route, &a.attr("href").ok_or(INVALID)?)?)?;
                books.push(BookItem {
                    key,
                    title: a.select_first(".title")?.ok_or(INVALID)?.text(),
                    author: None,
                    cover_url: a
                        .select_first("img")?
                        .and_then(|v| links::absolute(&SITE, route, &v.attr("src")?).ok()),
                });
            }
        } else {
            let day = if listing == "latest" {
                "7"
            } else {
                DAY.selected(fields)?.unwrap_or("7")
            };
            let raw = ajax(
                &SITE,
                &format!("/Webtoon?page={p}&vtype=ajax&weekday={day}&lang=en"),
            )?;
            let result: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
            has_next_page = u64::from(p) < result["totalpage"].as_u64().ok_or(INVALID)?;
            for row in result["data"].as_array().ok_or(INVALID)? {
                let Some(key) = row["CONT_IDX"].as_str() else {
                    continue;
                };
                let cover_url = row["THUMBNAIL"]
                    .as_str()
                    .and_then(|s| SITE.image(&format!("{}/{s}", SITE.origins[1])).ok());
                books.push(BookItem {
                    key: id(key)?.to_string(),
                    title: row["TITLE"].as_str().ok_or(INVALID)?.trim().into(),
                    author: None,
                    cover_url,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = doc(key)?;
        let mut lines = vec![];
        for child in d.select(".info_text > *")? {
            if child.text() == "Details" {
                break;
            }
            if child.outer_html().starts_with("<p") {
                lines.push(child.text());
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: d
                .select_first(".contents_wrap .text-xl")?
                .ok_or(INVALID)?
                .text(),
            author: d
                .select_first(".contents_wrap p.font-light")?
                .map(|v| v.text()),
            description: Some(lines.join("\n\n")),
            status: None,
            genres: d
                .select(".contents_wrap a[href='#']")?
                .iter()
                .map(|n| n.text())
                .collect(),
            cover_url: d
                .select_first(".contents_wrap img")?
                .and_then(|n| SITE.image(&n.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let d = doc(key)?;
        let count = d
            .select("script")?
            .iter()
            .find_map(|n| {
                let html = n.outer_html();
                if !html.contains("function goPage") {
                    return None;
                }
                let tail = html
                    .split_once("totalPage")?
                    .1
                    .trim_start()
                    .strip_prefix('=')?
                    .trim_start();
                tail.split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
            .ok_or(INVALID)?;
        if count > 12 {
            return Err(LIMIT.into());
        }
        let mut chapters = vec![];
        for p in 1..=count {
            let raw;
            let doc = if p == 1 {
                &d
            } else {
                raw = Node::parse(&ajax(
                    &SITE,
                    &format!("/Webtoon/episode/{key}/{p}/2/asc?vtype=ajax"),
                )?)?;
                &raw
            };
            for a in doc.select(".webtoon_list_type_06 a")? {
                let code = a.attr("onclick").ok_or(INVALID)?;
                if code.contains("webtoonpay") {
                    continue;
                }
                let episode = id(code
                    .split_once("viewPage('")
                    .and_then(|v| v.1.split_once('\''))
                    .ok_or(DENIED)?
                    .0)?;
                chapters.push(ChapterItem {
                    key: chapter_key(key, &episode.to_string()),
                    title: a.select_first(".title")?.ok_or(INVALID)?.text(),
                    number: None,
                    date_upload: None,
                });
            }
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let id = part.rsplit('/').next().ok_or(DENIED)?;
        let path = format!("Webtoon/episodeview/{key}/{id}/1/1/asc");
        let d = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        d.select(".webtoon_view img")?
            .iter()
            .map(|n| links::absolute(&SITE, &path, &n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
