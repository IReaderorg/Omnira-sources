//! MangaKatana book and server selection, static reader arrays. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::{html::Node, utilities::html_rows},
    simple::encode_query_component as enc,
    templates::catalog::Select,
};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.mangakatana",
    name: "MangaKatana",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://mangakatana.com"],
    description: "MangaKatana search, manga index and chapter server selection.",
};
const SERVER: Select<'static> = Select {
    id: "server",
    label: "Server preference",
    options: &[("Server 1", "1"), ("Server 2", "mk"), ("Server 3", "3")],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Text search by",
    options: &[("Title", "book_name"), ("Author", "author")],
};
const MODE: Select<'static> = Select {
    id: "mode",
    label: "Genre inclusion mode",
    options: &[("And", "and"), ("Or", "or")],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Sort by",
    options: &[
        ("Latest update", "latest"),
        ("New manga", "new"),
        ("A-Z", "az"),
        ("Number of chapters", "numc"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Cancelled", "0"),
        ("Ongoing", "1"),
        ("Completed", "2"),
    ],
};
fn route(list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<String> {
    if list == "popular" {
        return Ok(format!("manga/page/{page}"));
    }
    if list == "latest" {
        return Ok(format!("page/{page}"));
    }
    if !q.is_empty() {
        return Ok(format!(
            "page/{page}?search={}&search_by={}",
            enc(q),
            TYPE.selected(f)?.unwrap_or("book_name")
        ));
    }
    let mut p = format!("manga/page/{page}?filter=1");
    for id in ["include", "exclude"] {
        if let Some(field) = f.iter().find(|v| v.id == id) {
            let tags = field
                .value
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_lowercase().replace(' ', "-"))
                .collect::<Vec<_>>();
            if !tags.is_empty() {
                p.push_str(&format!("&{id}={}", enc(&tags.join("_"))));
            }
        }
    }
    p.push_str(&format!(
        "&include_mode={}&order={}",
        MODE.selected(f)?.unwrap_or("and"),
        ORDER.selected(f)?.unwrap_or("latest")
    ));
    if let Some(status) = STATUS.selected(f)?.filter(|s| !s.is_empty()) {
        p.push_str(&format!("&status={status}"));
    }
    let chapters = match f
        .iter()
        .find(|v| v.id == "chapters")
        .map(|v| v.value.trim())
    {
        None | Some("") => "1",
        Some("-1") => "e1",
        Some(s) => s,
    };
    Ok(format!("{p}&chapters={}", enc(chapters)))
}
fn split(key: &str) -> ResultOf<(&str, &str)> {
    let (sv, p) = key.split_once('/').ok_or(DENIED)?;
    safe_path(p)?;
    let slug = p.strip_prefix("manga/").ok_or(DENIED)?;
    if !matches!(sv, "1" | "mk" | "3")
        || slug.is_empty()
        || slug.contains(['/', ':', '?'])
        || slug == "page"
    {
        return Err(DENIED.into());
    }
    Ok((sv, p))
}
fn doc(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&SITE.image(&format!("/{path}"))?)?)
}
fn date(raw: &str) -> Option<i64> {
    let mut fields = raw.split('-');
    let (m, d, y) = (fields.next()?, fields.next()?, fields.next()?);
    time::timestamp(&format!("UTC, {d} {m} {y} 00:00:00 GMT"))
}
fn parse(doc: &Node, p: &str) -> ResultOf<Vec<String>> {
    for script in doc.select("script")? {
        let raw = script.outer_html();
        let Some((_, tail)) = raw
            .split_once("data-src',")
            .or_else(|| raw.split_once("data-src\","))
        else {
            continue;
        };
        let name = tail
            .trim_start()
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .ok_or(INVALID)?;
        if name.is_empty() || name.len() > 80 {
            continue;
        }
        let Some((_, array)) = raw.split_once(&format!("var {name}=[")) else {
            continue;
        };
        let mut array = array.split_once(']').ok_or(INVALID)?.0.trim();
        let mut out = vec![];
        while !array.is_empty() {
            let (url, rest) = array
                .strip_prefix('\'')
                .and_then(|v| v.split_once('\''))
                .ok_or(INVALID)?;
            out.push(links::absolute(&SITE, p, url)?);
            if out.len() > 512 {
                return Err(LIMIT.into());
            }
            let rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            array = rest.strip_prefix(',').ok_or(INVALID)?.trim_start();
        }
        return Ok(out);
    }
    Err(INVALID.into())
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SERVER.definition(),
            TYPE.definition(),
            FilterDef::Text {
                id: "include".into(),
                label: "Included genres, comma separated".into(),
            },
            FilterDef::Text {
                id: "exclude".into(),
                label: "Excluded genres, comma separated".into(),
            },
            MODE.definition(),
            ORDER.definition(),
            STATUS.definition(),
            FilterDef::Text {
                id: "chapters".into(),
                label: "Minimum chapters (-1 for one-shots)".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let sv = SERVER.selected(f)?.unwrap_or("1");
        if let Some(raw) = q.strip_prefix("https://mangakatana.com/manga/") {
            let b = self.details(&format!(
                "{sv}/manga/{}",
                raw.split('/').next().ok_or(INVALID)?
            ))?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    cover_url: b.cover_url,
                    author: b.author,
                }],
                has_next_page: false,
            });
        }
        let p = route(list, q, page, f)?;
        let doc = match doc(&p) {
            Err(s) if list == "search" && s == "source.removed" => {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            r => r?,
        };
        let mut books = vec![];
        for card in doc.select("div#book_list > div.item")? {
            let a = card.select_first("div.text > h3 > a")?.ok_or(INVALID)?;
            let key = format!(
                "{sv}/{}",
                links::path(&SITE, &p, &a.attr("href").ok_or(INVALID)?)?.trim_end_matches('/')
            );
            split(&key)?;
            books.push(BookItem {
                key,
                title: a.text(),
                author: None,
                cover_url: card
                    .select_first("img")?
                    .and_then(|n| n.attr("src"))
                    .and_then(|v| links::absolute(&SITE, &p, &v).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("a.next.page-numbers")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (_, p) = split(key)?;
        let d = doc(p)?;
        let names = d
            .select(".author")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        let desc = d
            .select(".alt_name,.summary > p")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("h1.heading")?.ok_or(INVALID)?.text(),
            author: (!names.is_empty()).then(|| names.join(", ")),
            genres: d.select(".genres > a")?.iter().map(|n| n.text()).collect(),
            status: d.select_first(".value.status")?.map(|n| n.text()),
            description: (!desc.is_empty()).then(|| desc.join("\n\n")),
            cover_url: d
                .select_first("div.media div.cover img")?
                .and_then(|n| n.attr("src"))
                .and_then(|v| links::absolute(&SITE, p, &v).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, p) = split(key)?;
        let mut out = vec![];
        let html = get(&SITE.image(&format!("/{p}"))?)?;
        // Extract fields together. A standalone tr fragment loses its cells.
        let fields = [
            (".chapter", ""),
            ("a", "href"),
            ("a", ""),
            (".update_time", ""),
        ];
        for row in html_rows(&html, "tr", &fields, 8192)? {
            let [marker, href, title, updated] = row.as_slice() else {
                return Err(INVALID.into());
            };
            if marker.is_none() {
                continue;
            }
            let path = links::path(&SITE, p, href.as_deref().ok_or(INVALID)?)?;
            let slug = path
                .strip_prefix(p)
                .and_then(|s| s.strip_prefix('/'))
                .ok_or(DENIED)?;
            out.push(ChapterItem {
                key: chapter_key(key, slug),
                title: title.clone().ok_or(INVALID)?,
                number: None,
                date_upload: updated.as_deref().and_then(date),
            });
        }
        out.reverse();
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (sv, p) = split(key)?;
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let slug = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let mut path = format!("{p}/{slug}");
        if sv != "1" {
            path.push_str(&format!("?sv={sv}"));
        }
        parse(&doc(&path)?, &path)
    }
}
type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
