//! The Duck Webcomics, adapted from the Apache-2.0 source in NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};

static SITE: Site = Site {
    id: "org.omnira.en.theduckwebcomics",
    name: "The Duck Webcomics",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    origins: &["https://www.theduckwebcomics.com"],
    nsfw: true,
    latest: true,
    description: "Webcomic search and grouped public pages from The Duck.",
};
const FILTERS: [Select<'static>; 6] = [
    Select {
        id: "type",
        label: "Type",
        options: &[("Any", ""), ("Comic Strip", "0"), ("Comic Book/Story", "1")],
    },
    Select {
        id: "tone",
        label: "Tone",
        options: &[("Any", ""), ("Comedy", "0"), ("Drama", "1"), ("Other", "3")],
    },
    Select {
        id: "style",
        label: "Style",
        options: &[
            ("Any", ""),
            ("Cartoon", "0"),
            ("American", "1"),
            ("Manga", "2"),
            ("Realism", "3"),
            ("Sprite", "4"),
            ("Sketch", "5"),
            ("Experimental", "6"),
            ("Photographic", "7"),
            ("Stick Figure", "8"),
        ],
    },
    Select {
        id: "genre",
        label: "Genre",
        options: &[
            ("Any", ""),
            ("Fantasy", "0"),
            ("Parody", "1"),
            ("Real Life", "2"),
            ("Sci-Fi", "4"),
            ("Horror", "5"),
            ("Abstract", "6"),
            ("Adventure", "8"),
            ("Noir", "9"),
            ("Political", "12"),
            ("Spiritual", "13"),
            ("Romance", "14"),
            ("Superhero", "15"),
            ("Western", "16"),
            ("Mystery", "17"),
            ("War", "18"),
            ("Tribute", "19"),
        ],
    },
    Select {
        id: "rating",
        label: "Rating",
        options: &[
            ("Any", ""),
            ("Everyone", "E"),
            ("Teen", "T"),
            ("Mature", "M"),
            ("Adult", "A"),
        ],
    },
    Select {
        id: "last_update",
        label: "Updated",
        options: &[
            ("Any", ""),
            ("Today", "today"),
            ("Last week", "week"),
            ("Last month", "month"),
        ],
    },
];

#[derive(Default)]
struct Provider;
fn slug(key: &str) -> ResultOf<&str> {
    safe_path(key)?;
    if key.len() > 190 || key.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(key)
}
fn catalog(args: &str) -> ResultOf<(Vec<BookDetails>, bool)> {
    let path = format!("search/?{args}");
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    let mut books = vec![];
    for row in doc.select(".breadcrumb ~ div[style]")? {
        let title = row.select_first(".size24")?.ok_or(INVALID)?;
        let href = links::path(&SITE, &path, &title.attr("href").ok_or(INVALID)?)?;
        let key = slug(href.trim_end_matches('/'))?.to_string();
        let genres = row
            .select_first(".size10")?
            .map(|v| v.text().split(',').next().unwrap_or("").to_string())
            .into_iter()
            .collect();
        let cover_url = row
            .select_first("img")?
            .and_then(|v| v.attr("src"))
            .and_then(|v| links::absolute(&SITE, &path, &v).ok());
        books.push(BookDetails {
            key,
            title: title.text(),
            cover_url,
            status: None,
            genres,
            author: row.select_first(".size18")?.map(|v| v.text()),
            description: row.select_first(".comicdescparagraphs")?.map(|v| v.text()),
        });
    }
    Ok((books, doc.select_first("a.next")?.is_some()))
}
fn page(path: &str) -> ResultOf<Node> {
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    if doc.select_first(".yellow-box > .paranomargin")?.is_some() {
        return Err(DENIED.into());
    }
    Ok(doc)
}
struct Group {
    info: ChapterItem,
    ids: Vec<String>,
}
fn groups(key: &str) -> ResultOf<Vec<Group>> {
    let doc = page(&format!("{}/", slug(key)?))?;
    let mut parts: Vec<Vec<(String, String)>> = vec![];
    for option in doc.select("#page_dropdown > option")?.into_iter().rev() {
        let text = option.text();
        let id = option.attr("value").ok_or(INVALID)?;
        slug(&id)?;
        if !text.starts_with('-') || parts.is_empty() {
            parts.push(vec![]);
        }
        let label = text.strip_prefix("- ").unwrap_or(&text).to_string();
        parts.last_mut().ok_or(INVALID)?.push((id, label));
    }
    if let Some(last) = parts.pop() {
        parts.extend(last.into_iter().map(|v| vec![v]));
    }
    parts
        .into_iter()
        .enumerate()
        .map(|(i, rows)| {
            let (first, title) = rows.first().ok_or(INVALID)?;
            let info = ChapterItem {
                key: chapter_key(key, first),
                title: title.clone(),
                number: Some((i + 1) as f32),
                date_upload: None,
            };
            Ok(Group {
                info,
                ids: rows.into_iter().map(|v| v.0).collect(),
            })
        })
        .collect()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        FILTERS.iter().map(|v| v.definition()).collect()
    }
    fn browse(&self, listing: &str, q: &str, p: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        if p == 0 {
            return Err(INVALID.into());
        }
        let mut args = format!("page={p}");
        if listing == "latest" {
            args.push_str("&last_update=today");
        }
        if listing == "search" {
            args = format!("search={}&page={p}", enc(q));
            for f in &FILTERS {
                if let Some(value) = f.selected(fields)?.filter(|v| !v.is_empty()) {
                    args.push_str(&format!("&{}={value}", f.id));
                }
            }
        }
        let (rows, has_next_page) = catalog(&args)?;
        let books = rows
            .into_iter()
            .map(|v| BookItem {
                key: v.key,
                title: v.title,
                author: v.author,
                cover_url: v.cover_url,
            })
            .collect();
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let q = enc(&slug(key)?.replace('_', " "));
        for n in 1..=4 {
            let (rows, next) = catalog(&format!("search={q}&page={n}"))?;
            if let Some(found) = rows.into_iter().find(|v| v.key == key) {
                return Ok(found);
            }
            if !next {
                return Err("source.removed".into());
            }
        }
        Err(LIMIT.into())
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(groups(key)?.into_iter().map(|g| g.info).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let group = groups(key)?
            .into_iter()
            .find(|g| g.ids.iter().any(|v| v == id))
            .ok_or(DENIED)?;
        // An entry saved before the last chapter was grouped is a single page.
        let pages = if group.info.key == part {
            group.ids
        } else {
            vec![id.to_owned()]
        };
        if pages.len() > 32 {
            return Err(LIMIT.into());
        }
        pages
            .into_iter()
            .map(|id| {
                let path = format!("{key}/{id}/");
                let src = page(&path)?
                    .select_first(".page-image")?
                    .and_then(|v| v.attr("src"))
                    .ok_or(INVALID)?;
                links::absolute(&SITE, &path, &src)
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
