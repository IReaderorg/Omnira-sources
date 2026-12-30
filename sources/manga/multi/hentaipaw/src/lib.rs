//! Article search and public gallery viewer. See NOTICE.
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
static SITE: Site = Site {
    id: "org.omnira.multi.hentaipaw",
    name: "HentaiPaw",
    lang: "multi",
    origins: &["https://hentaipaw.com"],
    nsfw: true,
    latest: true,
    kind: "manga",
    direction: "rtl",
    description: "HentaiPaw article index and public gallery viewer.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Popular", "popular"), ("Recent", "")],
};
const LANGS: [(&str, &str); 12] = [
    ("日本語", "ja"),
    ("English", "en"),
    ("中文", "zh"),
    ("한국어", "ko"),
    ("Español", "es"),
    ("Русский", "ru"),
    ("Português", "pt"),
    ("Français", "fr"),
    ("ไทย", "th"),
    ("Tiếng Việt", "vi"),
    ("Italiano", "it"),
    ("Deutsch", "de"),
];
#[derive(Default)]
struct Provider;
fn id(key: &str) -> ResultOf<&str> {
    let id = key.strip_prefix("articles/").ok_or(DENIED)?;
    if id.is_empty()
        || id.len() > 160
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        || matches!(id, "search" | "rank")
    {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn fetch(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}
fn cover(node: &Node, path: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first("img")?
        .and_then(|n| links::absolute(&SITE, path, &n.attr("src")?).ok()))
}
fn detail(key: &str) -> ResultOf<BookDetails> {
    id(key)?;
    let node = fetch(key)?
        .select_first("#article-details")?
        .ok_or(DENIED)?;
    let mut out = BookDetails {
        key: key.into(),
        title: node.select_first("h1")?.ok_or(INVALID)?.text(),
        author: None,
        status: Some("Completed".into()),
        description: None,
        genres: vec![],
        cover_url: cover(&node, key)?,
    };
    let mut lines = vec![];
    for row in node.select("#article-tag-information div")? {
        let Some(title) = row.select_first("h3")? else {
            continue;
        };
        let mut tags: Vec<_> = row.select("a")?.into_iter().map(|v| v.text()).collect();
        if tags.is_empty() {
            continue;
        }
        match title.text().trim_end_matches(':') {
            "Artists" => out.author = Some(tags.join(", ")),
            "Tags" => out.genres = tags,
            label @ ("Parodies" | "Characters" | "Groups" | "Language" | "Category") => {
                if label == "Language" {
                    for lang in &mut tags {
                        if let Some((_, iso)) =
                            LANGS.iter().find(|(name, _)| *name == lang.as_str())
                        {
                            lang.push_str(&format!(" ({iso})"));
                        }
                    }
                }
                lines.push(format!("{label}: {}", tags.join(", ")));
            }
            _ => {}
        }
    }
    lines.dedup();
    if !lines.is_empty() {
        out.description = Some(lines.join("\n"));
    }
    Ok(out)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![SORT.definition()]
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
        let path = if listing == "latest" {
            format!("?page={page}")
        } else if let Some(raw) = q.strip_prefix(&format!("{}/", SITE.base())) {
            safe_path(raw)?;
            let (p, args) = raw.split_once('?').unwrap_or((raw, ""));
            let first = p.split('/').next().ok_or(INVALID)?;
            if matches!(
                first,
                "artists" | "tags" | "parodies" | "characters" | "groups" | "categories"
            ) || matches!(p, "articles/search" | "articles/rank")
            {
                let mut args: Vec<_> = args
                    .split('&')
                    .filter(|v| !v.is_empty() && !v.starts_with("page="))
                    .map(String::from)
                    .collect();
                args.push(format!("page={page}"));
                format!("{p}?{}", args.join("&"))
            } else {
                let key = if p == "viewer" {
                    format!(
                        "articles/{}",
                        args.split('&')
                            .find_map(|v| v.strip_prefix("articleId="))
                            .ok_or(DENIED)?
                    )
                } else {
                    p.trim_end_matches('/').to_string()
                };
                let b = detail(&key)?;
                return Ok(BookPage {
                    books: vec![BookItem {
                        key,
                        title: b.title,
                        author: b.author,
                        cover_url: b.cover_url,
                    }],
                    has_next_page: false,
                });
            }
        } else {
            let sort = if listing == "popular"
                || SORT.selected(fields)?.unwrap_or("popular") == "popular"
            {
                "&type=popular"
            } else {
                ""
            };
            format!("articles/search?keyword={}{sort}&page={page}", enc(q))
        };
        let doc = fetch(&path)?;
        let mut books = vec![];
        for card in doc.select("h1 ~ div.grid > a[href^='/articles/']")? {
            let key = links::path(&SITE, &path, &card.attr("href").ok_or(INVALID)?)?;
            id(&key)?;
            let title = card
                .select_first("div[title]")?
                .and_then(|v| v.attr("title"))
                .ok_or(INVALID)?;
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: cover(&card, &path)?,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc
                .select_first("nav[aria-label=pagination] a[aria-label='next page']")?
                .is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        detail(key)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        detail(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter".into(),
            number: Some(1.0),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if chapter_key(key, "1") != part {
            return Err(DENIED.into());
        }
        detail(key)?;
        let doc = fetch(&format!("viewer?articleId={}&page=1", id(key)?))?;
        let row = Models::document(&doc)?.select(|v| v.get("slides").is_some())?;
        row["slides"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| SITE.image(v["src"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
