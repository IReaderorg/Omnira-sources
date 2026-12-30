//! Public album constants and photo JSON. No script execution or download grants. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::{Value, json};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.cosplayrule34",
    name: "CosplayRule34",
    lang: "multi",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: true,
    origins: &["https://cosplayrule34.com"],
    description: "CosplayRule34 public album listings and photo order.",
};
const CAT: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Cosplay", "cosplay"),
        ("Asian", "asian"),
        ("Onlyfans", "thots"),
        ("TikTok", "tiktok"),
        ("Art", "art"),
        ("Celebs", "celebs"),
        ("Erotic", "erotic"),
        ("Tattoo", "tattoo"),
        ("Dark", "dark"),
        ("Fitness", "fitness"),
        ("Porno", "porno"),
        ("Amateur", "amateur"),
    ],
};
fn field(raw: &str, key: &str) -> ResultOf<Value> {
    let tail = raw.split_once(&format!("const {key} = ")).ok_or(INVALID)?.1;
    let mut stream = serde_json::Deserializer::from_str(tail).into_iter::<Value>();
    let val = stream.next().ok_or(INVALID)?.map_err(|_| INVALID)?;
    if !tail[stream.byte_offset()..].trim_start().starts_with(';') {
        return Err(INVALID.into());
    }
    Ok(val)
}
fn identifier(raw: &str, name: &str) -> ResultOf<String> {
    let value = field(raw, name)?;
    let s = if let Some(n) = value.as_u64() {
        n.to_string()
    } else {
        value.as_str().ok_or(INVALID)?.to_string()
    };
    if s.is_empty()
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(INVALID.into());
    }
    Ok(s)
}
fn post(key: &str) -> ResultOf<(Node, String)> {
    let n = key.parse::<u64>().map_err(|_| DENIED)?;
    let d = Node::parse(&get(&format!("{}/post/{n}", SITE.base()))?)?;
    let script = d
        .select("script")?
        .iter()
        .map(|n| n.outer_html())
        .find(|s| s.contains("const albumId = "))
        .ok_or(INVALID)?;
    Ok((d, script))
}
fn labels(d: &Node, selector: &str) -> ResultOf<Vec<String>> {
    let mut out = vec![];
    for a in d.select(selector)? {
        let s = a.text();
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![CAT.definition()]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let path = if let Some(link) = q
            .strip_prefix("https://cosplayrule34.com/")
            .or_else(|| q.strip_prefix("https://www.cosplayrule34.com/"))
        {
            safe_path(link)?;
            let mut parts = link.trim_matches('/').split('/').collect::<Vec<_>>();
            if parts
                .first()
                .is_some_and(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase()))
            {
                parts.remove(0);
            }
            match parts.as_slice() {
                ["post", key] => {
                    let b = self.details(key)?;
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
                ["top"] => "top".to_string(),
                ["category" | "cosplay" | "model" | "fandom" | "search", term]
                    if !term.contains([':', '?']) =>
                {
                    parts.join("/")
                }
                _ => return Err(DENIED.into()),
            }
        } else if list == "popular" {
            "top".into()
        } else if !q.is_empty() {
            format!("search/{}", enc(q))
        } else if let Some(cat) = CAT.selected(f)?.filter(|s| !s.is_empty()) {
            format!("category/{cat}")
        } else {
            String::new()
        };
        let p = format!("/{path}?page={page}&device=desktop");
        let d = Node::parse(&get(&SITE.image(&p)?)?)?;
        let mut books = vec![];
        for row in d.select("div.grid-item")? {
            let Some(a) = row.select_first("a[href^='/post/']")? else {
                continue;
            };
            let href = a.attr("href").ok_or(INVALID)?;
            let key = href.strip_prefix("/post/").ok_or(INVALID)?;
            key.parse::<u64>().map_err(|_| INVALID)?;
            let cover_url = row.attr("style").and_then(|s| {
                let raw = s
                    .split_once("url(")?
                    .1
                    .split_once(')')?
                    .0
                    .trim_matches(['\'', '"']);
                links::absolute(&SITE, &path, raw).ok()
            });
            books.push(BookItem {
                key: key.into(),
                title: a.text(),
                cover_url,
                author: None,
            });
        }
        let next = page.checked_add(1).ok_or(LIMIT)?;
        let has_next_page = !books.is_empty()
            && d.select_first("a.next")?
                .and_then(|a| a.attr("href"))
                .is_some_and(|v| v.ends_with(&format!("page={next}")));
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (d, s) = post(key)?;
        let owner = identifier(&s, "ownerId")?;
        let album = identifier(&s, "albumId")?;
        let title = field(&s, "title")?
            .as_str()
            .ok_or(INVALID)?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let people = labels(&d, "a.btn[href^='/model/']")?;
        Ok(BookDetails {
            key: key.into(),
            title,
            author: (!people.is_empty()).then(|| people.join(", ")),
            genres: labels(&d, "a.btn[href^='/cosplay/'],a.btn[href^='/fandom/']")?,
            cover_url: Some(SITE.image(&format!("/images/albums/{owner}/{album}.webp"))?),
            description: d.select_first(".accordion-body")?.map(|n| n.text()),
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, s) = post(key)?;
        identifier(&s, "albumId")?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: "Gallery".into(),
            number: None,
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "gallery") {
            return Err(DENIED.into());
        }
        let (_, s) = post(key)?;
        let total = identifier(&s, "totalPhotos")?
            .parse::<u32>()
            .map_err(|_| INVALID)?;
        if total > 512 {
            return Err(LIMIT.into());
        }
        let body = json!({"album_id":identifier(&s,"albumId")?,"owner_id":identifier(&s,"ownerId")?,
            "download":identifier(&s,"download")?.parse::<u32>().map_err(|_| INVALID)?,
            "download_id":identifier(&s,"downloadId")?.parse::<u32>().map_err(|_| INVALID)?,"offset":0,"limit":total});
        let response = ajax_json_lookup(&SITE, "/cms/load-more-photos.php", &body.to_string())?;
        let v: Value = serde_json::from_str(&response).map_err(|_| INVALID)?;
        let mut out = vec![];
        for row in v["photos"].as_array().ok_or(INVALID)? {
            let d = Node::parse(row["html"].as_str().ok_or(INVALID)?)?;
            if let Some(raw) = d
                .select_first("a[data-fancybox]")?
                .and_then(|a| a.attr("href"))
            {
                out.push(links::absolute(&SITE, "", &raw)?);
            }
        }
        out.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
        Ok(out)
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
