//! Public still posts only. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.kusowanka",
    name: "Kusowanka",
    lang: "multi",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: false,
    origins: &["https://kusowanka.com"],
    description: "Kusowanka public still-image posts and typed tag search.",
};
const TERMS: &[(&str, &str, &str)] = &[
    ("tags", "qt_key", "Tags"),
    ("artists", "qa_key", "Artists"),
    ("characters", "qc_key", "Characters"),
    ("parodies", "qp_key", "Parodies"),
    ("metadatas", "qm_key", "Metadatas"),
];
fn words(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn resolve(kind: &str, name: &str) -> ResultOf<Option<String>> {
    let target = words(name);
    let query = target
        .split_whitespace()
        .filter(|s| s.chars().count() > 2)
        .collect::<Vec<_>>()
        .join(" ");
    let data = ajax(
        &SITE,
        &format!("/inc/search.php?type={kind}&name={}", enc(&query)),
    )?;
    let rows: Vec<Value> = serde_json::from_str(&data).map_err(|_| INVALID)?;
    for row in rows {
        let title = Node::parse(row["name"].as_str().ok_or(INVALID)?)?.text();
        if target == words(&title) {
            let id = row["id"].as_str().ok_or(INVALID)?;
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                return Ok(Some(id.into()));
            }
        }
    }
    Ok(None)
}
fn post(key: &str) -> ResultOf<(Node, String)> {
    let id = key.parse::<u64>().map_err(|_| DENIED)?;
    let p = format!("post/{id}/");
    let d = Node::parse(&get(&format!("{}/{p}", SITE.base()))?)?;
    if d.select_first(
        ".post_image .alert,.post_image .blacklisted,.post_image video,.preview_image.mp4",
    )?
    .is_some()
    {
        return Err(DENIED.into());
    }
    let raw = d
        .select_first(".preview_image img")?
        .and_then(|n| n.attr("data-src"))
        .ok_or(DENIED)?;
    let img = links::absolute(&SITE, &p, &raw)?;
    Ok((d, img))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        TERMS
            .iter()
            .skip(1)
            .map(|&(id, _, label)| FilterDef::Text {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let mut p = format!("?page={page}");
        if let Some(s) = q.strip_prefix("https://kusowanka.com/post/") {
            let b = self.details(s.trim_end_matches('/'))?;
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
        if list == "search" {
            let mut lookups = 0;
            let mut params = vec![];
            for &(kind, name, _) in TERMS {
                let raw = if kind == "tags" {
                    q
                } else {
                    f.iter()
                        .find(|v| v.id == kind)
                        .map_or("", |v| v.value.as_str())
                };
                let mut value = String::new();
                for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    lookups += 1;
                    if lookups > 6 {
                        return Err(LIMIT.into());
                    }
                    let Some(id) = resolve(kind, token.trim_start_matches('-').trim())? else {
                        return Ok(BookPage {
                            books: vec![],
                            has_next_page: false,
                        });
                    };
                    value.push(if token.starts_with('-') { '-' } else { '+' });
                    value.push_str(&id);
                    value.push(',');
                }
                params.push(format!("{name}={}", enc(&value)));
            }
            p = format!("search/?{}&page={page}", params.join("&"));
        }
        let d = Node::parse(&get(&format!("{}/{p}", SITE.base()))?)?;
        let mut books = vec![];
        for row in d.select(".box_thumbs > .box_thumb:not(.blacklisted)")? {
            if row.select_first(".box_preview.mp4")?.is_some() {
                continue;
            }
            let path = links::path(
                &SITE,
                &p,
                &row.select_first("a")?
                    .and_then(|a| a.attr("href"))
                    .ok_or(INVALID)?,
            )?;
            let key = path
                .strip_prefix("post/")
                .ok_or(INVALID)?
                .trim_end_matches('/');
            key.parse::<u64>().map_err(|_| INVALID)?;
            books.push(BookItem {
                key: key.into(),
                title: format!("Post {key}"),
                author: None,
                cover_url: row
                    .select_first("[data-bg]")?
                    .and_then(|n| n.attr("data-bg"))
                    .and_then(|s| SITE.image(&s).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: d
                .select_first(".pagination li:last-child:not(.disabled)")?
                .is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (d, img) = post(key)?;
        let authors = d
            .select(".artists_list a")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        let desc = d
            .select(".parodies_list a,.characters_list a")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        Ok(BookDetails {
            key: key.into(),
            title: format!("Post {key}"),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres: d.select(".tags_list a")?.iter().map(|n| n.text()).collect(),
            cover_url: Some(img),
            description: (!desc.is_empty()).then(|| desc.join(", ")),
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        post(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, "post"),
            title: "Post".into(),
            number: None,
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "post") {
            return Err(DENIED.into());
        }
        let (d, img) = post(key)?;
        let Some(ext) = d
            .select_first("button.expand")?
            .and_then(|n| n.attr("data-type"))
        else {
            return Ok(vec![img]);
        };
        if !matches!(
            ext.as_str(),
            "jpg" | "png" | "jpeg" | "gif" | "webp" | "avif"
        ) || img.contains('?')
        {
            return Err(DENIED.into());
        }
        let stem = img
            .rsplit_once('.')
            .ok_or(INVALID)?
            .0
            .replace("/samples/", "/original/");
        Ok(vec![SITE.image(&format!("{stem}.{ext}"))?])
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
